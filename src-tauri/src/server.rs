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

//! The commands for using a PasswordKeeper server. The work is done in the `server-client` library.
//!
//! These commands fail with an error that has a `code`, for which the frontend shows its own text.

use crate::browser::Browsers;
use server_client::{
    AccessGrant, AuditEvent, EntryChanges, FolderStore, GroupMember, Invitation, Invitee,
    KnownServers, ManagedGroup, ManagedUser, NewKeys, NoOfflineStore, OpenedEntry, Result,
    ServerClient, SessionInfo, ShareTargets, Status, SystemStore, UserChanges, UserSettings,
    VaultContents,
};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use zeroize::Zeroizing;

type Client<'a> = State<'a, ServerClient>;

/// Creates the client the commands use. The encrypted copies of the vaults are in the local data folder of the app.
///
/// # Arguments
/// * `app_handle` - The Tauri application handle.
pub fn create_client(app_handle: &AppHandle) -> ServerClient {
    let device_name = tauri_plugin_os::hostname();
    match app_handle.path().app_local_data_dir() {
        Ok(folder) => ServerClient::new(
            SystemStore,
            FolderStore::new(folder.join("vaults")),
            KnownServers::in_file(folder.join("known-servers.json")),
            &device_name,
        ),
        Err(_) => ServerClient::new(
            SystemStore,
            NoOfflineStore,
            KnownServers::default(),
            &device_name,
        ),
    }
}

/// Ends the session when the application closes, but doesn't wait long for a server that doesn't answer.
///
/// # Arguments
/// * `app_handle` - The Tauri application handle.
/// * `runtime` - The runtime for sending the request.
pub fn sign_out_on_exit(app_handle: &AppHandle, runtime: &tokio::runtime::Handle) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let app_handle = app_handle.clone();
    runtime.spawn(async move {
        app_handle.state::<ServerClient>().sign_out().await;
        let _ = sender.send(());
    });
    let _ = receiver.recv_timeout(Duration::from_secs(2));
}

/// Tells if someone is signed in.
#[tauri::command]
pub async fn server_status(client: Client<'_>) -> Result<Status> {
    Ok(client.status())
}

/// Tells if the server still needs its admin account.
#[tauri::command]
pub async fn server_is_setup_required(client: Client<'_>, server: String) -> Result<bool> {
    client.is_setup_required(&server).await
}

/// Checks the server with the code the user has got, and remembers it.
#[tauri::command]
pub async fn server_trust(client: Client<'_>, server: String, code: String) -> Result<()> {
    client.trust_server(&server, &code).await
}

/// Tells who an invitation is for.
#[tauri::command]
pub async fn server_open_invitation(client: Client<'_>, invitation: String) -> Result<Invitee> {
    client.open_invitation(&invitation).await
}

/// Creates the account key and the recovery key, for the user to write down.
#[tauri::command]
pub async fn server_create_keys(client: Client<'_>) -> Result<NewKeys> {
    client.create_keys()
}

/// Forgets the new keys that were not used.
#[tauri::command]
pub async fn server_discard_keys(client: Client<'_>) -> Result<()> {
    client.discard_keys();
    Ok(())
}

/// Creates the admin account and signs in.
#[tauri::command]
pub async fn server_create_admin(
    client: Client<'_>,
    server: String,
    code: String,
    user_name: String,
    display_name: String,
    password: String,
    confirmation: String,
) -> Result<Status> {
    let password = Zeroizing::new(password);
    client
        .create_admin(
            &server,
            &code,
            &user_name,
            &display_name,
            password,
            &confirmation,
        )
        .await
}

/// Creates the account an invitation is for and signs in.
#[tauri::command]
pub async fn server_accept_invitation(
    client: Client<'_>,
    invitation: String,
    password: String,
    confirmation: String,
) -> Result<Status> {
    client
        .accept_invitation(&invitation, Zeroizing::new(password), &confirmation)
        .await
}

/// Signs in. Fails with `account_key_needed` if this device doesn't have the account key.
#[tauri::command]
pub async fn server_sign_in(
    client: Client<'_>,
    server: String,
    user_name: String,
    password: String,
    account_key: Option<String>,
) -> Result<Status> {
    client
        .sign_in(
            &server,
            &user_name,
            Zeroizing::new(password),
            account_key.map(Zeroizing::new),
        )
        .await
}

/// Sets a new password with the recovery key and signs in.
#[tauri::command]
pub async fn server_recover(
    client: Client<'_>,
    server: String,
    user_name: String,
    recovery_key: String,
    password: String,
    confirmation: String,
) -> Result<Status> {
    client
        .recover(
            &server,
            &user_name,
            Zeroizing::new(recovery_key),
            Zeroizing::new(password),
            &confirmation,
        )
        .await
}

/// Erases the keys, and what a browser has sent for saving.
pub fn lock(client: &ServerClient, browsers: &Browsers) {
    client.lock();
    browsers.forget();
}

/// Erases the keys from memory when the view is locked.
#[tauri::command]
pub async fn server_lock(client: Client<'_>, browsers: State<'_, Browsers>) -> Result<()> {
    lock(&client, &browsers);
    Ok(())
}

/// Opens the keys again with the master password.
#[tauri::command]
pub async fn server_unlock(client: Client<'_>, password: String) -> Result<Status> {
    client.unlock(Zeroizing::new(password)).await
}

/// Ends the session.
#[tauri::command]
pub async fn server_sign_out(client: Client<'_>, browsers: State<'_, Browsers>) -> Result<()> {
    browsers.forget();
    client.sign_out().await;
    Ok(())
}

/// Changes the master password.
#[tauri::command]
pub async fn server_change_password(
    client: Client<'_>,
    current_password: String,
    new_password: String,
) -> Result<()> {
    client
        .change_password(
            Zeroizing::new(current_password),
            Zeroizing::new(new_password),
        )
        .await
}

/// Gets the account key, for signing in on another device.
#[tauri::command]
pub async fn server_account_key(client: Client<'_>, password: String) -> Result<String> {
    let key = client.account_key(Zeroizing::new(password)).await?;
    Ok(key.to_string())
}

/// Gets the places where the user is signed in.
#[tauri::command]
pub async fn server_sessions(client: Client<'_>) -> Result<Vec<SessionInfo>> {
    client.sessions().await
}

/// Signs out another device.
#[tauri::command]
pub async fn server_revoke_session(client: Client<'_>, id: String) -> Result<()> {
    client.revoke_session(&id).await
}

/// Gets all users, for the admin.
#[tauri::command]
pub async fn server_users(client: Client<'_>) -> Result<Vec<ManagedUser>> {
    client.users().await
}

/// Creates a user and an invitation.
#[tauri::command]
pub async fn server_invite_user(
    client: Client<'_>,
    user_name: String,
    display_name: String,
    role: String,
) -> Result<Invitation> {
    client.invite_user(&user_name, &display_name, &role).await
}

/// Creates a new invitation in place of the earlier one.
#[tauri::command]
pub async fn server_renew_invitation(client: Client<'_>, id: String) -> Result<Invitation> {
    client.renew_invitation(&id).await
}

/// Changes the name or role of a user, or disables or enables them.
#[tauri::command]
pub async fn server_update_user(
    client: Client<'_>,
    id: String,
    changes: UserChanges,
) -> Result<()> {
    client.update_user(&id, &changes).await
}

/// Deletes a user and their data.
#[tauri::command]
pub async fn server_delete_user(client: Client<'_>, id: String) -> Result<()> {
    client.delete_user(&id).await
}

/// Invites the next admin, who replaces the current one by accepting.
#[tauri::command]
pub async fn server_transfer_admin(
    client: Client<'_>,
    password: String,
    user_name: String,
    display_name: String,
) -> Result<Invitation> {
    client
        .transfer_admin(Zeroizing::new(password), &user_name, &display_name)
        .await
}

/// Gets the latest events of the audit log, or those before the given one.
#[tauri::command]
pub async fn server_audit_log(client: Client<'_>, before: Option<i64>) -> Result<Vec<AuditEvent>> {
    client.audit_log(before).await
}

/// Removes the copy of the vault from this device and signs out.
#[tauri::command]
pub async fn server_remove_copy(client: Client<'_>) -> Result<()> {
    client.remove_copy().await
}

/// Gets the latest changes to the vault.
#[tauri::command]
pub async fn server_vault_sync(client: Client<'_>) -> Result<VaultContents> {
    client.sync().await
}

/// Gets everything in the vault without asking the server.
#[tauri::command]
pub async fn server_vault_contents(client: Client<'_>) -> Result<VaultContents> {
    client.vault_contents().await
}

/// Creates a directory. Returns its ID and the latest changes.
#[tauri::command]
pub async fn server_create_directory(
    client: Client<'_>,
    properties: String,
) -> Result<(String, VaultContents)> {
    client.create_directory(&properties).await
}

/// Creates a directory that can be shared. Returns its ID and the latest changes.
#[tauri::command]
pub async fn server_create_shared_directory(
    client: Client<'_>,
    properties: String,
) -> Result<(String, VaultContents)> {
    client.create_shared_directory(&properties).await
}

/// Gets the users and the groups that a directory can be shared with.
#[tauri::command]
pub async fn server_share_targets(client: Client<'_>) -> Result<ShareTargets> {
    client.share_targets().await
}

/// Changes who can use a shared directory.
#[tauri::command]
pub async fn server_set_directory_access(
    client: Client<'_>,
    id: String,
    revision: u64,
    grants: Vec<AccessGrant>,
) -> Result<VaultContents> {
    client.set_directory_access(&id, revision, &grants).await
}

/// Creates a group with the user as its only member. Returns its ID and the latest changes.
#[tauri::command]
pub async fn server_create_group(
    client: Client<'_>,
    name: String,
) -> Result<(String, VaultContents)> {
    client.create_group(&name).await
}

/// Changes the members of a group, or takes a group created by the admin into use.
#[tauri::command]
pub async fn server_set_group_members(
    client: Client<'_>,
    id: String,
    revision: u64,
    members: Vec<GroupMember>,
) -> Result<VaultContents> {
    client.set_group_members(&id, revision, &members).await
}

/// Gets all groups, for the admin.
#[tauri::command]
pub async fn server_groups(client: Client<'_>) -> Result<Vec<ManagedGroup>> {
    client.groups().await
}

/// Creates a group without members, for the admin.
#[tauri::command]
pub async fn server_add_group(client: Client<'_>, name: String) -> Result<ManagedGroup> {
    client.add_group(&name).await
}

/// Changes the name of a group, for the admin.
#[tauri::command]
pub async fn server_rename_group(client: Client<'_>, id: String, name: String) -> Result<()> {
    client.rename_group(&id, &name).await
}

/// Deletes a group, for the admin.
#[tauri::command]
pub async fn server_delete_group(client: Client<'_>, id: String) -> Result<()> {
    client.delete_group(&id).await
}

/// Adds a user to a group, for the admin. A manager of the group must approve them.
#[tauri::command]
pub async fn server_add_group_member(
    client: Client<'_>,
    group_id: String,
    user_id: String,
    is_manager: bool,
) -> Result<()> {
    client
        .add_group_member(&group_id, &user_id, is_manager)
        .await
}

/// Removes a user from a group, for the admin.
#[tauri::command]
pub async fn server_remove_group_member(
    client: Client<'_>,
    group_id: String,
    user_id: String,
) -> Result<()> {
    client.remove_group_member(&group_id, &user_id).await
}

/// Changes a directory.
#[tauri::command]
pub async fn server_update_directory(
    client: Client<'_>,
    id: String,
    revision: u64,
    properties: String,
) -> Result<VaultContents> {
    client.update_directory(&id, revision, &properties).await
}

/// Deletes a directory and the entries in it.
#[tauri::command]
pub async fn server_delete_directory(client: Client<'_>, id: String) -> Result<VaultContents> {
    client.delete_directory(&id).await
}

/// Saves and deletes entries.
#[tauri::command]
pub async fn server_change_entries(
    client: Client<'_>,
    changes: EntryChanges,
) -> Result<VaultContents> {
    client.change_entries(changes).await
}

/// Gets the earlier versions of an entry.
#[tauri::command]
pub async fn server_entry_revisions(client: Client<'_>, id: String) -> Result<Vec<OpenedEntry>> {
    client.entry_revisions(&id).await
}

/// Gets the deleted entries of a directory that can still be restored.
#[tauri::command]
pub async fn server_deleted_entries(
    client: Client<'_>,
    directory_id: String,
) -> Result<Vec<OpenedEntry>> {
    client.deleted_entries(&directory_id).await
}

/// Gets the settings that are the same on all devices of the user.
#[tauri::command]
pub async fn server_settings(client: Client<'_>) -> Result<UserSettings> {
    client.settings().await
}

/// Saves the settings that are the same on all devices of the user.
#[tauri::command]
pub async fn server_save_settings(
    client: Client<'_>,
    revision: u64,
    content: String,
) -> Result<()> {
    client.save_settings(revision, &content).await
}
