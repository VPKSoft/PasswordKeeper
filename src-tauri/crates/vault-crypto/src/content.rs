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

//! Encrypting entries, directory properties and user settings.

use crate::{
    aead,
    keys::{DirectoryKey, UserKey, UserKeyPair, UserPublicKeys},
    message::Message,
    padding::{pad, unpad},
    secret::Secret,
    Result, SIGNATURE_LEN,
};
use uuid::Uuid;
use zeroize::Zeroizing;

/// An encrypted entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedEntry {
    /// The key of the entry, encrypted with the directory key.
    pub wrapped_key: Vec<u8>,
    /// The contents, encrypted with the key of the entry.
    pub content: Vec<u8>,
    /// The signature of the user who saved the entry.
    pub signature: [u8; SIGNATURE_LEN],
}

/// Other encrypted contents that are signed by the user who saved them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedContent {
    /// The encrypted contents.
    pub content: Vec<u8>,
    /// The signature of the user who saved them.
    pub signature: [u8; SIGNATURE_LEN],
}

fn entry_context(
    key: &DirectoryKey,
    entry_id: Uuid,
    revision: u64,
    author: &UserPublicKeys,
) -> Vec<u8> {
    Message::new("entry")
        .id(key.directory_id)
        .u32(key.version)
        .id(entry_id)
        .u64(revision)
        .id(author.user_id)
        .u32(author.version)
        .finish()
}

fn entry_message(context: &[u8], wrapped_key: &[u8], content: &[u8]) -> Vec<u8> {
    Message::new("signed entry")
        .bytes(context)
        .bytes(wrapped_key)
        .bytes(content)
        .finish()
}

/// Encrypts an entry with a new random key and signs it.
///
/// The revision must grow with every save.
pub fn seal_entry(
    key: &DirectoryKey,
    entry_id: Uuid,
    revision: u64,
    content: &[u8],
    author: &UserKeyPair,
) -> Result<SealedEntry> {
    let context = entry_context(key, entry_id, revision, author.public_keys());
    let entry_key = Secret::generate()?;
    let wrapped_key = aead::seal(key.key.as_bytes(), &context, entry_key.as_bytes())?;
    let content = aead::seal(entry_key.as_bytes(), &context, &pad(content)?)?;
    let signature = author.sign(&entry_message(&context, &wrapped_key, &content));
    Ok(SealedEntry {
        wrapped_key,
        content,
        signature,
    })
}

/// Checks and decrypts an entry.
///
/// The caller must check that the author was allowed to write to the directory, and with
/// [`ensure_not_older`](crate::ensure_not_older) that the revision is not an old one.
pub fn open_entry(
    key: &DirectoryKey,
    entry_id: Uuid,
    revision: u64,
    sealed: &SealedEntry,
    author: &UserPublicKeys,
) -> Result<Zeroizing<Vec<u8>>> {
    let context = entry_context(key, entry_id, revision, author);
    author.verify_signature(
        &entry_message(&context, &sealed.wrapped_key, &sealed.content),
        &sealed.signature,
    )?;
    let entry_key = Secret::from_slice(&aead::open(
        key.key.as_bytes(),
        &context,
        &sealed.wrapped_key,
    )?)?;
    unpad(&aead::open(
        entry_key.as_bytes(),
        &context,
        &sealed.content,
    )?)
}

fn properties_context(key: &DirectoryKey, revision: u64, author: &UserPublicKeys) -> Vec<u8> {
    Message::new("directory properties")
        .id(key.directory_id)
        .u32(key.version)
        .u64(revision)
        .id(author.user_id)
        .u32(author.version)
        .finish()
}

fn properties_message(context: &[u8], content: &[u8]) -> Vec<u8> {
    Message::new("signed directory properties")
        .bytes(context)
        .bytes(content)
        .finish()
}

/// Encrypts and signs the name and options of a directory.
pub fn seal_directory_properties(
    key: &DirectoryKey,
    revision: u64,
    properties: &[u8],
    author: &UserKeyPair,
) -> Result<SealedContent> {
    let context = properties_context(key, revision, author.public_keys());
    let content = aead::seal(key.key.as_bytes(), &context, &pad(properties)?)?;
    let signature = author.sign(&properties_message(&context, &content));
    Ok(SealedContent { content, signature })
}

/// Checks and decrypts the name and options of a directory.
///
/// The caller must check that the author was allowed to change them.
pub fn open_directory_properties(
    key: &DirectoryKey,
    revision: u64,
    sealed: &SealedContent,
    author: &UserPublicKeys,
) -> Result<Zeroizing<Vec<u8>>> {
    let context = properties_context(key, revision, author);
    author.verify_signature(
        &properties_message(&context, &sealed.content),
        &sealed.signature,
    )?;
    unpad(&aead::open(key.key.as_bytes(), &context, &sealed.content)?)
}

fn settings_context(user_id: Uuid, revision: u64) -> Vec<u8> {
    Message::new("user settings")
        .id(user_id)
        .u64(revision)
        .finish()
}

/// Encrypts the settings of a user. Only the user has the key, so no signature is needed.
pub fn seal_settings(key: &UserKey, revision: u64, settings: &[u8]) -> Result<Vec<u8>> {
    aead::seal(
        key.key.as_bytes(),
        &settings_context(key.user_id, revision),
        &pad(settings)?,
    )
}

/// Decrypts the settings of a user.
pub fn open_settings(key: &UserKey, revision: u64, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    unpad(&aead::open(
        key.key.as_bytes(),
        &settings_context(key.user_id, revision),
        sealed,
    )?)
}
