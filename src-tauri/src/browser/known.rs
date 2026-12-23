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

//! The browsers the user has accepted, and whether they may connect at all.

use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

/// The public signing key of the extension in one browser. It identifies the browser.
pub type BrowserKey = [u8; 32];

/// A browser that has been paired.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownBrowser {
    /// The name the extension gave, only for displaying.
    pub name: String,
    pub key: BrowserKey,
    /// When these happened, in milliseconds since 1970.
    pub paired_at: u64,
    pub used_at: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub is_enabled: bool,
    pub browsers: Vec<KnownBrowser>,
}

/// The settings and the file they are in.
pub struct SettingsFile {
    file: PathBuf,
    settings: Settings,
}

pub fn now() -> u64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.ok()
        .and_then(|time| time.as_millis().try_into().ok())
        .unwrap_or_default()
}

impl SettingsFile {
    /// Reads the file. If that fails, no browser may connect.
    pub fn open(file: PathBuf) -> Self {
        let settings = fs::read(&file)
            .ok()
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        Self { file, settings }
    }

    pub fn get(&self) -> &Settings {
        &self.settings
    }

    pub fn find(&self, key: &BrowserKey) -> Option<&KnownBrowser> {
        self.settings
            .browsers
            .iter()
            .find(|known| known.key == *key)
    }

    /// Changes the settings. If they can't be saved, the change isn't made.
    pub fn change(&mut self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let mut settings = self.settings.clone();
        change(&mut settings);
        let folder = self.file.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(folder)?;
        let mut file = NamedTempFile::new_in(folder)?;
        file.write_all(&serde_json::to_vec(&settings)?)?;
        file.as_file().sync_all()?;
        file.persist(&self.file)?;
        self.settings = settings;
        Ok(())
    }
}
