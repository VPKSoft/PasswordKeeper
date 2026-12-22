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

//! Creating and opening the keys of a user.

use crate::{
    error::codes,
    models::{Bytes, KdfSettings, NewPassword, NewRecovery, UserKeys, VaultKeys},
    Error, Result,
};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use vault_crypto::{
    derive_password_keys, AccountKey, DerivedKeys, KdfParams, RecoveryKey, UserKey, UserKeyPair,
    Uuid, WrappingKey,
};
use zeroize::Zeroizing;

/// The opened keys of a user.
pub(crate) struct Vault {
    pub(crate) user_key: UserKey,
    /// From the oldest to the newest.
    pub(crate) key_pairs: Vec<UserKeyPair>,
}

impl Vault {
    pub(crate) fn create(user_id: Uuid) -> Result<Self> {
        Ok(Self {
            user_key: UserKey::generate(user_id)?,
            key_pairs: vec![UserKeyPair::generate(user_id, 1)?],
        })
    }

    pub(crate) fn open(
        user_id: Uuid,
        wrapping_key: &WrappingKey,
        sealed: &VaultKeys,
    ) -> Result<Self> {
        let user_key = UserKey::unwrap(user_id, wrapping_key, &sealed.wrapped_user_key.0)?;
        let mut key_pairs = Vec::with_capacity(sealed.keys.len());
        for keys in &sealed.keys {
            let pair = UserKeyPair::unwrap(&user_key, keys.version, &keys.wrapped_private_keys.0)?;
            // Others get the public keys from the server, so they must belong to the private keys
            let public = pair.public_keys();
            if public.kem_public_key() != keys.kem_public_key.0
                || public.signing_public_key().as_slice() != keys.signing_public_key.0
            {
                return Err(vault_crypto::Error::InvalidPublicKey.into());
            }
            key_pairs.push(pair);
        }
        key_pairs.sort_by_key(|pair| pair.public_keys().version());
        if key_pairs.is_empty() {
            return Err(vault_crypto::Error::InvalidFormat.into());
        }
        Ok(Self {
            user_key,
            key_pairs,
        })
    }

    pub(crate) fn user_id(&self) -> Uuid {
        self.user_key.user_id()
    }

    /// The keys that sign and receive everything new.
    pub(crate) fn latest_pair(&self) -> Result<&UserKeyPair> {
        self.key_pairs
            .last()
            .ok_or_else(|| vault_crypto::Error::InvalidFormat.into())
    }

    pub(crate) fn pair(&self, version: u32) -> Result<&UserKeyPair> {
        self.key_pairs
            .iter()
            .find(|pair| pair.public_keys().version() == version)
            .ok_or_else(|| vault_crypto::Error::InvalidFormat.into())
    }

    pub(crate) fn fingerprint(&self) -> Option<String> {
        self.key_pairs
            .last()
            .map(|pair| pair.public_keys().fingerprint())
    }

    /// The newest keys in the form the server stores them.
    pub(crate) fn sealed_keys(&self) -> Result<Option<UserKeys>> {
        let Some(pair) = self.key_pairs.last() else {
            return Ok(None);
        };
        let public = pair.public_keys();
        Ok(Some(UserKeys {
            version: public.version(),
            kem_public_key: Bytes(public.kem_public_key().to_vec()),
            signing_public_key: Bytes(public.signing_public_key().to_vec()),
            wrapped_private_keys: Bytes(pair.wrap(&self.user_key)?),
            signature: Bytes(public.signature().to_vec()),
        }))
    }
}

/// What is needed to check the master password without the server.
#[derive(Clone)]
pub(crate) struct PasswordCheck {
    pub(crate) kdf: KdfSettings,
    auth_key_hash: [u8; 32],
}

impl PasswordCheck {
    pub(crate) fn new(kdf: KdfSettings, keys: &DerivedKeys) -> Self {
        Self {
            kdf,
            auth_key_hash: Sha256::digest(keys.auth_key.as_bytes()).into(),
        }
    }

    pub(crate) fn matches(&self, keys: &DerivedKeys) -> bool {
        let hash: [u8; 32] = Sha256::digest(keys.auth_key.as_bytes()).into();
        hash.ct_eq(&self.auth_key_hash).into()
    }
}

/// Derives the keys from the master password, which is slow and takes a lot of memory on purpose.
pub(crate) async fn derive(
    password: Zeroizing<String>,
    account_key: AccountKey,
    kdf: &KdfSettings,
) -> Result<DerivedKeys> {
    // Settings that would make the password easier to guess are refused
    let params = KdfParams::new(kdf.memory_kib, kdf.iterations, kdf.parallelism)?;
    let salt = kdf
        .salt
        .0
        .as_slice()
        .try_into()
        .map_err(|_| vault_crypto::Error::InvalidFormat)?;
    tokio::task::spawn_blocking(move || {
        derive_password_keys(&password, &account_key, &salt, params)
    })
    .await
    .map_err(|error| Error::new(codes::ENCRYPTION_FAILED, error.to_string()))?
    .map_err(Error::from)
}

/// Settings for a new password.
pub(crate) fn new_kdf_settings() -> Result<KdfSettings> {
    let params = KdfParams::DEFAULT;
    Ok(KdfSettings {
        salt: Bytes(KdfParams::generate_salt()?.to_vec()),
        memory_kib: params.memory_kib(),
        iterations: params.iterations(),
        parallelism: params.parallelism(),
    })
}

fn wrap(user_key: Option<&UserKey>, wrapping_key: &WrappingKey) -> Result<Option<Bytes>> {
    Ok(user_key
        .map(|user_key| user_key.wrap(wrapping_key))
        .transpose()?
        .map(Bytes))
}

pub(crate) fn seal_password(
    kdf: KdfSettings,
    keys: &DerivedKeys,
    user_key: Option<&UserKey>,
) -> Result<NewPassword> {
    Ok(NewPassword {
        kdf,
        auth_key: auth_key_bytes(keys),
        wrapped_user_key: wrap(user_key, &keys.wrapping_key)?,
    })
}

pub(crate) fn seal_recovery(
    recovery_key: &RecoveryKey,
    user_key: Option<&UserKey>,
) -> Result<NewRecovery> {
    let keys = recovery_key.derive_keys()?;
    Ok(NewRecovery {
        auth_key: auth_key_bytes(&keys),
        wrapped_user_key: wrap(user_key, &keys.wrapping_key)?,
    })
}

pub(crate) fn auth_key_bytes(keys: &DerivedKeys) -> Bytes {
    Bytes(keys.auth_key.as_bytes().to_vec())
}

pub(crate) fn parse_user_id(text: &str) -> Result<Uuid> {
    Uuid::parse_str(text).map_err(|_| vault_crypto::Error::InvalidFormat.into())
}
