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

//! Encryption with a symmetric key: AES-256-GCM-SIV with a key commitment.
//!
//! Layout: version (1 byte), salt (32), commitment (32), ciphertext, tag (16).
//!
//! The encryption key, the nonce and the commitment are derived from the key, the random salt and
//! the context. Each value is therefore encrypted with a key of its own, and a value can't be made
//! that opens with two different keys.

use crate::{
    message::Message,
    secret::{random, KEY_LEN},
    Error, Result,
};
use aes_gcm_siv::{
    aead::{Aead, KeyInit, Payload},
    Aes256GcmSiv, Nonce,
};
use hkdf::Hkdf;
use sha2::Sha512;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const VERSION: u8 = 1;
const SALT_LEN: usize = 32;
const NONCE_LEN: usize = 12;
const COMMITMENT_LEN: usize = 32;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = 1 + SALT_LEN + COMMITMENT_LEN;

struct Derived {
    cipher: Aes256GcmSiv,
    nonce: [u8; NONCE_LEN],
    commitment: [u8; COMMITMENT_LEN],
}

fn derive(key: &[u8; KEY_LEN], salt: &[u8], context: &[u8]) -> Result<Derived> {
    let info = Message::new("seal").bytes(context).finish();
    let mut output = Zeroizing::new([0u8; KEY_LEN + NONCE_LEN + COMMITMENT_LEN]);
    Hkdf::<Sha512>::new(Some(salt), key)
        .expand(&info, output.as_mut_slice())
        .map_err(|_| Error::InvalidFormat)?;

    let (cipher_key, rest) = output.split_at(KEY_LEN);
    let (nonce_part, commitment_part) = rest.split_at(NONCE_LEN);
    let mut nonce = [0; NONCE_LEN];
    nonce.copy_from_slice(nonce_part);
    let mut commitment = [0; COMMITMENT_LEN];
    commitment.copy_from_slice(commitment_part);

    Ok(Derived {
        cipher: Aes256GcmSiv::new_from_slice(cipher_key).map_err(|_| Error::InvalidFormat)?,
        nonce,
        commitment,
    })
}

/// Encrypts data so that it opens only with the same key and context.
pub(crate) fn seal(key: &[u8; KEY_LEN], context: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    let salt = random::<SALT_LEN>()?;
    let derived = derive(key, &salt, context)?;
    let payload = Payload {
        msg: plaintext,
        aad: context,
    };
    let ciphertext = derived
        .cipher
        .encrypt(&Nonce::from(derived.nonce), payload)
        .map_err(|_| Error::InvalidFormat)?;

    let mut sealed = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    sealed.push(VERSION);
    sealed.extend_from_slice(&salt);
    sealed.extend_from_slice(&derived.commitment);
    sealed.extend_from_slice(&ciphertext);
    Ok(sealed)
}

/// Decrypts data made by [`seal`].
pub(crate) fn open(
    key: &[u8; KEY_LEN],
    context: &[u8],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    match sealed.first() {
        None => return Err(Error::InvalidFormat),
        Some(&VERSION) => {}
        Some(_) => return Err(Error::UnsupportedVersion),
    }
    if sealed.len() < HEADER_LEN + TAG_LEN {
        return Err(Error::InvalidFormat);
    }

    let (header, ciphertext) = sealed.split_at(HEADER_LEN);
    let (salt, commitment) = header[1..].split_at(SALT_LEN);
    let derived = derive(key, salt, context)?;
    if !bool::from(derived.commitment.ct_eq(commitment)) {
        return Err(Error::Decryption);
    }

    let payload = Payload {
        msg: ciphertext,
        aad: context,
    };
    derived
        .cipher
        .decrypt(&Nonce::from(derived.nonce), payload)
        .map(Zeroizing::new)
        .map_err(|_| Error::Decryption)
}
