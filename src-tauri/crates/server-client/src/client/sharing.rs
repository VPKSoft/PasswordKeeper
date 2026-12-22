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

//! Sharing directories with other users and groups.

use super::{id_path, vault::with_vault, ServerClient, Session, NO_BODY};
use crate::{
    access::Recipients,
    data::parse_id,
    error::codes,
    models::*,
    sharing::{parse_access, parse_members, seal_group, Upkeep},
    Error, Result,
};
use reqwest::Method;
use serde_json::json;
use std::sync::Arc;

/// How many times the keys are changed in a row at most. First those of the groups, and then of their directories.
const MAX_ROUNDS: usize = 4;

impl ServerClient {
    /// Creates a directory that can be shared. At first only the user has it. Needs the role `manager`.
    pub async fn create_shared_directory(
        &self,
        properties: &str,
    ) -> Result<(String, VaultContents)> {
        self.add_directory(properties, true).await
    }

    /// Gets the users and the groups that a directory can be shared with.
    pub async fn share_targets(&self) -> Result<ShareTargets> {
        let session = self.unlocked_session()?;
        let recipients = self.recipients(&session).await?;
        let targets = with_vault(&session, move |vault, data| {
            let targets = data.share_targets(vault, &recipients);
            data.pin_recipients(vault, &recipients);
            Ok(targets)
        })
        .await?;
        self.save_copy(&session).await;
        Ok(targets)
    }

    /// Changes who can use a shared directory. The list has everyone who should have access after this.
    ///
    /// If someone is left out or gets a lower permission, the directory gets a new key, and its entries are encrypted
    /// again. The revision is the one of the access the user has seen.
    pub async fn set_directory_access(
        &self,
        id: &str,
        revision: u64,
        grants: &[AccessGrant],
    ) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        let path = id_path("/api/directories", id)? + "/access";
        let id = parse_id(id)?;
        let wanted = parse_access(grants)?;
        let recipients = self.recipients(&session).await?;
        let change = with_vault(&session, move |vault, data| {
            let recipients = Some(&recipients);
            data.seal_directory_access(vault, id, Some(&wanted), recipients, Some(revision))
        })
        .await?;
        if let Some(change) = change {
            let _: () = self
                .send_authorized(&session, Method::PUT, &path, Some(&change))
                .await?;
        }
        self.changes_after_sharing(&session).await
    }

    /// Creates a group, whose only member is the user. Needs the role `manager`.
    pub async fn create_group(&self, name: &str) -> Result<(String, VaultContents)> {
        let session = self.unlocked_session()?;
        let name = name.to_owned();
        let group = with_vault(&session, move |vault, _| seal_group(vault, &name)).await?;
        let _: () = self
            .send_authorized(&session, Method::POST, "/api/groups", Some(&group))
            .await?;
        Ok((
            group.id.to_string(),
            self.changes_after_saving(&session).await?,
        ))
    }

    /// Changes the members of a group. The list has everyone who should be in it after this.
    ///
    /// Those the admin has added are approved by including them. If they are left out, they keep waiting. The revision
    /// is the one of the group the user has seen.
    pub async fn set_group_members(
        &self,
        id: &str,
        revision: u64,
        members: &[GroupMember],
    ) -> Result<VaultContents> {
        let session = self.unlocked_session()?;
        let path = id_path("/api/groups", id)? + "/access";
        let id = parse_id(id)?;
        let wanted = parse_members(members)?;
        let recipients = Arc::new(self.recipients(&session).await?);
        let mut revision = Some(revision);
        // Someone new can't be added in the same request that makes a new key
        for _ in 0..2 {
            let (wanted, recipients) = (wanted.clone(), recipients.clone());
            let change = with_vault(&session, move |vault, data| {
                data.seal_group_access(vault, id, Some(&wanted), Some(&recipients), revision)
            })
            .await?;
            let Some(change) = change else {
                break;
            };
            let _: () = self
                .send_authorized(&session, Method::PUT, &path, Some(&change))
                .await?;
            self.pull(&session)
                .await
                .map_err(|error| Error::new(codes::SAVED_NOT_SYNCHRONIZED, error.message))?;
            revision = None;
        }
        self.changes_after_sharing(&session).await
    }

    /// Gets all groups. Only for the admin, like everything below.
    pub async fn groups(&self) -> Result<Vec<ManagedGroup>> {
        self.send(Method::GET, "/api/admin/groups", NO_BODY).await
    }

    /// Creates a group without members. A manager of the group must take it into use.
    pub async fn add_group(&self, name: &str) -> Result<ManagedGroup> {
        let body = json!({ "name": name.trim() });
        self.send(Method::POST, "/api/admin/groups", Some(&body))
            .await
    }

    /// Changes the name of a group.
    pub async fn rename_group(&self, id: &str, name: &str) -> Result<()> {
        let body = json!({ "name": name.trim() });
        self.send(
            Method::PATCH,
            &id_path("/api/admin/groups", id)?,
            Some(&body),
        )
        .await
    }

    /// Deletes a group that isn't used in any directory.
    pub async fn delete_group(&self, id: &str) -> Result<()> {
        self.send(Method::DELETE, &id_path("/api/admin/groups", id)?, NO_BODY)
            .await
    }

    /// Adds a user to a group. They wait for the approval of a manager of the group.
    pub async fn add_group_member(
        &self,
        group_id: &str,
        user_id: &str,
        is_manager: bool,
    ) -> Result<()> {
        let path = id_path(
            &(id_path("/api/admin/groups", group_id)? + "/members"),
            user_id,
        )?;
        let body = json!({ "isManager": is_manager });
        self.send(Method::PUT, &path, Some(&body)).await
    }

    /// Removes a user from a group at once. The keys they know are changed when a manager next uses the app.
    pub async fn remove_group_member(&self, group_id: &str, user_id: &str) -> Result<()> {
        let path = id_path(
            &(id_path("/api/admin/groups", group_id)? + "/members"),
            user_id,
        )?;
        self.send(Method::DELETE, &path, NO_BODY).await
    }

    async fn recipients(&self, session: &Arc<Session>) -> Result<Recipients> {
        self.send_authorized(session, Method::GET, "/api/recipients", NO_BODY)
            .await
    }

    async fn changes_after_sharing(&self, session: &Arc<Session>) -> Result<VaultContents> {
        if self.pull(session).await.is_ok() {
            self.keep_up(session).await;
        }
        self.changes_after_saving(session).await
    }

    /// Does what the managers are needed for: changes the keys that someone who has lost their access knows, gives keys
    /// to those who don't have them yet, and encrypts the old entries again.
    ///
    /// Another manager's app may do the same at the same time. Whatever fails is tried again after the next
    /// synchronization, so the errors are not told.
    pub(super) async fn keep_up(&self, session: &Arc<Session>) {
        for _ in 0..MAX_ROUNDS {
            let Ok(tasks) = with_vault(session, |vault, data| Ok(data.upkeep(vault))).await else {
                return;
            };
            let mut has_changed = false;
            for task in tasks {
                let result: Result<()> = match task {
                    Upkeep::Group(id, change) => {
                        let path = format!("/api/groups/{id}/access");
                        self.send_authorized(session, Method::PUT, &path, Some(&change))
                            .await
                    }
                    Upkeep::Directory(id, change) => {
                        let path = format!("/api/directories/{id}/access");
                        self.send_authorized(session, Method::PUT, &path, Some(&change))
                            .await
                    }
                };
                has_changed |= result.is_ok();
            }
            if !has_changed {
                break;
            }
            if self.pull(session).await.is_err() {
                return;
            }
        }

        let renewals = with_vault(session, |vault, data| data.seal_renewals(vault)).await;
        let mut has_changed = false;
        for request in renewals.unwrap_or_default() {
            let result: Result<()> = self
                .send_authorized(session, Method::POST, "/api/entries", Some(&request))
                .await;
            has_changed |= result.is_ok();
        }
        if has_changed {
            // If this fails, the next synchronization gets the changes
            let _ = self.pull(session).await;
        }
    }
}
