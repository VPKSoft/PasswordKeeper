/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

//! The keys of users, groups and directories.

use crate::{
    aead,
    message::Message,
    password::WrappingKey,
    secret::{Secret, KEY_LEN},
    Error, Result, SIGNATURE_LEN,
};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hpke::{kem::XWing, Deserializable, Kem, Serializable};
use sha2::{Digest, Sha512};
use uuid::Uuid;
use zeroize::Zeroizing;

pub(crate) type KemPrivateKey = <XWing as Kem>::PrivateKey;
pub(crate) type KemPublicKey = <XWing as Kem>::PublicKey;

fn kem_private_key(seed: &Secret) -> Result<KemPrivateKey> {
    KemPrivateKey::from_bytes(seed.as_bytes()).map_err(|_| Error::InvalidFormat)
}

fn kem_public_bytes(seed: &Secret) -> Result<Vec<u8>> {
    Ok(XWing::sk_to_pk(&kem_private_key(seed)?).to_bytes().to_vec())
}

fn check_kem_public_key(bytes: &[u8]) -> Result<()> {
    KemPublicKey::from_bytes(bytes)
        .map(|_| ())
        .map_err(|_| Error::InvalidPublicKey)
}

/// Tells exactly which public keys, or which history of a key, something was signed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDigest([u8; 64]);

impl KeyDigest {
    pub(crate) fn new(message: Message) -> Self {
        Self(Sha512::digest(message.finish()).into())
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Who created each version of a group's key, and the public keys, up to the given one.
    ///
    /// The previous one is missing only for the first version.
    pub fn of_group(
        previous: Option<&Self>,
        key: &GroupPublicKey,
        creator: &UserPublicKeys,
    ) -> Self {
        Self::new(
            Message::new("group key history")
                .id(key.group_id)
                .u32(key.version)
                .bytes(previous.map_or(&[], Self::as_bytes))
                .bytes(creator.digest().as_bytes())
                .bytes(&key.kem),
        )
    }

    /// Who created each version of the key of a shared directory, up to the given one.
    ///
    /// The previous one is missing only for the first version.
    pub fn of_directory(
        previous: Option<&Self>,
        directory_id: Uuid,
        version: u32,
        creator: &UserPublicKeys,
    ) -> Self {
        Self::new(
            Message::new("directory key history")
                .id(directory_id)
                .u32(version)
                .bytes(previous.map_or(&[], Self::as_bytes))
                .bytes(creator.digest().as_bytes()),
        )
    }
}

/// The key that protects a user's private keys and settings.
#[derive(Clone, Debug)]
pub struct UserKey {
    pub(crate) user_id: Uuid,
    pub(crate) key: Secret,
}

impl UserKey {
    /// The user the key belongs to.
    pub fn user_id(&self) -> Uuid {
        self.user_id
    }

    /// Creates a new key for a user.
    pub fn generate(user_id: Uuid) -> Result<Self> {
        Ok(Self {
            user_id,
            key: Secret::generate()?,
        })
    }

    fn context(user_id: Uuid, wrapping_key: &WrappingKey) -> Vec<u8> {
        Message::new("user key")
            .id(user_id)
            .u8(wrapping_key.source as u8)
            .finish()
    }

    /// Encrypts the key with a key derived from the password or the recovery key.
    pub fn wrap(&self, wrapping_key: &WrappingKey) -> Result<Vec<u8>> {
        aead::seal(
            wrapping_key.key.as_bytes(),
            &Self::context(self.user_id, wrapping_key),
            self.key.as_bytes(),
        )
    }

    /// Decrypts a key made by [`UserKey::wrap`].
    pub fn unwrap(user_id: Uuid, wrapping_key: &WrappingKey, wrapped: &[u8]) -> Result<Self> {
        let key = aead::open(
            wrapping_key.key.as_bytes(),
            &Self::context(user_id, wrapping_key),
            wrapped,
        )?;
        Ok(Self {
            user_id,
            key: Secret::from_slice(&key)?,
        })
    }
}

/// The private keys of a user: one for receiving shared keys and one for signing.
#[derive(Clone, Debug)]
pub struct UserKeyPair {
    kem_seed: Secret,
    signing_seed: Secret,
    public: UserPublicKeys,
}

impl UserKeyPair {
    /// Creates new keys. The version starts from 1 and grows each time the user gets new keys.
    pub fn generate(user_id: Uuid, version: u32) -> Result<Self> {
        Self::from_seeds(user_id, version, Secret::generate()?, Secret::generate()?)
    }

    fn from_seeds(
        user_id: Uuid,
        version: u32,
        kem_seed: Secret,
        signing_seed: Secret,
    ) -> Result<Self> {
        let signing_key = SigningKey::from_bytes(signing_seed.as_bytes());
        let kem = kem_public_bytes(&kem_seed)?;
        let signing = signing_key.verifying_key();
        let message = UserPublicKeys::message(user_id, version, &kem, signing.as_bytes());
        let signature = signing_key.sign(&message).to_bytes();
        Ok(Self {
            kem_seed,
            signing_seed,
            public: UserPublicKeys {
                user_id,
                version,
                kem,
                signing,
                signature,
            },
        })
    }

    /// The matching public keys.
    pub fn public_keys(&self) -> &UserPublicKeys {
        &self.public
    }

    fn context(user_id: Uuid, version: u32) -> Vec<u8> {
        Message::new("user private keys")
            .id(user_id)
            .u32(version)
            .finish()
    }

    /// Encrypts the private keys with the key of the same user.
    pub fn wrap(&self, user_key: &UserKey) -> Result<Vec<u8>> {
        if user_key.user_id != self.public.user_id {
            return Err(Error::InvalidFormat);
        }
        let mut seeds = Zeroizing::new([0u8; KEY_LEN * 2]);
        seeds[..KEY_LEN].copy_from_slice(self.kem_seed.as_bytes());
        seeds[KEY_LEN..].copy_from_slice(self.signing_seed.as_bytes());
        let context = Self::context(self.public.user_id, self.public.version);
        aead::seal(user_key.key.as_bytes(), &context, seeds.as_slice())
    }

    /// Decrypts private keys made by [`UserKeyPair::wrap`].
    ///
    /// The public keys are calculated from the private ones, so they don't depend on the server.
    pub fn unwrap(user_key: &UserKey, version: u32, wrapped: &[u8]) -> Result<Self> {
        let seeds = aead::open(
            user_key.key.as_bytes(),
            &Self::context(user_key.user_id, version),
            wrapped,
        )?;
        let (kem_seed, signing_seed) = seeds
            .split_at_checked(KEY_LEN)
            .ok_or(Error::InvalidFormat)?;
        Self::from_seeds(
            user_key.user_id,
            version,
            Secret::from_slice(kem_seed)?,
            Secret::from_slice(signing_seed)?,
        )
    }

    pub(crate) fn sign(&self, message: &[u8]) -> [u8; SIGNATURE_LEN] {
        SigningKey::from_bytes(self.signing_seed.as_bytes())
            .sign(message)
            .to_bytes()
    }

    pub(crate) fn kem_private_key(&self) -> Result<KemPrivateKey> {
        kem_private_key(&self.kem_seed)
    }
}

/// The public keys of a user, with a signature that ties them to the user and to each other.
///
/// The signature doesn't prove who the keys belong to, as anyone can create keys. Compare the
/// [fingerprint](UserPublicKeys::fingerprint) with the user, and warn if it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserPublicKeys {
    pub(crate) user_id: Uuid,
    pub(crate) version: u32,
    pub(crate) kem: Vec<u8>,
    signing: VerifyingKey,
    signature: [u8; SIGNATURE_LEN],
}

impl UserPublicKeys {
    /// Checks public keys received from the server.
    pub fn verify(
        user_id: Uuid,
        version: u32,
        kem_public_key: &[u8],
        signing_public_key: &[u8],
        signature: &[u8],
    ) -> Result<Self> {
        check_kem_public_key(kem_public_key)?;
        let signing_bytes: &[u8; KEY_LEN] = signing_public_key
            .try_into()
            .map_err(|_| Error::InvalidPublicKey)?;
        let signing =
            VerifyingKey::from_bytes(signing_bytes).map_err(|_| Error::InvalidPublicKey)?;
        if signing.is_weak() {
            return Err(Error::InvalidPublicKey);
        }
        let keys = Self {
            user_id,
            version,
            kem: kem_public_key.to_vec(),
            signing,
            signature: signature.try_into().map_err(|_| Error::Signature)?,
        };
        keys.verify_signature(
            &Self::message(user_id, version, kem_public_key, signing_bytes),
            signature,
        )?;
        Ok(keys)
    }

    fn message(user_id: Uuid, version: u32, kem: &[u8], signing: &[u8]) -> Vec<u8> {
        Message::new("user public keys")
            .id(user_id)
            .u32(version)
            .bytes(kem)
            .bytes(signing)
            .finish()
    }

    pub(crate) fn verify_signature(&self, message: &[u8], signature: &[u8]) -> Result<()> {
        let signature = Signature::from_slice(signature).map_err(|_| Error::Signature)?;
        self.signing
            .verify_strict(message, &signature)
            .map_err(|_| Error::Signature)
    }

    /// The user the keys belong to.
    pub fn user_id(&self) -> Uuid {
        self.user_id
    }

    /// The version of the keys.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The X-Wing public key, for receiving shared keys.
    pub fn kem_public_key(&self) -> &[u8] {
        &self.kem
    }

    /// The Ed25519 public key, for checking signatures.
    pub fn signing_public_key(&self) -> &[u8; KEY_LEN] {
        self.signing.as_bytes()
    }

    /// The signature over the keys, made with the user's own signing key.
    pub fn signature(&self) -> &[u8; SIGNATURE_LEN] {
        &self.signature
    }

    /// Identifies these keys in what others sign about the user.
    pub fn digest(&self) -> KeyDigest {
        KeyDigest::new(
            Message::new("user keys digest")
                .id(self.user_id)
                .u32(self.version)
                .bytes(&self.kem)
                .bytes(self.signing.as_bytes()),
        )
    }

    /// A number of 40 digits that two users can compare to be sure they have the right keys.
    pub fn fingerprint(&self) -> String {
        let message = Message::new("fingerprint")
            .id(self.user_id)
            .bytes(&self.kem)
            .bytes(self.signing.as_bytes())
            .finish();
        let digest = Sha512::digest(&message);
        let groups = digest.as_chunks::<5>().0.iter().take(8).map(|chunk| {
            let number = chunk
                .iter()
                .fold(0u64, |value, byte| (value << 8) | u64::from(*byte));
            format!("{:05}", number % 100_000)
        });
        groups.collect::<Vec<_>>().join(" ")
    }
}

/// The key pair of a group, shared by its members.
#[derive(Clone, Debug)]
pub struct GroupKeyPair {
    pub(crate) group_id: Uuid,
    pub(crate) version: u32,
    pub(crate) kem_seed: Secret,
}

impl GroupKeyPair {
    /// Creates the first key pair of a group.
    pub fn generate(group_id: Uuid) -> Result<Self> {
        Ok(Self {
            group_id,
            version: 1,
            kem_seed: Secret::generate()?,
        })
    }

    /// Creates the next key pair, for example after a member has been removed.
    pub fn rotate(&self) -> Result<Self> {
        let version = self.version.checked_add(1).ok_or(Error::VersionOverflow)?;
        Ok(Self {
            group_id: self.group_id,
            version,
            kem_seed: Secret::generate()?,
        })
    }

    /// The version of the key pair.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The public key, signed by the user who created the key pair.
    pub fn public_key(&self, creator: &UserKeyPair) -> Result<GroupPublicKey> {
        let kem = kem_public_bytes(&self.kem_seed)?;
        let message =
            GroupPublicKey::message(self.group_id, self.version, &kem, creator.public_keys());
        let signature = creator.sign(&message);
        Ok(GroupPublicKey {
            group_id: self.group_id,
            version: self.version,
            kem,
            signature,
        })
    }

    pub(crate) fn kem_private_key(&self) -> Result<KemPrivateKey> {
        kem_private_key(&self.kem_seed)
    }

    pub(crate) fn matches(&self, public: &GroupPublicKey) -> Result<bool> {
        Ok(kem_public_bytes(&self.kem_seed)? == public.kem)
    }
}

/// The public key of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupPublicKey {
    pub(crate) group_id: Uuid,
    pub(crate) version: u32,
    pub(crate) kem: Vec<u8>,
    signature: [u8; SIGNATURE_LEN],
}

impl GroupPublicKey {
    /// Checks a public key received from the server.
    ///
    /// The caller must check that the creator is allowed to manage the group.
    pub fn verify(
        group_id: Uuid,
        version: u32,
        kem_public_key: &[u8],
        creator: &UserPublicKeys,
        signature: &[u8],
    ) -> Result<Self> {
        check_kem_public_key(kem_public_key)?;
        creator.verify_signature(
            &Self::message(group_id, version, kem_public_key, creator),
            signature,
        )?;
        Ok(Self {
            group_id,
            version,
            kem: kem_public_key.to_vec(),
            signature: signature.try_into().map_err(|_| Error::Signature)?,
        })
    }

    fn message(group_id: Uuid, version: u32, kem: &[u8], creator: &UserPublicKeys) -> Vec<u8> {
        Message::new("group public key")
            .id(group_id)
            .u32(version)
            .bytes(kem)
            .id(creator.user_id)
            .u32(creator.version)
            .finish()
    }

    /// The version of the key.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The X-Wing public key.
    pub fn kem_public_key(&self) -> &[u8] {
        &self.kem
    }

    /// The signature of the user who created the key.
    pub fn signature(&self) -> &[u8; SIGNATURE_LEN] {
        &self.signature
    }
}

/// The key of a directory. It knows its directory and version, so it can't be mixed up with others.
#[derive(Clone, Debug)]
pub struct DirectoryKey {
    pub(crate) directory_id: Uuid,
    pub(crate) version: u32,
    pub(crate) key: Secret,
}

impl DirectoryKey {
    /// Creates the first key of a directory.
    pub fn generate(directory_id: Uuid) -> Result<Self> {
        Ok(Self {
            directory_id,
            version: 1,
            key: Secret::generate()?,
        })
    }

    /// Creates the next key, for example after someone's access has been removed.
    pub fn rotate(&self) -> Result<Self> {
        let version = self.version.checked_add(1).ok_or(Error::VersionOverflow)?;
        Ok(Self {
            directory_id: self.directory_id,
            version,
            key: Secret::generate()?,
        })
    }

    /// The directory the key belongs to.
    pub fn directory_id(&self) -> Uuid {
        self.directory_id
    }

    /// The version of the key.
    pub fn version(&self) -> u32 {
        self.version
    }
}
