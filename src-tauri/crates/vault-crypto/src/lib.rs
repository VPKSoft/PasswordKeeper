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

//! End-to-end encryption for PasswordKeeper.
//!
//! Everything here runs on the user's own device. The server stores what this library produces, but
//! can't open it. See `README.md` for the design, the data formats and the known limits.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod aead;
mod content;
mod error;
mod key_text;
mod keys;
mod message;
mod padding;
mod password;
mod secret;
mod sharing;
#[cfg(test)]
mod tests;

pub use content::{
    open_directory_properties, open_entry, open_settings, seal_directory_properties, seal_entry,
    seal_settings, SealedContent, SealedEntry,
};
pub use error::{Error, Result};
pub use keys::{
    DirectoryKey, GroupKeyPair, GroupPublicKey, KeyDigest, UserKey, UserKeyPair, UserPublicKeys,
};
pub use password::{
    derive_password_keys, AccountKey, AuthKey, DerivedKeys, KdfParams, RecoveryKey, WrappingKey,
    SALT_LEN,
};
pub use sharing::{
    open_directory_key, open_group_key, share_directory_key, share_group_key, sign_membership,
    sign_permission, verify_membership, verify_permission, KeyShare, Membership, Permission,
    PermissionGrant, PrivateRecipient, PublicRecipient, RecipientId,
};
pub use uuid::Uuid;

/// The length of an Ed25519 signature in bytes.
pub const SIGNATURE_LEN: usize = 64;

/// Checks that the server hasn't returned an older revision than the one this device has already seen.
///
/// Sealed data proves which revision it is, but only the device can know that a newer one exists.
pub fn ensure_not_older(last_seen: u64, received: u64) -> Result<()> {
    if received < last_seen {
        return Err(Error::OlderRevision);
    }
    Ok(())
}
