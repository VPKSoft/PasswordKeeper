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

//! Connects the app to a PasswordKeeper server: accounts, the vault and managing the users.
//!
//! The master password and the keys stay here. The server gets only the sign-in key and encrypted keys, and the
//! user interface only what it shows. See the [server migration plan] for the whole design.
//!
//! [server migration plan]: https://github.com/VPKSoft/PasswordKeeper/blob/develop/docs/server-migration-plan.md

#![forbid(unsafe_code)]

mod access;
mod account_keys;
mod api;
mod client;
mod data;
mod error;
mod keys;
mod known_servers;
mod models;
mod offline;
mod sharing;

pub use account_keys::{AccountKeyStore, MemoryStore, SystemStore};
pub use client::{ServerClient, MIN_PASSWORD_LEN};
pub use error::{codes, Error, Result};
pub use known_servers::KnownServers;
pub use models::{
    AccessGrant, AuditEvent, DirectoryAccessInfo, EntryChanges, EntryToDelete, EntryToSave,
    GroupMember, Invitation, Invitee, KnownUser, ManagedGroup, ManagedUser, NewKeys,
    OpenedDirectory, OpenedEntry, OpenedGroup, ReadEntry, SessionInfo, ShareTargets, State, Status,
    UserChanges, UserInfo, UserSettings, VaultContents,
};
pub use offline::{FolderStore, NoOfflineStore, OfflineStore};
