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

import * as React from "react";
import { useLocalize } from "../I18n";
import type { DataEntry, FileOptions } from "../types/PasswordEntry";
import {
    type AccessGrant,
    type EntryChanges,
    type GroupMember,
    type OpenedEntry,
    type ServerError,
    type ServerStatus,
    type VaultContents,
    serverCommands,
    toServerError,
} from "../utilities/app/Server";
import {
    type ImportResult,
    type PlaceholderNames,
    type VaultData,
    applyChanges,
    compareImported,
    directoryProperties,
    emptyVault,
    getEntriesToImport,
    parseObject,
    planImport,
    toContent,
    toDataEntry,
    toDataSource,
    toFileData,
} from "../utilities/app/Vault";

/** How often the changes made on other devices are fetched. */
const syncInterval = 60_000;

/** The errors after which the vault can't be used without signing in or unlocking. */
const sessionLostCodes = new Set(["session_ended", "signed_out", "locked"]);

/** The errors which mean that the server can't be reached at the moment. */
const connectionCodes = new Set(["connection_failed", "server_error"]);

/** The user's settings on the server. */
type VaultSettings = {
    revision: number;
    /** All of the settings. Those this version of the app doesn't know are kept. */
    values: { fileOptions?: FileOptions };
};

const noSettings: VaultSettings = { revision: 0, values: {} };

/**
 * A custom hook for the vault of the signed-in user. Every change is saved to the server at once.
 *
 * The functions that change something fail with a {@link ServerError}.
 * @param canOpen A value indicating whether the vault can be displayed. It must not hide unsaved changes to a file.
 * @param onSessionLost Occurs when the session has ended and the user must sign in again.
 * @returns The state of the vault and the functions to use it.
 */
const useVault = (canOpen: boolean, onSessionLost: (error: ServerError) => void) => {
    const [status, setStatus] = React.useState<ServerStatus>();
    const [data, setData] = React.useState<VaultData>(emptyVault);
    const [settings, setSettings] = React.useState<VaultSettings>(noSettings);
    const [connectionError, setConnectionError] = React.useState<ServerError>();
    const lv = useLocalize("vault");
    const names = React.useMemo<PlaceholderNames>(
        () => ({ damaged: lv("damaged"), waiting: lv("waitingForKey") }),
        [lv]
    );

    const dataRef = React.useRef<VaultData>(emptyVault);
    const settingsRef = React.useRef<VaultSettings>(noSettings);
    // Grows when the vault closes, so that nothing that arrives after that is displayed.
    const generationRef = React.useRef(0);
    const queueRef = React.useRef<Promise<unknown>>(Promise.resolve());
    const idsRef = React.useRef(new Map<string, number>());

    const onSessionLostRef = React.useRef(onSessionLost);
    React.useEffect(() => {
        onSessionLostRef.current = onSessionLost;
    }, [onSessionLost]);

    const hasVault = status !== undefined && status.state !== "signedOut" && status.user?.role !== "admin";
    const isUnlocked = hasVault && status.state === "unlocked";
    const isOpen = isUnlocked && canOpen;
    const isOffline = isOpen && status.isOffline;

    const getId = React.useCallback((id: string) => {
        const known = idsRef.current.get(id) ?? idsRef.current.size + 1;
        idsRef.current.set(id, known);
        return known;
    }, []);

    const replaceData = React.useCallback((newData: VaultData) => {
        dataRef.current = newData;
        setData(newData);
    }, []);

    const replaceSettings = React.useCallback((newSettings: VaultSettings) => {
        settingsRef.current = newSettings;
        setSettings(newSettings);
    }, []);

    const loadStatus = React.useCallback(async () => setStatus(await serverCommands.status()), []);

    // Someone may be signed in already, as the session survives reloading the view.
    React.useEffect(() => {
        void loadStatus();
    }, [loadStatus]);

    // Runs an action after the earlier ones, as the backend tells each change only once.
    const run = React.useCallback(
        <T>(action: (isCurrent: () => boolean) => Promise<T>): Promise<T> => {
            const generation = generationRef.current;
            const isCurrent = () => generation === generationRef.current;
            const next = async () => {
                if (!isCurrent()) {
                    throw { code: "locked", message: "" };
                }
                try {
                    return await action(isCurrent);
                } catch (error) {
                    if (!isCurrent()) {
                        throw { code: "locked", message: "" };
                    }
                    const serverError = toServerError(error);
                    if (sessionLostCodes.has(serverError.code)) {
                        void loadStatus();
                        onSessionLostRef.current(serverError);
                    }
                    throw serverError;
                }
            };
            const result = queueRef.current.then(next, next);
            queueRef.current = result.catch(() => undefined);
            return result;
        },
        [loadStatus]
    );

    const apply = React.useCallback(
        (changes: VaultContents, isCurrent: () => boolean) => {
            if (isCurrent()) {
                replaceData(applyChanges(dataRef.current, changes));
                setConnectionError(undefined);
            }
        },
        [replaceData]
    );

    const loadSettings = React.useCallback(
        async (isCurrent: () => boolean) => {
            const { revision, content } = await serverCommands.settings();
            if (isCurrent()) {
                replaceSettings({ revision, values: parseObject(content) ?? {} });
            }
        },
        [replaceSettings]
    );

    /**
     * Gets the changes made on other devices.
     */
    const refresh = React.useCallback(
        () =>
            run(async isCurrent => {
                try {
                    apply(await serverCommands.syncVault(), isCurrent);
                    await loadSettings(isCurrent);
                } catch (error) {
                    const serverError = toServerError(error);
                    if (!connectionCodes.has(serverError.code)) {
                        throw serverError;
                    }
                    if (isCurrent()) {
                        setConnectionError(serverError);
                    }
                }
            }),
        [apply, loadSettings, run]
    );

    // Displays an error of something the user didn't request in the main view.
    const onQuietError = React.useCallback((error: unknown) => {
        const serverError = toServerError(error);
        if (!sessionLostCodes.has(serverError.code)) {
            setConnectionError(serverError);
        }
    }, []);

    const refreshQuietly = React.useCallback(() => {
        refresh().catch(onQuietError);
    }, [onQuietError, refresh]);

    // Forget everything when the vault closes, and open it when the user has signed in or unlocked it.
    const userId = status?.user?.id;
    React.useEffect(() => {
        if (!isOpen || !userId) {
            return;
        }
        // What is on this device can be displayed at once
        run(async isCurrent => {
            const contents = await serverCommands.vaultContents();
            if (isCurrent()) {
                replaceData(applyChanges(emptyVault, contents));
            }
            if (isOffline) {
                await loadSettings(isCurrent);
            }
        }).catch(onQuietError);

        let timer: ReturnType<typeof setInterval> | undefined;
        if (!isOffline) {
            refreshQuietly();
            timer = setInterval(refreshQuietly, syncInterval);
            globalThis.addEventListener("focus", refreshQuietly);
        }
        return () => {
            clearInterval(timer);
            globalThis.removeEventListener("focus", refreshQuietly);
            generationRef.current++;
            replaceData(emptyVault);
            replaceSettings(noSettings);
            setConnectionError(undefined);
        };
    }, [isOffline, isOpen, loadSettings, onQuietError, refreshQuietly, replaceData, replaceSettings, run, userId]);

    /**
     * Erases the keys and the opened data from the memory.
     */
    const lock = React.useCallback(() => {
        void serverCommands.lock();
        setStatus(current => (current?.state === "unlocked" ? { ...current, state: "locked" } : current));
    }, []);

    /**
     * Opens the vault again.
     */
    const unlock = React.useCallback(async (password: string) => setStatus(await serverCommands.unlock(password)), []);

    const signOut = React.useCallback(async () => {
        await serverCommands.signOut();
        await loadStatus();
    }, [loadStatus]);

    const change = React.useCallback(
        async (changes: EntryChanges, isCurrent: () => boolean) => {
            const result = await serverCommands.changeEntries(changes);
            apply(result, isCurrent);
            return result;
        },
        [apply]
    );

    /**
     * Saves a new or changed entry. The parent of the entry tells the directory.
     * @returns The identifier of the saved entry in the user interface.
     */
    const saveEntry = React.useCallback(
        (entry: DataEntry) =>
            run(async isCurrent => {
                const directory = dataRef.current.directories.find(item => getId(item.id) === entry.parentId);
                if (!directory) {
                    throw { code: "directory_not_found", message: "" };
                }
                const known = entry.vault && dataRef.current.entries.get(entry.vault.id);
                const content = toContent(entry);
                const isMoved = known !== undefined && known.directoryId !== directory.id;
                if (known && !isMoved && known.content === content) {
                    return entry.id;
                }
                const isNew = !known || isMoved;
                // The revision that was opened for editing, so that changes made elsewhere after that are noticed
                const target = isNew ? { revision: 0 } : { id: known.id, revision: entry.vault?.revision ?? 0 };
                const { entries } = await change(
                    {
                        saved: [{ ...target, directoryId: directory.id, content }],
                        // Moving makes a new entry, as the directory is encrypted with the content.
                        deleted: isMoved && entry.vault ? [{ id: known.id, revision: entry.vault.revision }] : [],
                    },
                    isCurrent
                );
                const saved = isNew
                    ? entries.findLast(item => item.directoryId === directory.id && item.content === content)
                    : undefined;
                return saved ? getId(saved.id) : entry.id;
            }),
        [change, getId, run]
    );

    /**
     * Makes an edited entry continue from the latest version, so that saving it replaces changes made elsewhere.
     */
    const rebaseEntry = React.useCallback((entry: DataEntry): DataEntry => {
        const latest = entry.vault && dataRef.current.entries.get(entry.vault.id);
        return { ...entry, vault: latest && { id: latest.id, revision: latest.revision, isDamaged: false } };
    }, []);

    const deleteEntry = React.useCallback(
        (entry: DataEntry) =>
            run(async isCurrent => {
                if (entry.vault) {
                    const { id, revision } = entry.vault;
                    await change({ saved: [], deleted: [{ id, revision }] }, isCurrent);
                }
            }),
        [change, run]
    );

    /**
     * Creates a directory, or changes the name of an existing one. Only a new directory can be made a shared one.
     * @returns The identifier of the directory in the user interface.
     */
    const saveDirectory = React.useCallback(
        (name: string, directory?: DataEntry, options?: { isGeneral?: boolean; isShared?: boolean }) =>
            run(async isCurrent => {
                if (!directory?.vault) {
                    const properties = JSON.stringify({ name, ...(options?.isGeneral && { isGeneral: true }) });
                    const [id, changes] = options?.isShared
                        ? await serverCommands.createSharedDirectory(properties)
                        : await serverCommands.createDirectory(properties);
                    apply(changes, isCurrent);
                    return getId(id);
                }
                const { id, revision } = directory.vault;
                const known = dataRef.current.directories.find(item => item.id === id);
                // With a name of its own it is an ordinary directory
                const { isGeneral: _isGeneral, ...properties } = (known && directoryProperties(known)) ?? {};
                const newProperties = JSON.stringify({ ...properties, name });
                apply(await serverCommands.updateDirectory(id, revision, newProperties), isCurrent);
                return directory.id;
            }),
        [apply, getId, run]
    );

    const deleteDirectory = React.useCallback(
        (directory: DataEntry) =>
            run(async isCurrent => {
                if (directory.vault) {
                    apply(await serverCommands.deleteDirectory(directory.vault.id), isCurrent);
                }
            }),
        [apply, run]
    );

    /**
     * Gets who a directory can be shared with.
     */
    const loadShareTargets = React.useCallback(() => run(() => serverCommands.shareTargets()), [run]);

    /**
     * Changes who can use a shared directory.
     */
    const saveAccess = React.useCallback(
        (directoryId: string, revision: number, grants: AccessGrant[]) =>
            run(async isCurrent =>
                apply(await serverCommands.setDirectoryAccess(directoryId, revision, grants), isCurrent)
            ),
        [apply, run]
    );

    /**
     * Creates a group.
     * @returns The identifier of the group.
     */
    const createGroup = React.useCallback(
        (name: string) =>
            run(async isCurrent => {
                const [id, changes] = await serverCommands.createGroup(name);
                apply(changes, isCurrent);
                return id;
            }),
        [apply, run]
    );

    /**
     * Changes the members of a group.
     */
    const saveMembers = React.useCallback(
        (groupId: string, revision: number, members: GroupMember[]) =>
            run(async isCurrent => apply(await serverCommands.setGroupMembers(groupId, revision, members), isCurrent)),
        [apply, run]
    );

    /**
     * Gets the earlier versions of an entry, or the deleted entries of all directories if no entry is given.
     */
    const loadOldEntries = React.useCallback(
        (entry?: DataEntry) =>
            run(async (): Promise<OpenedEntry[]> => {
                if (entry?.vault) {
                    return await serverCommands.entryRevisions(entry.vault.id);
                }
                const result: OpenedEntry[] = [];
                for (const { id, isWaitingForKey } of dataRef.current.directories) {
                    if (!isWaitingForKey) {
                        result.push(...(await serverCommands.deletedEntries(id)));
                    }
                }
                return result.sort((a, b) => (b.deletedAt ?? "").localeCompare(a.deletedAt ?? ""));
            }),
        [run]
    );

    /**
     * Saves an earlier version or a deleted entry as the latest version.
     */
    const restoreEntry = React.useCallback(
        (entry: OpenedEntry) =>
            run(async isCurrent => {
                const { id, directoryId, content } = entry;
                if (content !== null) {
                    // An entry that still exists has a later revision
                    const revision = dataRef.current.entries.get(id)?.revision ?? entry.revision;
                    await change({ saved: [{ id, directoryId, revision, content }], deleted: [] }, isCurrent);
                }
                return getId(id);
            }),
        [change, getId, run]
    );

    const toDisplayed = React.useCallback(
        (entry: OpenedEntry) => toDataEntry(entry, getId(entry.id), getId(entry.directoryId), names.damaged),
        [getId, names]
    );

    const saveOptions = React.useCallback(
        (fileOptions: FileOptions) =>
            run(async isCurrent => {
                const { revision, values } = settingsRef.current;
                const newValues = { ...values, fileOptions };
                await serverCommands.saveSettings(revision, JSON.stringify(newValues));
                if (isCurrent()) {
                    replaceSettings({ revision: revision + 1, values: newValues });
                }
            }),
        [replaceSettings, run]
    );

    /**
     * Copies the categories and entries of a file to the vault, and compares the result with the file.
     */
    const importFile = React.useCallback(
        (entries: DataEntry[], fileOptions?: FileOptions) =>
            run(async (isCurrent): Promise<ImportResult> => {
                const checkIsCurrent = () => {
                    if (!isCurrent()) {
                        throw { code: "locked", message: "" };
                    }
                };
                apply(await serverCommands.syncVault(), isCurrent);
                checkIsCurrent();
                const plan = planImport(entries, dataRef.current, lv("general"));
                for (const directory of plan.directories) {
                    if (!directory.id) {
                        const { name, isGeneral } = directory;
                        const properties = JSON.stringify({ name, isGeneral });
                        const [id, changes] = await serverCommands.createDirectory(properties);
                        directory.id = id;
                        apply(changes, isCurrent);
                        checkIsCurrent();
                    }
                }
                const saved = getEntriesToImport(plan, dataRef.current);
                if (saved.length > 0) {
                    await change({ saved, deleted: [] }, isCurrent);
                    checkIsCurrent();
                }

                // The settings of the vault are not replaced if there already are some
                await loadSettings(isCurrent);
                const { revision, values } = settingsRef.current;
                if (fileOptions && !values.fileOptions) {
                    const newValues = { ...values, fileOptions };
                    await serverCommands.saveSettings(revision, JSON.stringify(newValues));
                    await loadSettings(isCurrent);
                }

                // Everything here has come back from the server
                const contents = await serverCommands.vaultContents();
                checkIsCurrent();
                replaceData(applyChanges(emptyVault, contents));
                const total = plan.directories.reduce((sum, { contents }) => sum + contents.length, 0);
                return {
                    saved: saved.length,
                    existing: total - saved.length,
                    tooLarge: plan.tooLarge,
                    different: compareImported(plan, dataRef.current),
                };
            }),
        [apply, change, loadSettings, lv, replaceData, run]
    );

    const getFileData = React.useCallback(
        () => toFileData(dataRef.current, settingsRef.current.values.fileOptions),
        []
    );

    const dataSource = React.useMemo(() => toDataSource(data, getId, names), [data, getId, names]);

    return {
        status,
        setStatus,
        /** Whether the vault is displayed. */
        isOpen,
        /** Whether the vault is waiting for a file to be saved or closed. */
        isWaiting: isUnlocked && !canOpen,
        isLocked: hasVault && status.state === "locked",
        /** Whether the vault was opened without a connection and can only be read. */
        isOffline,
        connectionError,
        dataSource,
        /** The vault as it came from the backend. */
        data,
        options: settings.values.fileOptions,
        refresh,
        lock,
        unlock,
        signOut,
        saveEntry,
        rebaseEntry,
        deleteEntry,
        saveDirectory,
        deleteDirectory,
        loadShareTargets,
        saveAccess,
        createGroup,
        saveMembers,
        loadOldEntries,
        restoreEntry,
        toDisplayed,
        saveOptions,
        importFile,
        getFileData,
    };
};

export { useVault };
