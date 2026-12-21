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

//! Keys that come from the user: the master password, the account key and the recovery key.

use crate::{
    key_text,
    message::Message,
    secret::{random, Secret, KEY_LEN},
    Error, Result,
};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use hkdf::Hkdf;
use sha2::Sha512;
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, Zeroizing};

/// The length of the salt of the key derivation in bytes.
pub const SALT_LEN: usize = 32;

/// The Argon2id settings. The server stores them, so they are checked before use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
}

impl KdfParams {
    /// The settings for new accounts: 256 MiB of memory, 3 iterations and 4 lanes.
    pub const DEFAULT: Self = Self {
        memory_kib: 256 * 1024,
        iterations: 3,
        parallelism: 4,
    };

    /// Checks the settings.
    ///
    /// Weak ones are refused so that a compromised server can't make the password easier to guess,
    /// and very heavy ones so that it can't make the app hang or run out of memory.
    pub fn new(memory_kib: u32, iterations: u32, parallelism: u32) -> Result<Self> {
        let accepted = (64 * 1024..=2 * 1024 * 1024).contains(&memory_kib)
            && (3..=20).contains(&iterations)
            && (1..=16).contains(&parallelism);
        if !accepted {
            return Err(Error::KdfParams);
        }
        Ok(Self {
            memory_kib,
            iterations,
            parallelism,
        })
    }

    /// Creates a random salt. Use a new one each time the password changes.
    pub fn generate_salt() -> Result<[u8; SALT_LEN]> {
        random()
    }

    /// The amount of memory in KiB.
    pub fn memory_kib(&self) -> u32 {
        self.memory_kib
    }

    /// The number of passes over the memory.
    pub fn iterations(&self) -> u32 {
        self.iterations
    }

    /// The number of lanes calculated at the same time.
    pub fn parallelism(&self) -> u32 {
        self.parallelism
    }
}

impl Default for KdfParams {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Proves to the server that the user knows the password. It can't decrypt anything.
#[derive(Clone, Debug)]
pub struct AuthKey(Secret);

impl AuthKey {
    /// The bytes to send to the server.
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        self.0.as_bytes()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WrappingKeySource {
    Password = 1,
    Recovery = 2,
}

/// Encrypts the user key. It never leaves the device.
#[derive(Clone, Debug)]
pub struct WrappingKey {
    pub(crate) key: Secret,
    pub(crate) source: WrappingKeySource,
}

/// The two keys derived from the master password or the recovery key.
#[derive(Clone, Debug)]
pub struct DerivedKeys {
    /// Sent to the server to sign in.
    pub auth_key: AuthKey,
    /// Stays on the device and opens the user key.
    pub wrapping_key: WrappingKey,
}

fn split_keys(source: WrappingKeySource, input: &[u8]) -> Result<DerivedKeys> {
    let salt = Message::new("derive keys").u8(source as u8).finish();
    let hkdf = Hkdf::<Sha512>::new(Some(&salt), input);
    let expand = |label| {
        let mut output = Zeroizing::new([0u8; KEY_LEN]);
        hkdf.expand(&Message::new(label).finish(), output.as_mut_slice())
            .map_err(|_| Error::Kdf)?;
        Secret::from_slice(output.as_slice())
    };
    Ok(DerivedKeys {
        auth_key: AuthKey(expand("auth key")?),
        wrapping_key: WrappingKey {
            key: expand("wrapping key")?,
            source,
        },
    })
}

/// Derives the keys of a user from the master password and the account key.
///
/// Both are needed, so a stolen database can't be used to guess the password. The password is
/// normalized (Unicode NFKC), as systems can encode the same letters differently.
pub fn derive_password_keys(
    password: &str,
    account_key: &AccountKey,
    salt: &[u8; SALT_LEN],
    params: KdfParams,
) -> Result<DerivedKeys> {
    if password.is_empty() {
        return Err(Error::EmptyPassword);
    }
    // NFKC can make text up to 11 times longer. Reserving enough avoids leaving copies in memory
    let mut normalized = Zeroizing::new(String::with_capacity(password.len().saturating_mul(12)));
    normalized.extend(password.nfkc());

    let argon_params = Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(KEY_LEN),
    )
    .map_err(|_| Error::KdfParams)?;
    let mut memory = Vec::new();
    memory
        .try_reserve_exact(argon_params.block_count())
        .map_err(|_| Error::Kdf)?;
    memory.resize(argon_params.block_count(), Block::default());

    let mut input = Zeroizing::new([0u8; KEY_LEN * 2]);
    let result = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params)
        .hash_password_into_with_memory(
            normalized.as_bytes(),
            salt,
            &mut input[..KEY_LEN],
            &mut memory,
        );
    memory.iter_mut().for_each(Zeroize::zeroize);
    result.map_err(|_| Error::Kdf)?;

    input[KEY_LEN..].copy_from_slice(account_key.0.as_bytes());
    split_keys(WrappingKeySource::Password, input.as_slice())
}

/// A random key stored on the user's devices, needed together with the master password.
#[derive(Clone, Debug)]
pub struct AccountKey(Secret);

impl AccountKey {
    const PREFIX: &'static str = "PKA";

    /// Creates a new key.
    pub fn generate() -> Result<Self> {
        Secret::generate().map(Self)
    }

    /// The key as text, to be typed on a new device.
    pub fn to_text(&self) -> Zeroizing<String> {
        key_text::encode(Self::PREFIX, &self.0)
    }

    /// Reads a typed key.
    pub fn from_text(text: &str) -> Result<Self> {
        key_text::decode(Self::PREFIX, text).map(Self)
    }
}

/// A random key the user keeps in a safe place, used if the password or the account key is lost.
#[derive(Clone, Debug)]
pub struct RecoveryKey(Secret);

impl RecoveryKey {
    const PREFIX: &'static str = "PKR";

    /// Creates a new key.
    pub fn generate() -> Result<Self> {
        Secret::generate().map(Self)
    }

    /// The key as text, to be printed or saved.
    pub fn to_text(&self) -> Zeroizing<String> {
        key_text::encode(Self::PREFIX, &self.0)
    }

    /// Reads a typed key.
    pub fn from_text(text: &str) -> Result<Self> {
        key_text::decode(Self::PREFIX, text).map(Self)
    }

    /// Derives the keys used to sign in and to open the user key without the password.
    ///
    /// The key is random, so it doesn't need the slow derivation that a password does.
    pub fn derive_keys(&self) -> Result<DerivedKeys> {
        split_keys(WrappingKeySource::Recovery, self.0.as_bytes())
    }
}
