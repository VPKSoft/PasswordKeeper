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

import { invoke } from "@tauri-apps/api/core";

/** The shortest accepted new master password. The backend checks it too. */
const minPasswordLength = 12;

/** The accepted user names, as on the server. */
const userNamePattern = /^[A-Za-z0-9][A-Za-z0-9._@-]{0,63}$/;

/** The roles the admin can give to a user. */
type AssignableRole = "manager" | "member";

/** The signed-in user. */
type ServerUser = {
    id: string;
    userName: string;
    displayName: string;
    role: "admin" | AssignableRole;
};

/** The state of the connection to the server. */
type ServerStatus = {
    /** Whether someone is signed in. When locked, the master password is needed again. */
    state: "signedOut" | "locked" | "unlocked";
    /** The address of the server. */
    server: string | null;
    user: ServerUser | null;
    /** The number that other users can compare to be sure they have the right keys. The admin has none. */
    fingerprint: string | null;
    /** A value indicating whether this device has the account key for the next time. */
    isAccountKeySaved: boolean;
    /** A value indicating whether the vault was opened from the copy on this device, without a connection. */
    isOffline: boolean;
    /** When the vault was last received from the server, in milliseconds since 1970. */
    syncedAt: number | null;
};

/** The new keys of an account, for the user to write down. */
type NewKeys = {
    accountKey: string;
    recoveryKey: string;
};

/** Who an invitation is for. */
type Invitee = {
    server: string;
    userName: string;
    displayName: string;
    /** A value indicating whether accepting replaces the current admin. */
    isAdmin: boolean;
};

/** An invitation the admin gives to a user. It is shown only once. */
type Invitation = {
    text: string;
    expiresAt: string;
};

/** A place where the user is signed in. */
type ServerSession = {
    id: string;
    deviceName: string;
    createdAt: string;
    expiresAt: string;
    isCurrent: boolean;
};

/** A user, as the admin sees them. */
type ManagedUser = {
    id: string;
    userName: string;
    displayName: string;
    role: "admin" | AssignableRole;
    status: "invited" | "active" | "disabled";
    createdAt: string;
};

/** The changes to a user. Those left out stay as they are. */
type UserChanges = {
    displayName?: string;
    role?: AssignableRole;
    enabled?: boolean;
};

/** A line of the audit log. */
type AuditEvent = {
    id: number;
    occurredAt: string;
    actorUserId: string | null;
    eventType: string;
    targetType: string | null;
    targetId: string | null;
    /** More information as JSON. */
    details: string;
};

/** A directory of the vault. */
type OpenedDirectory = {
    id: string;
    revision: number;
    /** What the app has saved as JSON, or `null` if it could not be opened. */
    properties: string | null;
};

/** An entry of the vault. */
type OpenedEntry = {
    id: string;
    directoryId: string;
    revision: number;
    /** What the app has saved as JSON, or `null` if it could not be opened. */
    content: string | null;
    createdAt: string;
    savedAt: string;
    deletedAt: string | null;
};

/** The vault, or what has changed in it. */
type VaultContents = {
    /** All directories. */
    directories: OpenedDirectory[];
    entries: OpenedEntry[];
    /** The identifiers of the entries that no longer exist. */
    removed: string[];
};

/** An entry to save. */
type EntryToSave = {
    /** Left out for a new entry. */
    id?: string;
    directoryId: string;
    /** The revision that was changed, or 0 for a new entry. */
    revision: number;
    content: string;
};

/** The entries to save and delete. */
type EntryChanges = {
    saved: EntryToSave[];
    deleted: { id: string; revision: number }[];
};

/** The error of the commands below. The texts for the codes are in the `server` localization. */
type ServerError = {
    code: string;
    message: string;
};

/**
 * Converts anything caught from the commands below to a {@link ServerError}.
 * @param error The caught value.
 * @returns The error.
 */
const toServerError = (error: unknown): ServerError => {
    if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
        return { code: String(error.code), message: String(error.message) };
    }
    return { code: "unknown", message: String(error) };
};

/**
 * The commands for using a server. The keys and the session stay in the backend.
 * All of them fail with a {@link ServerError}.
 */
const serverCommands = {
    status: () => invoke<ServerStatus>("server_status"),
    isSetupRequired: (server: string) => invoke<boolean>("server_is_setup_required", { server }),
    openInvitation: (invitation: string) => invoke<Invitee>("server_open_invitation", { invitation }),
    createKeys: () => invoke<NewKeys>("server_create_keys"),
    discardKeys: () => invoke<void>("server_discard_keys"),
    createAdmin: (values: {
        server: string;
        code: string;
        userName: string;
        displayName: string;
        password: string;
        confirmation: string;
    }) => invoke<ServerStatus>("server_create_admin", values),
    acceptInvitation: (values: { invitation: string; password: string; confirmation: string }) =>
        invoke<ServerStatus>("server_accept_invitation", values),
    signIn: (values: { server: string; userName: string; password: string; accountKey?: string }) =>
        invoke<ServerStatus>("server_sign_in", values),
    recover: (values: {
        server: string;
        userName: string;
        recoveryKey: string;
        password: string;
        confirmation: string;
    }) => invoke<ServerStatus>("server_recover", values),
    lock: () => invoke<void>("server_lock"),
    unlock: (password: string) => invoke<ServerStatus>("server_unlock", { password }),
    signOut: () => invoke<void>("server_sign_out"),
    changePassword: (currentPassword: string, newPassword: string) =>
        invoke<void>("server_change_password", { currentPassword, newPassword }),
    accountKey: (password: string) => invoke<string>("server_account_key", { password }),
    sessions: () => invoke<ServerSession[]>("server_sessions"),
    revokeSession: (id: string) => invoke<void>("server_revoke_session", { id }),
    users: () => invoke<ManagedUser[]>("server_users"),
    inviteUser: (values: { userName: string; displayName: string; role: AssignableRole }) =>
        invoke<Invitation>("server_invite_user", values),
    renewInvitation: (id: string) => invoke<Invitation>("server_renew_invitation", { id }),
    updateUser: (id: string, changes: UserChanges) => invoke<void>("server_update_user", { id, changes }),
    deleteUser: (id: string) => invoke<void>("server_delete_user", { id }),
    transferAdmin: (values: { password: string; userName: string; displayName: string }) =>
        invoke<Invitation>("server_transfer_admin", values),
    auditLog: (before?: number) => invoke<AuditEvent[]>("server_audit_log", { before }),
    removeCopy: () => invoke<void>("server_remove_copy"),
    syncVault: () => invoke<VaultContents>("server_vault_sync"),
    vaultContents: () => invoke<VaultContents>("server_vault_contents"),
    createDirectory: (properties: string) =>
        invoke<[id: string, changes: VaultContents]>("server_create_directory", { properties }),
    updateDirectory: (id: string, revision: number, properties: string) =>
        invoke<VaultContents>("server_update_directory", { id, revision, properties }),
    deleteDirectory: (id: string) => invoke<VaultContents>("server_delete_directory", { id }),
    changeEntries: (changes: EntryChanges) => invoke<VaultContents>("server_change_entries", { changes }),
    entryRevisions: (id: string) => invoke<OpenedEntry[]>("server_entry_revisions", { id }),
    deletedEntries: (directoryId: string) => invoke<OpenedEntry[]>("server_deleted_entries", { directoryId }),
    settings: () => invoke<{ revision: number; content: string | null }>("server_settings"),
    saveSettings: (revision: number, content: string) => invoke<void>("server_save_settings", { revision, content }),
};

const lastSignInKey = "serverLastSignIn";

/** The server and the user name of the latest sign-in on this device. */
type LastSignIn = {
    server: string;
    userName: string;
};

/**
 * Gets the server and the user name of the latest sign-in on this device.
 * @returns The values, or `undefined` if nobody has signed in.
 */
const getLastSignIn = (): LastSignIn | undefined => {
    try {
        const value = JSON.parse(localStorage.getItem(lastSignInKey) ?? "null");
        return typeof value?.server === "string" && typeof value?.userName === "string" ? value : undefined;
    } catch {
        return undefined;
    }
};

/**
 * Remembers the server and the user name for the next sign-in.
 * @param status The state after signing in.
 */
const setLastSignIn = ({ server, user }: ServerStatus) => {
    if (server && user) {
        localStorage.setItem(lastSignInKey, JSON.stringify({ server, userName: user.userName }));
    }
};

export { getLastSignIn, minPasswordLength, serverCommands, setLastSignIn, toServerError, userNamePattern };
export type {
    AssignableRole,
    AuditEvent,
    EntryChanges,
    EntryToSave,
    Invitation,
    Invitee,
    ManagedUser,
    NewKeys,
    OpenedDirectory,
    OpenedEntry,
    ServerError,
    ServerSession,
    ServerStatus,
    UserChanges,
    VaultContents,
};
