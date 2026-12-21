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

//! The encrypted data of the user's vault, and opening and sealing it.

use crate::{
    error::codes,
    keys::Vault,
    models::{
        Bytes, EntryChanges, OpenedDirectory, OpenedEntry, SealedSettings, UserSettings,
        VaultContents,
    },
    Error, Result,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
};
use uuid::Uuid;
use vault_crypto::{
    open_directory_key, open_directory_properties, open_entry, open_settings,
    seal_directory_properties, seal_entry, share_directory_key, DirectoryKey, KeyShare,
    PrivateRecipient, PublicRecipient, UserPublicKeys,
};

/// The largest entry the server accepts: 1 MiB after padding, and what the encryption adds.
const MAX_ENTRY_LEN: usize = 1024 * 1024 + 81;

/// How many entries the server saves, and how many it deletes, in one request.
const MAX_CHANGES: usize = 100;

/// Whose key signed something.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signer {
    user_id: Uuid,
    key_version: u32,
}

/// A version of a directory key, encrypted for the user.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SharedKey {
    version: u32,
    recipient_key_version: u32,
    wrapped_key: Bytes,
    signature: Bytes,
    signed_by: Signer,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SealedDirectory {
    id: Uuid,
    is_personal: bool,
    change_number: u64,
    revision: u64,
    key_version: u32,
    properties: Bytes,
    signature: Bytes,
    signed_by: Signer,
    keys: Vec<SharedKey>,
}

/// An encrypted entry. A deleted one has no content when synchronizing.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SealedEntry {
    id: Uuid,
    directory_id: Uuid,
    revision: u64,
    key_version: u32,
    wrapped_key: Option<Bytes>,
    content: Option<Bytes>,
    signature: Bytes,
    signed_by: Signer,
    created_at: String,
    saved_at: String,
    deleted_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncResult {
    directories: Vec<SealedDirectory>,
    entries: Vec<SealedEntry>,
    pub(crate) has_more: bool,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KnownDirectory {
    id: Uuid,
    change_number: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewDirectory {
    pub(crate) id: Uuid,
    properties: Bytes,
    signature: Bytes,
    wrapped_key: Bytes,
    wrapped_key_signature: Bytes,
    signed_by_key_version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryUpdate {
    revision: u64,
    key_version: u32,
    properties: Bytes,
    signature: Bytes,
    signed_by_key_version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedEntry {
    id: Uuid,
    directory_id: Uuid,
    revision: u64,
    key_version: u32,
    wrapped_key: Bytes,
    content: Bytes,
    signature: Bytes,
    signed_by_key_version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeletedEntry {
    id: Uuid,
    directory_id: Uuid,
    revision: u64,
}

/// Changes that the server saves all or none of.
#[derive(Default, Serialize)]
pub(crate) struct ChangeRequest {
    saved: Vec<SavedEntry>,
    deleted: Vec<DeletedEntry>,
}

fn malformed() -> Error {
    vault_crypto::Error::InvalidFormat.into()
}

fn older() -> Error {
    Error::new(
        codes::OLDER_DATA,
        "The server returned older data than before.",
    )
}

pub(crate) fn directory_not_found() -> Error {
    Error::new(codes::DIRECTORY_NOT_FOUND, "There is no such directory.")
}

fn entry_not_found() -> Error {
    Error::new(codes::ENTRY_NOT_FOUND, "There is no such entry.")
}

pub(crate) fn parse_id(text: &str) -> Result<Uuid> {
    Uuid::parse_str(text).map_err(|_| Error::new(codes::INVALID_REQUEST, "The ID is not valid."))
}

fn signature(bytes: &Bytes) -> Result<[u8; vault_crypto::SIGNATURE_LEN]> {
    bytes.0.as_slice().try_into().map_err(|_| malformed())
}

fn to_text(content: &[u8]) -> Result<String> {
    String::from_utf8(content.to_vec()).map_err(|_| malformed())
}

/// Everything received from the server, still encrypted.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct SyncedData {
    directories: BTreeMap<Uuid, SealedDirectory>,
    /// Includes the deleted ones, so that the server can't bring them back unnoticed.
    entries: BTreeMap<Uuid, SealedEntry>,
    /// The entries that have changed or disappeared since the app last got them.
    #[serde(skip)]
    changed: BTreeSet<Uuid>,
    settings: Option<SealedSettings>,
    /// When everything was last received, in milliseconds since 1970.
    pub(crate) synced_at: Option<u64>,
}

impl SyncedData {
    /// Where to continue from.
    pub(crate) fn known(&self) -> Vec<KnownDirectory> {
        self.directories
            .values()
            .map(|directory| KnownDirectory {
                id: directory.id,
                change_number: directory.change_number,
            })
            .collect()
    }

    /// Takes in the changes, unless they are older than what is already here. Tells if there were any.
    pub(crate) fn apply(&mut self, result: SyncResult) -> Result<bool> {
        let directories: BTreeMap<_, _> = result
            .directories
            .into_iter()
            .map(|directory| (directory.id, directory))
            .collect();
        for directory in directories.values() {
            if let Some(known) = self.directories.get(&directory.id) {
                if directory.change_number < known.change_number
                    || directory.revision < known.revision
                {
                    return Err(older());
                }
            }
        }
        for entry in &result.entries {
            if !directories.contains_key(&entry.directory_id) {
                return Err(malformed());
            }
            if let Some(known) = self.entries.get(&entry.id) {
                if entry.directory_id != known.directory_id {
                    return Err(malformed());
                }
                // Restoring a deleted entry makes a new revision
                let is_brought_back = entry.revision == known.revision
                    && known.deleted_at.is_some()
                    && entry.deleted_at.is_none();
                if entry.revision < known.revision || is_brought_back {
                    return Err(older());
                }
            }
        }

        let is_same = |(new, old): (&SealedDirectory, &SealedDirectory)| {
            (new.id, new.change_number, new.revision) == (old.id, old.change_number, old.revision)
        };
        let is_changed = !result.entries.is_empty()
            || directories.len() != self.directories.len()
            || !directories
                .values()
                .zip(self.directories.values())
                .all(is_same);

        self.directories = directories;
        let changed = &mut self.changed;
        let known_directories = &self.directories;
        self.entries.retain(|id, entry| {
            let is_kept = known_directories.contains_key(&entry.directory_id);
            if !is_kept {
                changed.insert(*id);
            }
            is_kept
        });
        for entry in result.entries {
            changed.insert(entry.id);
            self.entries.insert(entry.id, entry);
        }
        Ok(is_changed)
    }

    /// Takes in the settings, unless they are older than what is already here. Tells if they changed.
    pub(crate) fn apply_settings(&mut self, settings: SealedSettings) -> Result<bool> {
        if let Some(known) = &self.settings {
            if settings.revision < known.revision {
                return Err(older());
            }
        }
        let is_changed = self.settings.as_ref() != Some(&settings);
        self.settings = Some(settings);
        Ok(is_changed)
    }

    pub(crate) fn open_settings(&self, vault: &Vault) -> Result<UserSettings> {
        let Some(sealed) = &self.settings else {
            return Ok(UserSettings {
                revision: 0,
                content: None,
            });
        };
        let content = match &sealed.content {
            Some(content) => {
                let content = open_settings(&vault.user_key, sealed.revision, &content.0)?;
                Some(to_text(&content)?)
            }
            None => None,
        };
        Ok(UserSettings {
            revision: sealed.revision,
            content,
        })
    }

    fn directory(&self, id: Uuid) -> Result<&SealedDirectory> {
        self.directories.get(&id).ok_or_else(directory_not_found)
    }

    /// Opens everything.
    pub(crate) fn open_all(&mut self, vault: &Vault) -> VaultContents {
        self.changed.clear();
        self.open(vault, self.entries.values(), Vec::new())
    }

    /// Opens the directories, and the entries that have changed since the last time.
    pub(crate) fn open_changed(&mut self, vault: &Vault) -> VaultContents {
        let changed = mem::take(&mut self.changed);
        let removed = changed
            .iter()
            .filter(|id| {
                self.entries
                    .get(id)
                    .is_none_or(|entry| entry.deleted_at.is_some())
            })
            .map(Uuid::to_string)
            .collect();
        let entries = changed.iter().filter_map(|id| self.entries.get(id));
        self.open(vault, entries, removed)
    }

    fn open<'a>(
        &self,
        vault: &Vault,
        entries: impl Iterator<Item = &'a SealedEntry>,
        removed: Vec<String>,
    ) -> VaultContents {
        let mut opener = Opener::new(vault);
        VaultContents {
            directories: self
                .directories
                .values()
                .map(|directory| OpenedDirectory {
                    id: directory.id.to_string(),
                    revision: directory.revision,
                    properties: opener.properties(directory).ok(),
                })
                .collect(),
            entries: entries
                .filter(|entry| entry.deleted_at.is_none())
                .filter_map(|entry| {
                    let directory = self.directories.get(&entry.directory_id)?;
                    Some(opener.entry(directory, entry))
                })
                .collect(),
            removed,
        }
    }

    /// Opens deleted entries of a directory.
    pub(crate) fn open_deleted(
        &self,
        vault: &Vault,
        directory_id: Uuid,
        entries: &[SealedEntry],
    ) -> Result<Vec<OpenedEntry>> {
        let directory = self.directory(directory_id)?;
        let mut opener = Opener::new(vault);
        entries
            .iter()
            .map(|entry| {
                if entry.directory_id != directory_id {
                    return Err(malformed());
                }
                Ok(opener.entry(directory, entry))
            })
            .collect()
    }

    /// Opens earlier versions of an entry.
    pub(crate) fn open_revisions(
        &self,
        vault: &Vault,
        entry_id: Uuid,
        revisions: &[SealedEntry],
    ) -> Result<Vec<OpenedEntry>> {
        let current = self.entries.get(&entry_id).ok_or_else(entry_not_found)?;
        let directory = self.directory(current.directory_id)?;
        let mut opener = Opener::new(vault);
        revisions
            .iter()
            .map(|entry| {
                if entry.id != entry_id || entry.directory_id != directory.id {
                    return Err(malformed());
                }
                Ok(opener.entry(directory, entry))
            })
            .collect()
    }

    pub(crate) fn seal_directory(vault: &Vault, properties: &str) -> Result<NewDirectory> {
        let me = vault.latest_pair()?;
        let key = DirectoryKey::generate(Uuid::now_v7())?;
        let share = share_directory_key(&key, PublicRecipient::User(me.public_keys()), me)?;
        let sealed = seal_directory_properties(&key, 1, properties.as_bytes(), me)?;
        Ok(NewDirectory {
            id: key.directory_id(),
            properties: Bytes(sealed.content),
            signature: Bytes(sealed.signature.to_vec()),
            wrapped_key: Bytes(share.wrapped_key),
            wrapped_key_signature: Bytes(share.signature.to_vec()),
            signed_by_key_version: me.public_keys().version(),
        })
    }

    pub(crate) fn seal_directory_update(
        &self,
        vault: &Vault,
        id: Uuid,
        revision: u64,
        properties: &str,
    ) -> Result<DirectoryUpdate> {
        let me = vault.latest_pair()?;
        let directory = self.directory(id)?;
        let mut opener = Opener::new(vault);
        let key = opener.key(directory, directory.key_version)?;
        let revision = next_revision(revision)?;
        let sealed = seal_directory_properties(key, revision, properties.as_bytes(), me)?;
        Ok(DirectoryUpdate {
            revision,
            key_version: directory.key_version,
            properties: Bytes(sealed.content),
            signature: Bytes(sealed.signature.to_vec()),
            signed_by_key_version: me.public_keys().version(),
        })
    }

    /// Encrypts the changes and divides them into requests. If they fit in one, all or none are saved.
    pub(crate) fn seal_changes(
        &self,
        vault: &Vault,
        changes: &EntryChanges,
    ) -> Result<Vec<ChangeRequest>> {
        let me = vault.latest_pair()?;
        let mut opener = Opener::new(vault);
        let mut saved = Vec::with_capacity(changes.saved.len());
        for entry in &changes.saved {
            let directory = self.directory(parse_id(&entry.directory_id)?)?;
            let key = opener.key(directory, directory.key_version)?;
            let id = match &entry.id {
                Some(id) => parse_id(id)?,
                None => Uuid::now_v7(),
            };
            let revision = next_revision(entry.revision)?;
            let sealed = seal_entry(key, id, revision, entry.content.as_bytes(), me)?;
            if sealed.content.len() > MAX_ENTRY_LEN {
                return Err(Error::new(
                    codes::ENTRY_TOO_LARGE,
                    "The entry is too large.",
                ));
            }
            saved.push(SavedEntry {
                id,
                directory_id: directory.id,
                revision,
                key_version: directory.key_version,
                wrapped_key: Bytes(sealed.wrapped_key),
                content: Bytes(sealed.content),
                signature: Bytes(sealed.signature.to_vec()),
                signed_by_key_version: me.public_keys().version(),
            });
        }
        let mut deleted = Vec::with_capacity(changes.deleted.len());
        for entry in &changes.deleted {
            let id = parse_id(&entry.id)?;
            let known = self.entries.get(&id).ok_or_else(entry_not_found)?;
            deleted.push(DeletedEntry {
                id,
                directory_id: known.directory_id,
                revision: entry.revision,
            });
        }
        Ok(divide(saved, deleted))
    }
}

fn next_revision(revision: u64) -> Result<u64> {
    revision
        .checked_add(1)
        .ok_or_else(|| vault_crypto::Error::VersionOverflow.into())
}

/// Divides the changes into requests the server accepts. Entries are saved before any are deleted, so that moving many
/// of them loses nothing if a request in the middle fails.
fn divide(saved: Vec<SavedEntry>, deleted: Vec<DeletedEntry>) -> Vec<ChangeRequest> {
    let mut requests = vec![ChangeRequest::default()];
    let mut len = 0;
    for entry in saved {
        let is_full = requests.last().is_some_and(|request| {
            request.saved.len() == MAX_CHANGES
                || (!request.saved.is_empty() && len + entry.content.0.len() > MAX_ENTRY_LEN)
        });
        if is_full {
            requests.push(ChangeRequest::default());
            len = 0;
        }
        len += entry.content.0.len();
        if let Some(request) = requests.last_mut() {
            request.saved.push(entry);
        }
    }
    for entry in deleted {
        if requests
            .last()
            .is_some_and(|request| request.deleted.len() == MAX_CHANGES)
        {
            requests.push(ChangeRequest::default());
        }
        if let Some(request) = requests.last_mut() {
            request.deleted.push(entry);
        }
    }
    requests.retain(|request| !request.saved.is_empty() || !request.deleted.is_empty());
    requests
}

/// Opens directories and entries. Each directory key is opened only once.
struct Opener<'a> {
    vault: &'a Vault,
    keys: HashMap<(Uuid, u32), Result<DirectoryKey>>,
}

impl<'a> Opener<'a> {
    fn new(vault: &'a Vault) -> Self {
        Self {
            vault,
            keys: HashMap::new(),
        }
    }

    /// The keys of the signer, who must have had the right to change the directory. In a personal directory that is only
    /// the user.
    fn signer(&self, directory: &SealedDirectory, signer: &Signer) -> Result<&'a UserPublicKeys> {
        let public = self.vault.pair(signer.key_version)?.public_keys();
        if !directory.is_personal || public.user_id() != signer.user_id {
            return Err(vault_crypto::Error::Signature.into());
        }
        Ok(public)
    }

    fn open_key(&self, directory: &SealedDirectory, version: u32) -> Result<DirectoryKey> {
        let shared = directory
            .keys
            .iter()
            .find(|key| key.version == version)
            .ok_or_else(malformed)?;
        let share = KeyShare {
            wrapped_key: shared.wrapped_key.0.clone(),
            signature: signature(&shared.signature)?,
        };
        let recipient = self.vault.pair(shared.recipient_key_version)?;
        Ok(open_directory_key(
            &share,
            directory.id,
            version,
            PrivateRecipient::User(recipient),
            self.signer(directory, &shared.signed_by)?,
        )?)
    }

    fn key(&mut self, directory: &SealedDirectory, version: u32) -> Result<&DirectoryKey> {
        let id = (directory.id, version);
        if !self.keys.contains_key(&id) {
            let key = self.open_key(directory, version);
            self.keys.insert(id, key);
        }
        match self.keys.get(&id) {
            Some(Ok(key)) => Ok(key),
            Some(Err(error)) => Err(error.clone()),
            None => Err(malformed()),
        }
    }

    fn properties(&mut self, directory: &SealedDirectory) -> Result<String> {
        let signer = self.signer(directory, &directory.signed_by)?;
        let sealed = vault_crypto::SealedContent {
            content: directory.properties.0.clone(),
            signature: signature(&directory.signature)?,
        };
        let key = self.key(directory, directory.key_version)?;
        let properties = open_directory_properties(key, directory.revision, &sealed, signer)?;
        to_text(&properties)
    }

    fn content(&mut self, directory: &SealedDirectory, entry: &SealedEntry) -> Result<String> {
        let (Some(wrapped_key), Some(content)) = (&entry.wrapped_key, &entry.content) else {
            return Err(malformed());
        };
        let signer = self.signer(directory, &entry.signed_by)?;
        let sealed = vault_crypto::SealedEntry {
            wrapped_key: wrapped_key.0.clone(),
            content: content.0.clone(),
            signature: signature(&entry.signature)?,
        };
        let key = self.key(directory, entry.key_version)?;
        to_text(&open_entry(key, entry.id, entry.revision, &sealed, signer)?)
    }

    fn entry(&mut self, directory: &SealedDirectory, entry: &SealedEntry) -> OpenedEntry {
        OpenedEntry {
            id: entry.id.to_string(),
            directory_id: directory.id.to_string(),
            revision: entry.revision,
            content: self.content(directory, entry).ok(),
            created_at: entry.created_at.clone(),
            saved_at: entry.saved_at.clone(),
            deleted_at: entry.deleted_at.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EntryToDelete, EntryToSave};

    /// A server that keeps what it is given, and can be made to lie.
    struct FakeServer {
        user_id: Uuid,
        directories: Vec<SealedDirectory>,
        entries: Vec<SealedEntry>,
    }

    impl FakeServer {
        fn signer(&self) -> Signer {
            Signer {
                user_id: self.user_id,
                key_version: 1,
            }
        }

        fn create(&mut self, directory: NewDirectory) {
            self.directories.push(SealedDirectory {
                id: directory.id,
                is_personal: true,
                change_number: 0,
                revision: 1,
                key_version: 1,
                properties: directory.properties,
                signature: directory.signature,
                signed_by: self.signer(),
                keys: vec![SharedKey {
                    version: 1,
                    recipient_key_version: 1,
                    wrapped_key: directory.wrapped_key,
                    signature: directory.wrapped_key_signature,
                    signed_by: self.signer(),
                }],
            });
        }

        fn save(&mut self, requests: Vec<ChangeRequest>) {
            for entry in requests.into_iter().flat_map(|request| request.saved) {
                let sealed = SealedEntry {
                    id: entry.id,
                    directory_id: entry.directory_id,
                    revision: entry.revision,
                    key_version: entry.key_version,
                    wrapped_key: Some(entry.wrapped_key),
                    content: Some(entry.content),
                    signature: entry.signature,
                    signed_by: self.signer(),
                    created_at: String::new(),
                    saved_at: String::new(),
                    deleted_at: None,
                };
                self.entries.retain(|known| known.id != sealed.id);
                self.entries.push(sealed);
                self.directories[0].change_number += 1;
            }
        }

        fn answer(&self) -> SyncResult {
            SyncResult {
                directories: self.directories.clone(),
                entries: self.entries.clone(),
                has_more: false,
            }
        }
    }

    fn new_entry(directory_id: Uuid, content: &str) -> EntryToSave {
        EntryToSave {
            id: None,
            directory_id: directory_id.to_string(),
            revision: 0,
            content: content.to_owned(),
        }
    }

    fn saving(saved: Vec<EntryToSave>) -> EntryChanges {
        EntryChanges {
            saved,
            deleted: Vec::new(),
        }
    }

    /// A vault with one directory and two entries, `first` and `second`.
    fn setup() -> (Vault, FakeServer, SyncedData) {
        let user_id = Uuid::now_v7();
        let vault = Vault::create(user_id).unwrap();
        let mut server = FakeServer {
            user_id,
            directories: Vec::new(),
            entries: Vec::new(),
        };
        let mut data = SyncedData::default();
        server.create(SyncedData::seal_directory(&vault, "properties").unwrap());
        data.apply(server.answer()).unwrap();
        let id = server.directories[0].id;
        let changes = saving(vec![new_entry(id, "first"), new_entry(id, "second")]);
        server.save(data.seal_changes(&vault, &changes).unwrap());
        data.apply(server.answer()).unwrap();
        (vault, server, data)
    }

    fn contents(vault: &Vault, server: &FakeServer) -> Vec<Option<String>> {
        let mut data = SyncedData::default();
        data.apply(server.answer()).unwrap();
        let opened = data.open_all(vault);
        opened.entries.into_iter().map(|e| e.content).collect()
    }

    #[test]
    fn saved_entries_open_and_changes_are_told_once() {
        let (vault, mut server, mut data) = setup();
        let opened = data.open_changed(&vault);
        assert_eq!(
            opened.directories[0].properties.as_deref(),
            Some("properties")
        );
        let texts: Vec<_> = opened
            .entries
            .iter()
            .map(|e| e.content.as_deref())
            .collect();
        assert_eq!(texts, [Some("first"), Some("second")]);
        assert!(data.open_changed(&vault).entries.is_empty());

        server.entries[0].deleted_at = Some(String::new());
        data.apply(server.answer()).unwrap();
        let opened = data.open_changed(&vault);
        assert_eq!(opened.removed, [server.entries[0].id.to_string()]);
        assert_eq!(data.open_all(&vault).entries.len(), 1);

        // Everything in a directory that is gone
        server.directories.clear();
        server.entries.clear();
        data.apply(server.answer()).unwrap();
        assert_eq!(data.open_changed(&vault).removed.len(), 2);
        assert!(data.open_all(&vault).directories.is_empty());
    }

    #[test]
    fn data_changed_or_swapped_by_the_server_does_not_open() {
        let (vault, server, _) = setup();
        let both = [Some("first".to_owned()), Some("second".to_owned())];
        assert_eq!(contents(&vault, &server), both);
        let with = |change: &dyn Fn(&mut FakeServer)| {
            let mut changed = FakeServer {
                user_id: server.user_id,
                directories: server.directories.clone(),
                entries: server.entries.clone(),
            };
            change(&mut changed);
            contents(&vault, &changed)
        };
        let only_second = [None, Some("second".to_owned())];

        assert_eq!(with(&|s| s.entries[0].revision = 2), only_second);
        assert_eq!(with(&|s| s.entries[0].key_version = 2), only_second);
        assert_eq!(with(&|s| s.entries[0].content = None), only_second);
        assert_eq!(
            with(&|s| s.entries[0].content = s.entries[1].content.clone()),
            only_second
        );
        assert_eq!(
            with(&|s| s.entries[0].signed_by.user_id = Uuid::now_v7()),
            only_second
        );
        assert_eq!(
            with(&|s| {
                let id = s.entries[0].id;
                s.entries[0] = s.entries[1].clone();
                s.entries[0].id = id;
            }),
            only_second
        );
        // Someone else can't pass their directory off as a personal one
        assert_eq!(
            with(&|s| s.directories[0].keys[0].signed_by.user_id = Uuid::now_v7()),
            [None, None]
        );
        assert_eq!(
            with(&|s| s.directories[0].is_personal = false),
            [None, None]
        );
    }

    #[test]
    fn older_data_is_refused() {
        let (vault, mut server, mut data) = setup();
        let old = server.answer();
        let entry = &server.entries[0];
        let changes = saving(vec![EntryToSave {
            id: Some(entry.id.to_string()),
            revision: 1,
            ..new_entry(entry.directory_id, "changed")
        }]);
        server.save(data.seal_changes(&vault, &changes).unwrap());
        data.apply(server.answer()).unwrap();

        let refused = |data: &mut SyncedData, answer| {
            assert_eq!(data.apply(answer).unwrap_err().code, codes::OLDER_DATA);
        };
        // The whole directory, or only the entry
        refused(&mut data, old);
        let (_, mut lying, _) = setup();
        lying.directories = server.directories.clone();
        lying.entries = server.entries.clone();
        lying.entries[1].revision = 1;
        refused(&mut data, lying.answer());

        // Bringing back a deleted one
        let deleted_id = server.entries[0].id;
        server.entries[0].deleted_at = Some(String::new());
        data.apply(server.answer()).unwrap();
        server.entries[0].deleted_at = None;
        refused(&mut data, server.answer());
        let opened = data.open_all(&vault);
        assert_eq!(opened.entries.len(), 1);
        assert_ne!(opened.entries[0].id, deleted_id.to_string());
        assert_eq!(opened.entries[0].content.as_deref(), Some("changed"));
    }

    #[test]
    fn many_changes_are_divided_into_requests() {
        let (vault, server, data) = setup();
        let id = server.directories[0].id;
        let small = |count| {
            (0..count)
                .map(|_| new_entry(id, "small"))
                .collect::<Vec<_>>()
        };
        let sizes = |changes: &EntryChanges| -> Vec<_> {
            data.seal_changes(&vault, changes)
                .unwrap()
                .iter()
                .map(|request| (request.saved.len(), request.deleted.len()))
                .collect()
        };

        assert!(sizes(&EntryChanges::default()).is_empty());
        assert_eq!(sizes(&saving(small(250))), [(100, 0), (100, 0), (50, 0)]);
        let large = "x".repeat(600_000);
        let entries = vec![
            new_entry(id, "small"),
            new_entry(id, &large),
            new_entry(id, &large),
        ];
        assert_eq!(sizes(&saving(entries)), [(2, 0), (1, 0)]);
        // A move is one request
        let mut changes = saving(small(1));
        changes.deleted.push(EntryToDelete {
            id: server.entries[0].id.to_string(),
            revision: 1,
        });
        assert_eq!(sizes(&changes), [(1, 1)]);

        let too_large = saving(vec![new_entry(id, &"x".repeat(1024 * 1024))]);
        let error = data.seal_changes(&vault, &too_large).err().unwrap();
        assert_eq!(error.code, codes::ENTRY_TOO_LARGE);
        let unknown = saving(vec![new_entry(Uuid::now_v7(), "x")]);
        let error = data.seal_changes(&vault, &unknown).err().unwrap();
        assert_eq!(error.code, codes::DIRECTORY_NOT_FOUND);
    }
}
