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

//! Sharing keys with other users and groups, and signing permissions.
//!
//! A shared key is encrypted with HPKE (X-Wing, HKDF-SHA-512, AES-256-GCM) and signed by the user
//! who shares it. Layout: version (1 byte), encapsulated key (1120), ciphertext (32), tag (16).

use crate::{
    keys::{
        DirectoryKey, GroupKeyPair, GroupPublicKey, KemPrivateKey, KemPublicKey, KeyDigest,
        UserKeyPair, UserPublicKeys,
    },
    message::Message,
    secret::Secret,
    Error, Result, SIGNATURE_LEN,
};
use hpke::{
    aead::AesGcm256, kdf::HkdfSha512, kem::XWing, single_shot_open, single_shot_seal,
    Deserializable, Kem, OpModeR, OpModeS, Serializable,
};
use uuid::Uuid;
use zeroize::Zeroizing;

type EncappedKey = <XWing as Kem>::EncappedKey;

const VERSION: u8 = 1;
const DIRECTORY_KEY: &str = "directory key";
const GROUP_KEY: &str = "group private key";

/// Who a key or a permission is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipientId {
    /// A single user.
    User(Uuid),
    /// All members of a group.
    Group(Uuid),
    /// Those who were members of a group when it had the given version of its key. A permission given like this tells
    /// exactly whose changes to accept, also after the group has changed.
    GroupKey(Uuid, u32),
}

impl RecipientId {
    fn add_to(self, message: Message) -> Message {
        match self {
            Self::User(id) => message.u8(1).id(id),
            Self::Group(id) => message.u8(2).id(id),
            Self::GroupKey(id, version) => message.u8(3).id(id).u32(version),
        }
    }
}

/// The public key to share with.
#[derive(Debug, Clone, Copy)]
pub enum PublicRecipient<'a> {
    /// A single user.
    User(&'a UserPublicKeys),
    /// All members of a group.
    Group(&'a GroupPublicKey),
}

impl PublicRecipient<'_> {
    fn parts(&self) -> (RecipientId, u32, &[u8]) {
        match self {
            Self::User(keys) => (RecipientId::User(keys.user_id), keys.version, &keys.kem),
            Self::Group(key) => (RecipientId::Group(key.group_id), key.version, &key.kem),
        }
    }
}

/// The private key to open a shared key with.
#[derive(Debug, Clone, Copy)]
pub enum PrivateRecipient<'a> {
    /// A single user.
    User(&'a UserKeyPair),
    /// All members of a group.
    Group(&'a GroupKeyPair),
}

impl PrivateRecipient<'_> {
    fn parts(&self) -> Result<(RecipientId, u32, KemPrivateKey)> {
        Ok(match self {
            Self::User(pair) => {
                let public = pair.public_keys();
                (
                    RecipientId::User(public.user_id),
                    public.version,
                    pair.kem_private_key()?,
                )
            }
            Self::Group(pair) => (
                RecipientId::Group(pair.group_id),
                pair.version,
                pair.kem_private_key()?,
            ),
        })
    }
}

/// A key encrypted for one recipient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyShare {
    /// The encrypted key.
    pub wrapped_key: Vec<u8>,
    /// The signature of the user who shared it.
    pub signature: [u8; SIGNATURE_LEN],
}

/// What is shared, with whom and by whom. The history tells who created each version of the key, so that the server
/// can't show the recipient someone else as the creator. A personal directory has none, as there is nobody else.
fn context(
    label: &str,
    id: Uuid,
    version: u32,
    recipient: (RecipientId, u32),
    signer: &UserPublicKeys,
    history: Option<&KeyDigest>,
) -> Vec<u8> {
    let message = Message::new(label).id(id).u32(version);
    recipient
        .0
        .add_to(message)
        .u32(recipient.1)
        .id(signer.user_id)
        .u32(signer.version)
        .bytes(history.map_or(&[], KeyDigest::as_bytes))
        .finish()
}

fn signed_message(context: &[u8], wrapped_key: &[u8]) -> Vec<u8> {
    Message::new("signed key share")
        .bytes(context)
        .bytes(wrapped_key)
        .finish()
}

fn share(
    secret: &Secret,
    context: &[u8],
    public_key: &[u8],
    signer: &UserKeyPair,
) -> Result<KeyShare> {
    let public_key = KemPublicKey::from_bytes(public_key).map_err(|_| Error::InvalidPublicKey)?;
    let (encapped_key, ciphertext) = single_shot_seal::<AesGcm256, HkdfSha512, XWing>(
        &OpModeS::Base,
        &public_key,
        context,
        secret.as_bytes(),
        &[],
    )
    .map_err(|_| Error::InvalidPublicKey)?;

    let mut wrapped_key = vec![VERSION];
    wrapped_key.extend_from_slice(&encapped_key.to_bytes());
    wrapped_key.extend_from_slice(&ciphertext);
    let signature = signer.sign(&signed_message(context, &wrapped_key));
    Ok(KeyShare {
        wrapped_key,
        signature,
    })
}

fn open(
    share: &KeyShare,
    context: &[u8],
    private_key: &KemPrivateKey,
    signer: &UserPublicKeys,
) -> Result<Secret> {
    match share.wrapped_key.first() {
        None => return Err(Error::InvalidFormat),
        Some(&VERSION) => {}
        Some(_) => return Err(Error::UnsupportedVersion),
    }
    signer.verify_signature(
        &signed_message(context, &share.wrapped_key),
        &share.signature,
    )?;

    let (encapped_key, ciphertext) = share.wrapped_key[1..]
        .split_at_checked(EncappedKey::size())
        .ok_or(Error::InvalidFormat)?;
    let encapped_key = EncappedKey::from_bytes(encapped_key).map_err(|_| Error::InvalidFormat)?;
    let secret = single_shot_open::<AesGcm256, HkdfSha512, XWing>(
        &OpModeR::Base,
        private_key,
        &encapped_key,
        context,
        ciphertext,
        &[],
    )
    .map(Zeroizing::new)
    .map_err(|_| Error::Decryption)?;
    Secret::from_slice(&secret)
}

/// Encrypts a directory key for a user or a group.
///
/// The history is that of the same version of the key, and missing only for a personal directory.
pub fn share_directory_key(
    key: &DirectoryKey,
    recipient: PublicRecipient<'_>,
    signer: &UserKeyPair,
    history: Option<&KeyDigest>,
) -> Result<KeyShare> {
    let (id, version, public_key) = recipient.parts();
    let context = context(
        DIRECTORY_KEY,
        key.directory_id,
        key.version,
        (id, version),
        signer.public_keys(),
        history,
    );
    share(&key.key, &context, public_key, signer)
}

/// Opens a directory key shared with a user or a group.
///
/// The caller must check that the signer is allowed to share the directory.
pub fn open_directory_key(
    share: &KeyShare,
    directory_id: Uuid,
    version: u32,
    recipient: PrivateRecipient<'_>,
    signer: &UserPublicKeys,
    history: Option<&KeyDigest>,
) -> Result<DirectoryKey> {
    let (id, recipient_version, private_key) = recipient.parts()?;
    let context = context(
        DIRECTORY_KEY,
        directory_id,
        version,
        (id, recipient_version),
        signer,
        history,
    );
    Ok(DirectoryKey {
        directory_id,
        version,
        key: open(share, &context, &private_key, signer)?,
    })
}

/// Encrypts the private key of a group for a member.
pub fn share_group_key(
    key: &GroupKeyPair,
    member: &UserPublicKeys,
    signer: &UserKeyPair,
    history: &KeyDigest,
) -> Result<KeyShare> {
    let recipient = (RecipientId::User(member.user_id), member.version);
    let context = context(
        GROUP_KEY,
        key.group_id,
        key.version,
        recipient,
        signer.public_keys(),
        Some(history),
    );
    share(&key.kem_seed, &context, &member.kem, signer)
}

/// Opens the private key of a group and checks that it matches the group's public key.
///
/// The caller must check that the signer is allowed to manage the group.
pub fn open_group_key(
    share: &KeyShare,
    group: &GroupPublicKey,
    member: &UserKeyPair,
    signer: &UserPublicKeys,
    history: &KeyDigest,
) -> Result<GroupKeyPair> {
    let (id, version, private_key) = PrivateRecipient::User(member).parts()?;
    let context = context(
        GROUP_KEY,
        group.group_id,
        group.version,
        (id, version),
        signer,
        Some(history),
    );
    let kem_seed = open(share, &context, &private_key, signer)?;
    let pair = GroupKeyPair {
        group_id: group.group_id,
        version: group.version,
        kem_seed,
    };
    if !pair.matches(group)? {
        return Err(Error::InvalidPublicKey);
    }
    Ok(pair)
}

/// What a user or a group may do in a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    /// See the entries.
    Read = 1,
    /// Also add, change and delete entries.
    Write = 2,
    /// Also share the directory and remove access.
    Manage = 3,
}

/// A permission given to a user or a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionGrant {
    /// The directory.
    pub directory_id: Uuid,
    /// The version of the directory key. Removing access changes the key, and the remaining
    /// permissions are then signed again, so an old permission can't be brought back.
    pub directory_key_version: u32,
    /// Who the permission is for.
    pub recipient: RecipientId,
    /// The public keys of the user, or the history of the group's key. The permission is only for those who have them.
    pub recipient_keys: KeyDigest,
    /// The permission.
    pub permission: Permission,
}

impl PermissionGrant {
    fn message(&self, signer: &UserPublicKeys) -> Vec<u8> {
        let message = Message::new("permission")
            .id(self.directory_id)
            .u32(self.directory_key_version);
        self.recipient
            .add_to(message)
            .bytes(self.recipient_keys.as_bytes())
            .u8(self.permission as u8)
            .id(signer.user_id)
            .u32(signer.version)
            .finish()
    }
}

/// Signs a permission.
pub fn sign_permission(grant: &PermissionGrant, signer: &UserKeyPair) -> [u8; SIGNATURE_LEN] {
    signer.sign(&grant.message(signer.public_keys()))
}

/// Checks the signature of a permission.
///
/// The caller must check that the signer was allowed to give it.
pub fn verify_permission(
    grant: &PermissionGrant,
    signer: &UserPublicKeys,
    signature: &[u8],
) -> Result<()> {
    signer.verify_signature(&grant.message(signer), signature)
}

/// A user's place in a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Membership {
    /// The group.
    pub group_id: Uuid,
    /// The version of the group's key. Removing a member changes the key, and the remaining memberships are then signed
    /// again, so an old membership can't be brought back.
    pub group_key_version: u32,
    /// The member.
    pub user_id: Uuid,
    /// The public keys of the member.
    pub user_keys: KeyDigest,
    /// Whether the member can add and remove others.
    pub is_manager: bool,
}

impl Membership {
    fn message(&self, signer: &UserPublicKeys) -> Vec<u8> {
        Message::new("group membership")
            .id(self.group_id)
            .u32(self.group_key_version)
            .id(self.user_id)
            .bytes(self.user_keys.as_bytes())
            .u8(self.is_manager.into())
            .id(signer.user_id)
            .u32(signer.version)
            .finish()
    }
}

/// Signs a membership.
pub fn sign_membership(membership: &Membership, signer: &UserKeyPair) -> [u8; SIGNATURE_LEN] {
    signer.sign(&membership.message(signer.public_keys()))
}

/// Checks the signature of a membership.
///
/// The caller must check that the signer was allowed to manage the group.
pub fn verify_membership(
    membership: &Membership,
    signer: &UserPublicKeys,
    signature: &[u8],
) -> Result<()> {
    signer.verify_signature(&membership.message(signer), signature)
}
