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

//! Using the directories, entries and settings of the signed-in user.

use super::{id_path, lock, locked, ServerClient, Session, NO_BODY};
use crate::{
    data::{parse_id, SealedEntry, SyncResult, SyncedData},
    error::codes,
    keys::Vault,
    models::*,
    Error, Result,
};
use reqwest::Method;
use serde_json::json;
use std::{
    sync::{atomic::Ordering, Arc},
    time::{SystemTime, UNIX_EPOCH},
};
use vault_crypto::seal_settings;

impl ServerClient {
    /// Gets the latest changes from the server. The first time that is everything.
    ///
    /// The app of a manager also changes the keys that someone who has lost their access knows.
    pub async fn sync(&self) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        self.pull(&session).await?;
        self.keep_up(&session).await;
        with_vault(&session, |vault, data| Ok(data.open_changed(vault))).await
    }

    /// Opens everything that has been synchronized, without asking the server.
    pub async fn vault_contents(&self) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        with_vault(&session, |vault, data| Ok(data.open_all(vault))).await
    }

    /// Reads all entries or one of them, without asking the server. Those that can't be opened are left out.
    ///
    /// Unlike [`Self::vault_contents`], this doesn't affect which changes the view gets the next time.
    pub async fn read_entries(&self, id: Option<&str>) -> Result<Vec<ReadEntry>> {
        let session = self.unlocked_session()?;
        let id = id.map(parse_id).transpose()?;
        with_vault(
            &session,
            move |vault, data| Ok(data.read_entries(vault, id)),
        )
        .await
    }

    /// Creates a personal directory. Returns its ID and the latest changes.
    pub async fn create_directory(&self, properties: &str) -> Result<(String, VaultContents)> {
        self.add_directory(properties, false).await
    }

    pub(super) async fn add_directory(
        &self,
        properties: &str,
        is_shared: bool,
    ) -> Result<(String, VaultContents)> {
        let session = self.unlocked_session()?;
        let properties = properties.to_owned();
        let directory = with_vault(&session, move |vault, _| {
            SyncedData::seal_directory(vault, &properties, is_shared)
        })
        .await?;
        let _: () = self
            .send_authorized(&session, Method::POST, "/api/directories", Some(&directory))
            .await?;
        Ok((
            directory.id.to_string(),
            self.changes_after_saving(&session).await?,
        ))
    }

    /// Changes the name and the options of a directory. The revision is the one the user has seen.
    pub async fn update_directory(
        &self,
        id: &str,
        revision: u64,
        properties: &str,
    ) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        let path = id_path("/api/directories", id)?;
        let id = parse_id(id)?;
        let properties = properties.to_owned();
        let update = with_vault(&session, move |vault, data| {
            data.seal_directory_update(vault, id, revision, &properties)
        })
        .await?;
        let _: () = self
            .send_authorized(&session, Method::PUT, &path, Some(&update))
            .await?;
        self.changes_after_saving(&session).await
    }

    /// Deletes a directory and all entries in it. This can't be undone.
    pub async fn delete_directory(&self, id: &str) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        let _: () = self
            .send_authorized(
                &session,
                Method::DELETE,
                &id_path("/api/directories", id)?,
                NO_BODY,
            )
            .await?;
        self.changes_after_saving(&session).await
    }

    /// Saves and deletes entries, and gets the latest changes.
    ///
    /// Up to a hundred small changes are saved all or none. With more, those before a failure stay saved. If someone has
    /// changed an entry after the given revision, this fails with [`codes::REVISION_CONFLICT`].
    pub async fn change_entries(&self, changes: EntryChanges) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        let requests = with_vault(&session, move |vault, data| {
            data.seal_changes(vault, &changes)
        })
        .await?;
        for request in &requests {
            let _: () = self
                .send_authorized(&session, Method::POST, "/api/entries", Some(request))
                .await?;
        }
        self.changes_after_saving(&session).await
    }

    /// Gets the earlier versions of an entry, the latest first.
    pub async fn entry_revisions(&self, id: &str) -> Result<Vec<OpenedEntry>> {
        let session = self.unlocked_session()?;
        let path = id_path("/api/entries", id)? + "/revisions";
        let id = parse_id(id)?;
        let revisions: Vec<SealedEntry> = self
            .send_authorized(&session, Method::GET, &path, NO_BODY)
            .await?;
        with_vault(&session, move |vault, data| {
            data.open_revisions(vault, id, &revisions)
        })
        .await
    }

    /// Gets the deleted entries of a directory that can still be restored, by saving them again.
    pub async fn deleted_entries(&self, directory_id: &str) -> Result<Vec<OpenedEntry>> {
        let session = self.unlocked_session()?;
        let path = id_path("/api/directories", directory_id)? + "/deleted";
        let id = parse_id(directory_id)?;
        let entries: Vec<SealedEntry> = self
            .send_authorized(&session, Method::GET, &path, NO_BODY)
            .await?;
        with_vault(&session, move |vault, data| {
            data.open_deleted(vault, id, &entries)
        })
        .await
    }

    /// Gets the settings of the user, or the latest known ones if the server doesn't answer.
    pub async fn settings(&self) -> Result<UserSettings> {
        let session = self.unlocked_session()?;
        let answer: Result<SealedSettings> = self
            .send_authorized(&session, Method::GET, "/api/me/settings", NO_BODY)
            .await;
        match answer {
            Ok(settings) => {
                let is_changed = lock(&session.data).apply_settings(settings)?;
                if is_changed {
                    self.save_copy(&session).await;
                }
            }
            Err(error) if error.is(codes::OFFLINE) || error.is(codes::CONNECTION_FAILED) => {}
            Err(error) => return Err(error),
        }
        with_vault(&session, |vault, data| data.open_settings(vault)).await
    }

    /// Saves the settings of the user. The revision is the one they were read with.
    pub async fn save_settings(&self, revision: u64, content: &str) -> Result<()> {
        let session = self.unlocked_session()?;
        let revision = revision
            .checked_add(1)
            .ok_or(vault_crypto::Error::VersionOverflow)?;
        let content = content.to_owned();
        let sealed = with_vault(&session, move |vault, _| {
            Ok(seal_settings(
                &vault.user_key,
                revision,
                content.as_bytes(),
            )?)
        })
        .await?;
        let content = Bytes(sealed);
        let body = json!({ "revision": revision, "content": content });
        let _: () = self
            .send_authorized(&session, Method::PUT, "/api/me/settings", Some(&body))
            .await?;
        lock(&session.data).apply_settings(SealedSettings {
            revision,
            content: Some(content),
        })?;
        self.save_copy(&session).await;
        Ok(())
    }

    /// Gets the changes to the encrypted data, a part at a time.
    pub(super) async fn pull(&self, session: &Arc<Session>) -> Result<()> {
        // One at a time, as the parts belong together
        let _guard = session.sync.lock().await;
        // The first time also the keys may have changed
        let mut is_changed = !session.has_synced.swap(true, Ordering::Relaxed);
        loop {
            let (known, tag) = {
                let data = lock(&session.data);
                (data.known(), data.access_tag.clone())
            };
            let body = json!({ "directories": known, "accessTag": tag });
            let result: SyncResult = self
                .send_authorized(session, Method::POST, "/api/sync", Some(&body))
                .await?;
            let has_more = result.has_more;
            {
                let mut data = lock(&session.data);
                is_changed |= data.apply(result)?;
                if has_more && data.known() == known {
                    return Err(Error::new(
                        codes::SERVER_ERROR,
                        "The server doesn't give the rest of the data.",
                    ));
                }
                if !has_more {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH);
                    data.synced_at = now.ok().and_then(|time| time.as_millis().try_into().ok());
                }
            }
            if !has_more {
                break;
            }
        }
        if is_changed {
            with_vault(session, |vault, data| {
                data.settle(vault);
                Ok(())
            })
            .await?;
            self.save_copy(session).await;
        }
        Ok(())
    }

    /// Gets the changes after something has been saved. A failure here must not look like the saving failed.
    pub(super) async fn changes_after_saving(
        &self,
        session: &Arc<Session>,
    ) -> Result<VaultContents> {
        let result = match self.pull(session).await {
            Ok(()) => with_vault(session, |vault, data| Ok(data.open_changed(vault))).await,
            Err(error) => Err(error),
        };
        result.map_err(|error| Error::new(codes::SAVED_NOT_SYNCHRONIZED, error.message))
    }
}

/// Does something with the opened keys and the synchronized data. Encrypting much data takes a while.
pub(super) async fn with_vault<T: Send + 'static>(
    session: &Arc<Session>,
    action: impl FnOnce(&Vault, &mut SyncedData) -> Result<T> + Send + 'static,
) -> Result<T> {
    let session = session.clone();
    tokio::task::spawn_blocking(move || {
        let secrets = lock(&session.secrets);
        let unlocked = secrets.unlocked.as_ref().ok_or_else(locked)?;
        let vault = unlocked
            .vault
            .as_ref()
            .ok_or_else(|| Error::new(codes::NOT_ALLOWED, "The admin has no vault."))?;
        action(vault, &mut lock(&session.data))
    })
    .await
    .map_err(|error| Error::new(codes::ENCRYPTION_FAILED, error.to_string()))?
}
