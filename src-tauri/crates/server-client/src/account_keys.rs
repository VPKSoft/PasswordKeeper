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

//! Where the account key is kept on this device.

use std::{collections::HashMap, sync::Mutex};
use vault_crypto::AccountKey;
use zeroize::Zeroizing;

/// Stores the account key of each user on this device.
pub trait AccountKeyStore: Send + Sync + 'static {
    /// Gets a key, if there is one that can be read.
    fn load(&self, server: &str, user_name: &str) -> Option<AccountKey>;
    /// Saves a key over an earlier one, and tells if it succeeded.
    fn save(&self, server: &str, user_name: &str, key: &AccountKey) -> bool;
}

fn entry_name(server: &str, user_name: &str) -> String {
    format!("{user_name}@{server}")
}

/// The credential store of the operating system: Credential Manager on Windows, Keychain on macOS
/// and Secret Service on Linux.
pub struct SystemStore;

impl SystemStore {
    const SERVICE: &'static str = "PasswordKeeper account key";

    fn entry(server: &str, user_name: &str) -> Option<keyring::Entry> {
        keyring::Entry::new(Self::SERVICE, &entry_name(server, user_name)).ok()
    }
}

impl AccountKeyStore for SystemStore {
    fn load(&self, server: &str, user_name: &str) -> Option<AccountKey> {
        let text = Zeroizing::new(Self::entry(server, user_name)?.get_password().ok()?);
        AccountKey::from_text(&text).ok()
    }

    fn save(&self, server: &str, user_name: &str, key: &AccountKey) -> bool {
        Self::entry(server, user_name)
            .is_some_and(|entry| entry.set_password(&key.to_text()).is_ok())
    }
}

/// Keeps the keys only in memory, for tests.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, AccountKey>>);

impl AccountKeyStore for MemoryStore {
    fn load(&self, server: &str, user_name: &str) -> Option<AccountKey> {
        let keys = self.0.lock().ok()?;
        keys.get(&entry_name(server, user_name)).cloned()
    }

    fn save(&self, server: &str, user_name: &str, key: &AccountKey) -> bool {
        self.0
            .lock()
            .map(|mut keys| keys.insert(entry_name(server, user_name), key.clone()))
            .is_ok()
    }
}
