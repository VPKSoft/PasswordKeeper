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

use server_client::{
    AuditEvent, Invitation, Invitee, ManagedUser, NewKeys, Result, ServerClient, SessionInfo,
    Status, SystemStore, UserChanges,
};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use zeroize::Zeroizing;

type Client<'a> = State<'a, ServerClient>;

/// Creates the client the commands use.
pub fn create_client() -> ServerClient {
    ServerClient::new(SystemStore, &tauri_plugin_os::hostname())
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

/// Erases the keys from memory when the view is locked.
#[tauri::command]
pub async fn server_lock(client: Client<'_>) -> Result<()> {
    client.lock();
    Ok(())
}

/// Opens the keys again with the master password.
#[tauri::command]
pub async fn server_unlock(client: Client<'_>, password: String) -> Result<Status> {
    client.unlock(Zeroizing::new(password)).await
}

/// Ends the session.
#[tauri::command]
pub async fn server_sign_out(client: Client<'_>) -> Result<()> {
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
