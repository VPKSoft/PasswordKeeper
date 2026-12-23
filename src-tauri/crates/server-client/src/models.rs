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

//! The data sent to and received from the server, and given to the app.

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use zeroize::Zeroizing;

/// Bytes that are Base64 in JSON.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Bytes(pub(crate) Vec<u8>);

impl Serialize for Bytes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map(Self).map_err(D::Error::custom)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KdfSettings {
    pub(crate) salt: Bytes,
    pub(crate) memory_kib: u32,
    pub(crate) iterations: u32,
    pub(crate) parallelism: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewPassword {
    pub(crate) kdf: KdfSettings,
    pub(crate) auth_key: Bytes,
    pub(crate) wrapped_user_key: Option<Bytes>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewRecovery {
    pub(crate) auth_key: Bytes,
    pub(crate) wrapped_user_key: Option<Bytes>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UserKeys {
    pub(crate) version: u32,
    pub(crate) kem_public_key: Bytes,
    pub(crate) signing_public_key: Bytes,
    pub(crate) wrapped_private_keys: Bytes,
    pub(crate) signature: Bytes,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VaultKeys {
    pub(crate) wrapped_user_key: Bytes,
    pub(crate) keys: Vec<UserKeys>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tokens {
    pub(crate) access_token: String,
    pub(crate) refresh_token: String,
}

#[derive(Deserialize)]
pub(crate) struct SignedIn {
    pub(crate) user: UserInfo,
    pub(crate) tokens: Tokens,
    pub(crate) vault: Option<VaultKeys>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecoveryInfo {
    pub(crate) user_id: String,
    pub(crate) recovery_wrapped_user_key: Option<Bytes>,
}

#[derive(Deserialize)]
pub(crate) struct SetupState {
    pub(crate) required: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpenedInvitation {
    pub(crate) user_id: String,
    pub(crate) user_name: String,
    pub(crate) display_name: String,
    pub(crate) is_admin: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreatedInvitation {
    pub(crate) token: String,
    pub(crate) expires_at: String,
}

/// A user, as the user sees themself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub id: String,
    pub user_name: String,
    pub display_name: String,
    /// `admin`, `manager` or `member`.
    pub role: String,
}

/// Whether someone is signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// Nobody is signed in.
    SignedOut,
    /// The keys have been erased, and the master password is needed.
    Locked,
    /// The keys are in memory.
    Unlocked,
}

/// The state of the connection, for the app to show.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The code for recognizing the server on another device. None if its certificate is from a certificate authority.
    pub server_code: Option<String>,
    pub state: State,
    /// The address of the server.
    pub server: Option<String>,
    pub user: Option<UserInfo>,
    /// The number that other users can compare to be sure they have the right keys. The admin has none.
    pub fingerprint: Option<String>,
    /// Whether this device has the account key for the next time.
    pub is_account_key_saved: bool,
    /// Whether the vault was opened from the copy on this device, without a connection.
    pub is_offline: bool,
    /// When the vault was last received from the server, in milliseconds since 1970.
    pub synced_at: Option<u64>,
}

/// The new keys, for the user to write down.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewKeys {
    pub account_key: String,
    pub recovery_key: String,
}

/// Who an invitation is for.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitee {
    pub server: String,
    pub user_name: String,
    pub display_name: String,
    /// Accepting replaces the current admin.
    pub is_admin: bool,
}

/// An invitation the admin gives to a user. It is shown only once.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub text: String,
    pub expires_at: String,
}

/// A place where the user is signed in.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub device_name: String,
    pub created_at: String,
    pub expires_at: String,
    pub is_current: bool,
}

/// A user, as the admin sees them.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedUser {
    pub id: String,
    pub user_name: String,
    pub display_name: String,
    pub role: String,
    /// `invited`, `active` or `disabled`.
    pub status: String,
    pub created_at: String,
}

/// The changes to a user. Those left out stay as they are.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserChanges {
    pub display_name: Option<String>,
    pub role: Option<String>,
    pub enabled: Option<bool>,
}

/// A line of the audit log.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: i64,
    pub occurred_at: String,
    pub actor_user_id: Option<String>,
    pub event_type: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    /// More information as JSON.
    pub details: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SealedSettings {
    pub(crate) revision: u64,
    pub(crate) content: Option<Bytes>,
}

/// The opened vault, or the part of it that has changed.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultContents {
    /// All directories, also those that haven't changed.
    pub directories: Vec<OpenedDirectory>,
    pub entries: Vec<OpenedEntry>,
    /// The IDs of the entries that no longer exist.
    pub removed: Vec<String>,
    /// The groups the user is in, and those that use or have used the user's shared directories.
    pub groups: Vec<OpenedGroup>,
    /// The users of the shared directories and the groups.
    pub users: Vec<KnownUser>,
}

/// A directory. The app decides what the properties contain.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDirectory {
    pub id: String,
    pub revision: u64,
    /// Missing if the data has been damaged or changed by someone else.
    pub properties: Option<String>,
    pub is_shared: bool,
    /// Whether the user has access, but the app of someone who manages the directory hasn't given the key yet.
    pub is_waiting_for_key: bool,
    /// Who can use a shared directory. Missing if the signatures don't prove it.
    pub access: Option<DirectoryAccessInfo>,
}

/// Who can use a shared directory.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryAccessInfo {
    /// Needed for changing the access.
    pub revision: u64,
    /// The ID of the user who created the directory. Everything else depends on this being the right user.
    pub created_by: String,
    /// What the user can do: `read`, `write` or `manage`. Missing if nothing has been signed for them.
    pub permission: Option<String>,
    pub grants: Vec<AccessGrant>,
}

/// A permission for either a user or a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessGrant {
    pub user_id: Option<String>,
    pub group_id: Option<String>,
    /// `read`, `write` or `manage`.
    pub permission: String,
}

/// A group of users.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedGroup {
    pub id: String,
    pub name: String,
    /// Needed for changing the members.
    pub revision: u64,
    pub is_deleted: bool,
    /// False before a manager of the group has saved its members for the first time.
    pub is_in_use: bool,
    /// The ID of the user who took the group into use.
    pub created_by: Option<String>,
    /// Whether the user can change the members.
    pub is_manager: bool,
    pub members: Vec<GroupMember>,
}

/// A member of a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupMember {
    pub user_id: String,
    pub is_manager: bool,
    /// Added by the admin, but not yet approved by a manager of the group.
    #[serde(default)]
    pub is_waiting: bool,
}

/// Another user, or the user themself.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownUser {
    pub id: String,
    /// The names are missing if the keys can't be trusted, and may be missing for the user themself.
    pub user_name: Option<String>,
    pub display_name: Option<String>,
    pub is_active: bool,
    /// The number to compare with the one the other user sees. Missing if the keys are not the same as before.
    pub fingerprint: Option<String>,
}

/// Who a directory can be shared with.
#[derive(Debug, Clone, Serialize)]
pub struct ShareTargets {
    pub users: Vec<KnownUser>,
    pub groups: Vec<OpenedGroup>,
}

/// A group, as the admin sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedGroup {
    pub id: String,
    pub name: String,
    /// Whether a manager of the group has taken it into use.
    pub has_key: bool,
    pub created_at: String,
    pub members: Vec<GroupMember>,
}

/// An entry. The app decides what the content is.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedEntry {
    pub id: String,
    pub directory_id: String,
    pub revision: u64,
    /// Missing if the data has been damaged or changed by someone else.
    pub content: Option<String>,
    pub created_at: String,
    /// When this revision was saved.
    pub saved_at: String,
    pub deleted_at: Option<String>,
}

/// An entry read for something else than the view.
pub struct ReadEntry {
    pub id: String,
    /// Whether the entry is in a shared directory.
    pub is_shared: bool,
    pub content: Zeroizing<String>,
}

/// The entries to save and delete. Moving an entry means saving a new one and deleting the old one.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryChanges {
    pub saved: Vec<EntryToSave>,
    pub deleted: Vec<EntryToDelete>,
}

/// An entry to save.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryToSave {
    /// If missing, a new entry gets a new ID.
    pub id: Option<String>,
    pub directory_id: String,
    /// The revision the user has changed, or 0 for a new entry.
    pub revision: u64,
    pub content: String,
}

/// An entry to delete.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryToDelete {
    pub id: String,
    /// The latest revision the user has seen.
    pub revision: u64,
}

/// The settings of the user, which are the same on all devices.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    /// 0 if nothing has been saved yet.
    pub revision: u64,
    pub content: Option<String>,
}
