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

use serde::Serialize;
use std::fmt;

/// An error with a code, for which the app shows its own text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Error {
    /// The code from the server, or one of the constants in [`codes`].
    pub code: String,
    /// A description in English, for codes the app doesn't know.
    pub message: String,
}

/// The result type of the library.
pub type Result<T> = std::result::Result<T, Error>;

/// The errors that don't come from the server.
pub mod codes {
    /// The address of the server is malformed, or isn't encrypted.
    pub const INVALID_ADDRESS: &str = "invalid_address";
    /// The server doesn't answer.
    pub const CONNECTION_FAILED: &str = "connection_failed";
    /// Nothing proves that this is the right server, so the server code is needed.
    pub const SERVER_CODE_NEEDED: &str = "server_code_needed";
    /// The given server code is malformed, or the server has another key.
    pub const WRONG_SERVER_CODE: &str = "wrong_server_code";
    /// The server doesn't have the same key as before, so it may be a fake one.
    pub const SERVER_KEY_CHANGED: &str = "server_key_changed";
    /// Something else than a PasswordKeeper server answered.
    pub const NOT_A_SERVER: &str = "not_a_server";
    /// The server didn't accept the content of the request.
    pub const INVALID_REQUEST: &str = "invalid_request";
    /// The server failed.
    pub const SERVER_ERROR: &str = "server_error";
    /// The user isn't allowed to do this.
    pub const NOT_ALLOWED: &str = "not_allowed";
    /// The access token is wrong or too old. Handled inside the library.
    pub(crate) const UNAUTHORIZED: &str = "unauthorized";
    /// The session has ended, so the user must sign in again.
    pub const SESSION_ENDED: &str = "session_ended";
    /// There were too many attempts.
    pub const TOO_MANY_ATTEMPTS: &str = "too_many_attempts";
    /// Nobody is signed in.
    pub const SIGNED_OUT: &str = "signed_out";
    /// The keys have been erased, and the master password is needed again.
    pub const LOCKED: &str = "locked";
    /// The invitation is malformed.
    pub const INVALID_INVITATION: &str = "invalid_invitation";
    /// This device doesn't have the account key.
    pub const ACCOUNT_KEY_NEEDED: &str = "account_key_needed";
    /// The typed account key contains a mistake.
    pub const INVALID_ACCOUNT_KEY: &str = "invalid_account_key";
    /// The typed recovery key contains a mistake.
    pub const INVALID_RECOVERY_KEY: &str = "invalid_recovery_key";
    /// The recovery key was not confirmed correctly.
    pub const WRONG_CONFIRMATION: &str = "wrong_confirmation";
    /// The master password is wrong.
    pub const WRONG_PASSWORD: &str = "wrong_password";
    /// The new master password is too short.
    pub const PASSWORD_TOO_SHORT: &str = "password_too_short";
    /// The keys from the server can't be opened, or the calculation failed.
    pub const ENCRYPTION_FAILED: &str = "encryption_failed";
    /// The server returned older data than before, so it may be hiding changes.
    pub const OLDER_DATA: &str = "older_data";
    /// The vault was opened without a connection, so it can only be read.
    pub const OFFLINE: &str = "offline";
    /// The copy of the vault could not be removed from this device.
    pub const COPY_NOT_REMOVED: &str = "copy_not_removed";
    /// The changes were saved, but the latest data couldn't be received after that.
    pub const SAVED_NOT_SYNCHRONIZED: &str = "saved_not_synchronized";
    /// The entry is larger than the server accepts.
    pub const ENTRY_TOO_LARGE: &str = "entry_too_large";
    /// The user has no such directory. Also from the server.
    pub const DIRECTORY_NOT_FOUND: &str = "directory_not_found";
    /// The user has no such entry. Also from the server.
    pub const ENTRY_NOT_FOUND: &str = "entry_not_found";
    /// The public keys of a user are not the same as before, so someone may be trying to read what is shared with them.
    pub const KEY_CHANGED: &str = "key_changed";
    /// The signatures don't prove who can use a directory or a group.
    pub const ACCESS_NOT_TRUSTED: &str = "access_not_trusted";
    /// The user's permission to the directory isn't enough. Also from the server.
    pub const PERMISSION_NEEDED: &str = "permission_needed";
    /// Only a manager can do this. Also from the server.
    pub const MANAGER_NEEDED: &str = "manager_needed";
    /// There is no such group. Also from the server.
    pub const GROUP_NOT_FOUND: &str = "group_not_found";
    /// There is no such user to share with. Also from the server.
    pub const RECIPIENT_NOT_FOUND: &str = "recipient_not_found";
    /// From the server: nobody would manage the directory or the group, or the user who makes the change wouldn't.
    pub const INCOMPLETE_ACCESS: &str = "incomplete_access";
    /// From the server: the data has been changed after the user last saw it.
    pub const REVISION_CONFLICT: &str = "revision_conflict";
}

impl Error {
    pub(crate) fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }

    pub(crate) fn is(&self, code: &str) -> bool {
        self.code == code
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}

impl std::error::Error for Error {}

impl From<vault_crypto::Error> for Error {
    fn from(error: vault_crypto::Error) -> Self {
        Self::new(codes::ENCRYPTION_FAILED, error.to_string())
    }
}
