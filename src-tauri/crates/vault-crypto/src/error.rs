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

use std::fmt;

/// The reasons an operation can fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The data is too short, too long or otherwise malformed.
    InvalidFormat,
    /// The data was made by a newer version of the library.
    UnsupportedVersion,
    /// The key is wrong, or the data has been changed or belongs somewhere else.
    Decryption,
    /// The signature doesn't match the data and its supposed signer.
    Signature,
    /// A public key is not usable.
    InvalidPublicKey,
    /// The typed account key or recovery key contains a mistake.
    InvalidKeyText,
    /// The password is empty.
    EmptyPassword,
    /// The key derivation settings are too weak or too heavy to be accepted.
    KdfParams,
    /// The key derivation failed, usually because there isn't enough memory.
    Kdf,
    /// The revision is older than one already seen.
    OlderRevision,
    /// The version number can't be increased any further.
    VersionOverflow,
    /// The operating system didn't provide random data.
    Randomness,
}

/// The result type of the library.
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidFormat => "the data is malformed",
            Self::UnsupportedVersion => "the data was made by a newer version",
            Self::Decryption => "the key is wrong or the data has been changed",
            Self::Signature => "the signature is not valid",
            Self::InvalidPublicKey => "the public key is not valid",
            Self::InvalidKeyText => "the key contains a typing mistake",
            Self::EmptyPassword => "the password is empty",
            Self::KdfParams => "the key derivation settings are not acceptable",
            Self::Kdf => "the key derivation failed",
            Self::OlderRevision => "the data is older than what has already been seen",
            Self::VersionOverflow => "the version number is too large",
            Self::Randomness => "random data is not available",
        })
    }
}

impl std::error::Error for Error {}
