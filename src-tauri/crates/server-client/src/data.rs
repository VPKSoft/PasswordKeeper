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
    access::{AccessState, Pins, Recipients, Trust},
    error::codes,
    keys::Vault,
    models::{
        Bytes, EntryChanges, OpenedDirectory, OpenedEntry, ReadEntry, SealedSettings, UserSettings,
        VaultContents,
    },
    sharing::{known_users, opened_access, opened_groups},
    Error, Result,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
};
use uuid::Uuid;
use vault_crypto::{
    open_directory_key, open_directory_properties, open_entry, open_group_key, open_settings,
    seal_directory_properties, seal_entry, share_directory_key, sign_permission, DirectoryKey,
    GroupKeyPair, KeyDigest, KeyShare, Permission, PermissionGrant, PrivateRecipient,
    PublicRecipient, RecipientId, UserPublicKeys,
};

/// The largest entry the server accepts: 1 MiB after padding, and what the encryption adds.
const MAX_ENTRY_LEN: usize = 1024 * 1024 + 81;

/// How many entries the server saves, and how many it deletes, in one request.
const MAX_CHANGES: usize = 100;

/// Whose key signed something.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Signer {
    pub(crate) user_id: Uuid,
    pub(crate) key_version: u32,
}

/// A version of a key, encrypted for the user or for a group.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SharedKey {
    pub(crate) version: u32,
    pub(crate) recipient_key_version: u32,
    pub(crate) wrapped_key: Bytes,
    pub(crate) signature: Bytes,
    pub(crate) signed_by: Signer,
    #[serde(default)]
    pub(crate) group_id: Option<Uuid>,
}

impl SharedKey {
    fn share(&self) -> Result<KeyShare> {
        Ok(KeyShare {
            wrapped_key: self.wrapped_key.0.clone(),
            signature: signature(&self.signature)?,
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SealedDirectory {
    pub(crate) id: Uuid,
    pub(crate) is_personal: bool,
    pub(crate) change_number: u64,
    pub(crate) revision: u64,
    pub(crate) key_version: u32,
    pub(crate) properties: Bytes,
    pub(crate) signature: Bytes,
    pub(crate) signed_by: Signer,
    pub(crate) keys: Vec<SharedKey>,
}

/// An encrypted entry. A deleted one has no content when synchronizing.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SealedEntry {
    pub(crate) id: Uuid,
    pub(crate) directory_id: Uuid,
    pub(crate) revision: u64,
    pub(crate) key_version: u32,
    pub(crate) wrapped_key: Option<Bytes>,
    pub(crate) content: Option<Bytes>,
    pub(crate) signature: Bytes,
    pub(crate) signed_by: Signer,
    pub(crate) created_at: String,
    pub(crate) saved_at: String,
    pub(crate) deleted_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyncResult {
    pub(crate) directories: Vec<SealedDirectory>,
    pub(crate) entries: Vec<SealedEntry>,
    pub(crate) has_more: bool,
    pub(crate) access_tag: String,
    /// Missing if it is the same as before.
    pub(crate) access: Option<AccessState>,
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
    pub(crate) properties: Bytes,
    pub(crate) signature: Bytes,
    pub(crate) wrapped_key: Bytes,
    pub(crate) wrapped_key_signature: Bytes,
    pub(crate) signed_by_key_version: u32,
    /// The creator's own permission to a shared directory.
    pub(crate) permission_signature: Option<Bytes>,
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
pub(crate) struct SavedEntry {
    pub(crate) id: Uuid,
    pub(crate) directory_id: Uuid,
    pub(crate) revision: u64,
    pub(crate) key_version: u32,
    pub(crate) wrapped_key: Bytes,
    pub(crate) content: Bytes,
    pub(crate) signature: Bytes,
    pub(crate) signed_by_key_version: u32,
    pub(crate) is_renewal: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletedEntry {
    pub(crate) id: Uuid,
    pub(crate) directory_id: Uuid,
    pub(crate) revision: u64,
}

/// Changes that the server saves all or none of.
#[derive(Default, Serialize)]
pub(crate) struct ChangeRequest {
    pub(crate) saved: Vec<SavedEntry>,
    pub(crate) deleted: Vec<DeletedEntry>,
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
    #[serde(default)]
    pub(crate) access: AccessState,
    /// Tells the server which access information is already here.
    #[serde(default)]
    pub(crate) access_tag: Option<String>,
    #[serde(default)]
    pub(crate) pins: Pins,
    /// The version of the key each shared directory had when everything was last received. All entries saved with an
    /// earlier key were already there, so nobody can add new ones with a key they should no longer use.
    /// Kept also for the directories that have disappeared, as the server could hide one and then show it again.
    #[serde(default)]
    settled: BTreeMap<Uuid, u32>,
    /// What is remembered of the entries of the directories that have disappeared.
    #[serde(default)]
    hidden: BTreeMap<Uuid, SeenEntry>,
}

/// Enough of an entry to tell if a later one is the same or older.
#[derive(Clone, Serialize, Deserialize)]
struct SeenEntry {
    directory_id: Uuid,
    revision: u64,
    signature: Bytes,
    is_deleted: bool,
}

impl SeenEntry {
    fn new(entry: &SealedEntry) -> Self {
        Self {
            directory_id: entry.directory_id,
            revision: entry.revision,
            signature: entry.signature.clone(),
            is_deleted: entry.deleted_at.is_some(),
        }
    }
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
            let known = match self.entries.get(&entry.id) {
                Some(known) => Some(SeenEntry::new(known)),
                None => self.hidden.get(&entry.id).cloned(),
            };
            // The revision alone isn't enough, as someone who has been removed could sign another entry with it
            let is_known = known.as_ref().is_some_and(|known| {
                known.revision == entry.revision && known.signature == entry.signature
            });
            let has_old_key = self
                .settled
                .get(&entry.directory_id)
                .is_some_and(|settled| entry.key_version < *settled);
            if has_old_key && !is_known && entry.content.is_some() {
                return Err(older());
            }
            if let Some(known) = known {
                if entry.directory_id != known.directory_id {
                    return Err(malformed());
                }
                // Restoring a deleted entry makes a new revision
                let is_brought_back = entry.revision == known.revision
                    && known.is_deleted
                    && entry.deleted_at.is_none();
                let is_replaced = entry.revision == known.revision && !is_known;
                if entry.revision < known.revision || is_brought_back || is_replaced {
                    return Err(older());
                }
            }
        }
        match &result.access {
            Some(access) => self.ensure_access_not_older(access)?,
            None if self.access_tag.as_ref() != Some(&result.access_tag) => {
                return Err(malformed());
            }
            None => {}
        }

        let is_same = |(new, old): (&SealedDirectory, &SealedDirectory)| {
            (new.id, new.change_number, new.revision) == (old.id, old.change_number, old.revision)
        };
        let is_changed = !result.entries.is_empty()
            || result.access.is_some()
            || directories.len() != self.directories.len()
            || !directories
                .values()
                .zip(self.directories.values())
                .all(is_same);

        self.directories = directories;
        let changed = &mut self.changed;
        let known_directories = &self.directories;
        let hidden = &mut self.hidden;
        self.entries.retain(|id, entry| {
            let is_kept = known_directories.contains_key(&entry.directory_id);
            if !is_kept {
                changed.insert(*id);
                hidden.insert(*id, SeenEntry::new(entry));
            }
            is_kept
        });
        for entry in result.entries {
            changed.insert(entry.id);
            self.hidden.remove(&entry.id);
            self.entries.insert(entry.id, entry);
        }
        if let Some(access) = result.access {
            self.access = access;
            self.access_tag = Some(result.access_tag);
            // An entry may now open, or not open any more, although it is the same
            let shared = self.entries.values().filter(|entry| {
                entry.deleted_at.is_none() && !known_directories[&entry.directory_id].is_personal
            });
            changed.extend(shared.map(|entry| entry.id));
        }
        Ok(is_changed)
    }

    fn ensure_access_not_older(&self, access: &AccessState) -> Result<()> {
        for directory in &access.directories {
            let known = self
                .access
                .directories
                .iter()
                .find(|d| d.id == directory.id);
            let pinned = self.pins.directories.get(&directory.id).map_or(0, Vec::len);
            if known.is_some_and(|known| directory.access_revision < known.access_revision)
                || directory.key_versions.len() < pinned
            {
                return Err(older());
            }
        }
        for group in &access.groups {
            let known = self.access.groups.iter().find(|g| g.id == group.id);
            let pinned = self.pins.groups.get(&group.id).map_or(0, Vec::len);
            if known.is_some_and(|known| group.access_revision < known.access_revision)
                || group.keys.len() < pinned
            {
                return Err(older());
            }
        }
        Ok(())
    }

    /// Remembers what must stay the same from now on, after everything has been received.
    pub(crate) fn settle(&mut self, vault: &Vault) {
        let mut pins = mem::take(&mut self.pins);
        Trust::new(vault, &pins, &self.access, None).add_to(&mut pins);
        self.pins = pins;
        let latest: Vec<_> = self
            .shared_directories()
            .map(|directory| (directory.id, directory.key_version))
            .collect();
        for (id, version) in latest {
            let settled = self.settled.entry(id).or_default();
            *settled = version.max(*settled);
        }
    }

    pub(crate) fn shared_directories(&self) -> impl Iterator<Item = &SealedDirectory> {
        self.directories
            .values()
            .filter(|directory| !directory.is_personal)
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

    pub(crate) fn directory(&self, id: Uuid) -> Result<&SealedDirectory> {
        self.directories.get(&id).ok_or_else(directory_not_found)
    }

    /// Opens everything.
    pub(crate) fn open_all(&mut self, vault: &Vault) -> VaultContents {
        self.changed.clear();
        self.open(vault, self.entries.values(), Vec::new())
    }

    /// Opens all entries or one of them, for something else than the view. The changes the view hasn't got yet still wait.
    pub(crate) fn read_entries(&self, vault: &Vault, id: Option<Uuid>) -> Vec<ReadEntry> {
        let mut opener = Opener::new(vault, self);
        self.entries
            .values()
            .filter(|entry| entry.deleted_at.is_none() && id.is_none_or(|id| id == entry.id))
            .filter_map(|entry| {
                let directory = self.directories.get(&entry.directory_id)?;
                let content = opener.content(directory, entry).ok()?;
                Some(ReadEntry {
                    id: entry.id.to_string(),
                    is_shared: !directory.is_personal,
                    content: content.into(),
                })
            })
            .collect()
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
        let mut opener = Opener::new(vault, self);
        VaultContents {
            directories: self
                .directories
                .values()
                .map(|directory| OpenedDirectory {
                    id: directory.id.to_string(),
                    revision: directory.revision,
                    properties: opener.properties(directory).ok(),
                    is_shared: !directory.is_personal,
                    is_waiting_for_key: !directory
                        .keys
                        .iter()
                        .any(|key| key.version == directory.key_version),
                    access: opened_access(&opener.trust, directory),
                })
                .collect(),
            groups: opened_groups(&opener.trust),
            users: known_users(&opener.trust),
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
        let mut opener = Opener::new(vault, self);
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
        let mut opener = Opener::new(vault, self);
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

    pub(crate) fn seal_directory(
        vault: &Vault,
        properties: &str,
        is_shared: bool,
    ) -> Result<NewDirectory> {
        let me = vault.latest_pair()?;
        let key = DirectoryKey::generate(Uuid::now_v7())?;
        let share = {
            let history = is_shared
                .then(|| KeyDigest::of_directory(None, key.directory_id(), 1, me.public_keys()));
            let recipient = PublicRecipient::User(me.public_keys());
            share_directory_key(&key, recipient, me, history.as_ref())?
        };
        let sealed = seal_directory_properties(&key, 1, properties.as_bytes(), me)?;
        let permission = PermissionGrant {
            directory_id: key.directory_id(),
            directory_key_version: 1,
            recipient: RecipientId::User(me.public_keys().user_id()),
            recipient_keys: me.public_keys().digest(),
            permission: Permission::Manage,
        };
        Ok(NewDirectory {
            id: key.directory_id(),
            permission_signature: is_shared
                .then(|| Bytes(sign_permission(&permission, me).to_vec())),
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
        let mut opener = Opener::new(vault, self);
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
        let mut opener = Opener::new(vault, self);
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
                is_renewal: false,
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

    /// Encrypts the entries that have an earlier key again with the latest one. Those that don't open are left alone.
    pub(crate) fn seal_again(
        &self,
        opener: &mut Opener<'_>,
        directories: &BTreeSet<Uuid>,
    ) -> Result<Vec<ChangeRequest>> {
        let me = opener.vault.latest_pair()?;
        let mut saved = Vec::new();
        for entry in self.entries.values() {
            let Some(directory) = self.directories.get(&entry.directory_id) else {
                continue;
            };
            if entry.deleted_at.is_some()
                || entry.key_version >= directory.key_version
                || !directories.contains(&directory.id)
            {
                continue;
            }
            let Ok(content) = opener.content(directory, entry) else {
                continue;
            };
            let revision = next_revision(entry.revision)?;
            let key = opener.key(directory, directory.key_version)?;
            let sealed = seal_entry(key, entry.id, revision, content.as_bytes(), me)?;
            saved.push(SavedEntry {
                id: entry.id,
                directory_id: directory.id,
                revision,
                key_version: directory.key_version,
                wrapped_key: Bytes(sealed.wrapped_key),
                content: Bytes(sealed.content),
                signature: Bytes(sealed.signature.to_vec()),
                signed_by_key_version: me.public_keys().version(),
                is_renewal: true,
            });
        }
        Ok(divide(saved, Vec::new()))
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

/// Opens directories and entries. Each key is opened only once.
pub(crate) struct Opener<'a> {
    pub(crate) vault: &'a Vault,
    pub(crate) trust: Trust<'a>,
    pins: &'a Pins,
    keys: HashMap<(Uuid, u32), Result<DirectoryKey>>,
    group_pairs: HashMap<(Uuid, u32), Result<GroupKeyPair>>,
}

fn not_allowed() -> Error {
    vault_crypto::Error::Signature.into()
}

impl<'a> Opener<'a> {
    pub(crate) fn new(vault: &'a Vault, data: &'a SyncedData) -> Self {
        Self::with_recipients(vault, data, None)
    }

    pub(crate) fn with_recipients(
        vault: &'a Vault,
        data: &'a SyncedData,
        recipients: Option<&'a Recipients>,
    ) -> Self {
        Self {
            vault,
            trust: Trust::new(vault, &data.pins, &data.access, recipients),
            pins: &data.pins,
            keys: HashMap::new(),
            group_pairs: HashMap::new(),
        }
    }

    /// The keys of the user, who is the only one to sign anything in a personal directory.
    fn own_signer(&self, directory: &SealedDirectory, signer: &Signer) -> Result<UserPublicKeys> {
        // A shared directory can't become a personal one
        if signer.user_id != self.vault.user_id()
            || self.pins.directories.contains_key(&directory.id)
        {
            return Err(not_allowed());
        }
        Ok(self.vault.pair(signer.key_version)?.public_keys().clone())
    }

    /// The keys of the signer, who must have had the permission when the directory had the given version of its key.
    fn signer(
        &self,
        directory: &SealedDirectory,
        signer: &Signer,
        version: u32,
        needed: Permission,
    ) -> Result<UserPublicKeys> {
        if directory.is_personal {
            return self.own_signer(directory, signer);
        }
        let trusted = self.trust.directory(directory).ok_or_else(not_allowed)?;
        if !trusted.can(signer.user_id, version, needed) {
            return Err(not_allowed());
        }
        self.trust.signer(signer).cloned().ok_or_else(not_allowed)
    }

    /// The keys of the one who shared a version of the directory key.
    fn sharer(&self, directory: &SealedDirectory, shared: &SharedKey) -> Result<UserPublicKeys> {
        let signer = &shared.signed_by;
        if directory.is_personal {
            return self.own_signer(directory, signer);
        }
        let trusted = self.trust.directory(directory).ok_or_else(not_allowed)?;
        // What the user has shared proves nothing about who else has the directory. Otherwise the server could show the
        // user's own directory as one that someone else has created and manages
        let is_own = signer.user_id == self.vault.user_id();
        let is_creator = || {
            trusted
                .since(shared.version)
                .iter()
                .any(|version| version.creator == signer.user_id)
        };
        if !trusted.can_share(signer.user_id, shared.version) || (is_own && !is_creator()) {
            return Err(not_allowed());
        }
        self.trust.signer(signer).cloned().ok_or_else(not_allowed)
    }

    fn open_group_pair(&self, id: Uuid, version: u32) -> Result<GroupKeyPair> {
        let group = self.trust.group(id).ok_or_else(not_allowed)?;
        let trusted = group.version(version).ok_or_else(not_allowed)?;
        let shared = group
            .info
            .keys
            .iter()
            .find(|key| key.key_version == version)
            .and_then(|key| key.share.as_ref())
            .ok_or_else(malformed)?;
        let signer = shared.signed_by.user_id;
        let is_own = signer == self.vault.user_id();
        if trusted.members.get(&signer) != Some(&true) || (is_own && trusted.creator != signer) {
            return Err(not_allowed());
        }
        Ok(open_group_key(
            &shared.share()?,
            &trusted.key,
            self.vault.pair(shared.recipient_key_version)?,
            self.trust
                .signer(&shared.signed_by)
                .ok_or_else(not_allowed)?,
            &trusted.history,
        )?)
    }

    /// The private key of a group the user is a member of.
    pub(crate) fn group_pair(&mut self, id: Uuid, version: u32) -> Result<&GroupKeyPair> {
        if !self.group_pairs.contains_key(&(id, version)) {
            let pair = self.open_group_pair(id, version);
            self.group_pairs.insert((id, version), pair);
        }
        match self.group_pairs.get(&(id, version)) {
            Some(Ok(pair)) => Ok(pair),
            Some(Err(error)) => Err(error.clone()),
            None => Err(malformed()),
        }
    }

    fn open_shared(
        &mut self,
        directory: &SealedDirectory,
        shared: &SharedKey,
    ) -> Result<DirectoryKey> {
        let signer = self.sharer(directory, shared)?;
        let history = if directory.is_personal {
            None
        } else {
            let trusted = self.trust.directory(directory).ok_or_else(not_allowed)?;
            let version = trusted.version(shared.version).ok_or_else(not_allowed)?;
            Some(version.history)
        };
        let vault = self.vault;
        let recipient = match shared.group_id {
            Some(id) => PrivateRecipient::Group(self.group_pair(id, shared.recipient_key_version)?),
            None => PrivateRecipient::User(vault.pair(shared.recipient_key_version)?),
        };
        Ok(open_directory_key(
            &shared.share()?,
            directory.id,
            shared.version,
            recipient,
            &signer,
            history.as_ref(),
        )?)
    }

    /// Opens a version of the directory key. It may have been shared with the user in many ways.
    fn open_key(&mut self, directory: &SealedDirectory, version: u32) -> Result<DirectoryKey> {
        let mut result = Err(malformed());
        for shared in directory.keys.iter().filter(|key| key.version == version) {
            result = self.open_shared(directory, shared);
            if result.is_ok() {
                break;
            }
        }
        result
    }

    pub(crate) fn key(
        &mut self,
        directory: &SealedDirectory,
        version: u32,
    ) -> Result<&DirectoryKey> {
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

    pub(crate) fn properties(&mut self, directory: &SealedDirectory) -> Result<String> {
        let version = directory.key_version;
        let signer = self.signer(directory, &directory.signed_by, version, Permission::Manage)?;
        let sealed = vault_crypto::SealedContent {
            content: directory.properties.0.clone(),
            signature: signature(&directory.signature)?,
        };
        let key = self.key(directory, directory.key_version)?;
        let properties = open_directory_properties(key, directory.revision, &sealed, &signer)?;
        to_text(&properties)
    }

    fn content(&mut self, directory: &SealedDirectory, entry: &SealedEntry) -> Result<String> {
        let (Some(wrapped_key), Some(content)) = (&entry.wrapped_key, &entry.content) else {
            return Err(malformed());
        };
        let signer = self.signer(
            directory,
            &entry.signed_by,
            entry.key_version,
            Permission::Write,
        )?;
        let sealed = vault_crypto::SealedEntry {
            wrapped_key: wrapped_key.0.clone(),
            content: content.0.clone(),
            signature: signature(&entry.signature)?,
        };
        let key = self.key(directory, entry.key_version)?;
        to_text(&open_entry(
            key,
            entry.id,
            entry.revision,
            &sealed,
            &signer,
        )?)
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
                    group_id: None,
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
                access_tag: String::new(),
                access: Some(AccessState::default()),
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
        server.create(SyncedData::seal_directory(&vault, "properties", false).unwrap());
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
    fn reading_for_a_browser_hides_no_changes_from_the_view() {
        let (vault, mut server, mut data) = setup();
        let read = |data: &SyncedData, id| -> Vec<_> {
            let entries = data.read_entries(&vault, id).into_iter();
            entries.map(|e| e.content.to_string()).collect()
        };
        assert_eq!(read(&data, None), ["first", "second"]);
        assert_eq!(read(&data, Some(server.entries[1].id)), ["second"]);
        assert!(read(&data, Some(Uuid::now_v7())).is_empty());
        assert_eq!(data.open_changed(&vault).entries.len(), 2);

        // Neither a deleted entry nor one changed by someone else is read
        server.entries[0].deleted_at = Some(String::new());
        server.entries[1].revision = 2;
        data.apply(server.answer()).unwrap();
        assert!(read(&data, None).is_empty());
        assert_eq!(data.open_changed(&vault).removed.len(), 1);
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
