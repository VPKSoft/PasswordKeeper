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

//! The copy of the vault on this device, for reading it without a connection.
//!
//! The copy contains what the server has sent, still encrypted. Opening it needs the master password and the account key,
//! like signing in does. The next sign-in continues from it, so older data than before is noticed also then.

use crate::{
    data::SyncedData,
    models::{KdfSettings, UserInfo, VaultKeys},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};
use tempfile::NamedTempFile;

/// Copies of other versions are ignored, and replaced after the next sign-in.
const VERSION: u32 = 1;

/// Stores a copy of the encrypted vault of each user on this device.
pub trait OfflineStore: Send + Sync + 'static {
    /// Gets a copy, if there is one that can be read.
    fn load(&self, server: &str, user_name: &str) -> Option<Vec<u8>>;
    /// Saves a copy over an earlier one, and tells if it succeeded.
    fn save(&self, server: &str, user_name: &str, copy: &[u8]) -> bool;
    /// Removes a copy, and tells if there is none left.
    fn remove(&self, server: &str, user_name: &str) -> bool;
}

/// Keeps the copies as files in a folder.
pub struct FolderStore(PathBuf);

impl FolderStore {
    /// The folder is created when it is needed.
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    fn path(&self, server: &str, user_name: &str) -> PathBuf {
        // A hash has no characters that aren't allowed in a file name
        let hash = Sha256::digest(format!("{user_name}@{server}"));
        let name: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
        self.0.join(name + ".json")
    }

    fn replace(&self, path: PathBuf, copy: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;
        // The earlier copy stays if anything goes wrong
        let mut file = NamedTempFile::new_in(&self.0)?;
        file.write_all(copy)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

impl OfflineStore for FolderStore {
    fn load(&self, server: &str, user_name: &str) -> Option<Vec<u8>> {
        fs::read(self.path(server, user_name)).ok()
    }

    fn save(&self, server: &str, user_name: &str, copy: &[u8]) -> bool {
        self.replace(self.path(server, user_name), copy).is_ok()
    }

    fn remove(&self, server: &str, user_name: &str) -> bool {
        match fs::remove_file(self.path(server, user_name)) {
            Ok(()) => true,
            Err(error) => error.kind() == io::ErrorKind::NotFound,
        }
    }
}

/// Keeps no copies.
pub struct NoOfflineStore;

impl OfflineStore for NoOfflineStore {
    fn load(&self, _: &str, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn save(&self, _: &str, _: &str, _: &[u8]) -> bool {
        false
    }

    fn remove(&self, _: &str, _: &str) -> bool {
        true
    }
}

#[derive(Deserialize)]
pub(crate) struct OfflineCopy {
    version: u32,
    pub(crate) user: UserInfo,
    pub(crate) kdf: KdfSettings,
    pub(crate) keys: VaultKeys,
    pub(crate) data: SyncedData,
}

impl OfflineCopy {
    pub(crate) fn read(copy: &[u8]) -> Option<Self> {
        let copy: Self = serde_json::from_slice(copy).ok()?;
        (copy.version == VERSION).then_some(copy)
    }

    pub(crate) fn write(
        user: &UserInfo,
        kdf: &KdfSettings,
        keys: &VaultKeys,
        data: &SyncedData,
    ) -> Option<Vec<u8>> {
        #[derive(Serialize)]
        struct Copy<'a> {
            version: u32,
            user: &'a UserInfo,
            kdf: &'a KdfSettings,
            keys: &'a VaultKeys,
            data: &'a SyncedData,
        }
        serde_json::to_vec(&Copy {
            version: VERSION,
            user,
            kdf,
            keys,
            data,
        })
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_store_keeps_users_apart() {
        let folder = tempfile::tempdir().unwrap();
        let store = FolderStore::new(folder.path().join("new"));
        let server = "https://passwords.example.com";
        assert!(store.load(server, "alice").is_none());
        assert!(store.remove(server, "alice"));
        assert!(store.save(server, "alice", b"1") && store.save(server, "bob", b"2"));
        assert!(store.save(server, "alice", b"3"));
        assert_eq!(store.load(server, "alice").unwrap(), b"3");
        assert!(store.load("https://other.example.com", "alice").is_none());
        assert!(store.remove(server, "alice"));
        assert!(store.load(server, "alice").is_none());
        assert_eq!(store.load(server, "bob").unwrap(), b"2");
    }
}
