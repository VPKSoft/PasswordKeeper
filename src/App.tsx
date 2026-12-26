/*
MIT License

Copyright (c) 2024 Petteri Kautonen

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
import "./App.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { exit } from "@tauri-apps/plugin-process";
import { open } from "@tauri-apps/plugin-shell";
import classNames from "classnames";
import { styled } from "styled-components";
import { StateFlags, restoreStateCurrent, saveWindowState } from "tauri-plugin-window-state";
import { setLocale, useLocalize } from "./I18n";
import type { CommonProps } from "./components/Types";
import type { VaultActionNames } from "./components/app/AppMenu";
import { StyledAppMenuToolbar } from "./components/app/AppMenuToolbar";
import { StyledTitle } from "./components/app/WindowTitle";
import { useNotify } from "./components/reusable/Notify";
import { StyledPasswordList } from "./components/reusable/PasswordList";
import { SearchMode, type SearchTextBoxValue } from "./components/reusable/inputs/SearchTextBox";
import { StyledEntryEditor } from "./components/software/EntryEditor";
import { StyledLockScreen } from "./components/software/LockScreen";
import type { WaitedPasskey } from "./components/software/PasskeyWaitNotice";
import { StyledStartView } from "./components/software/StartView";
import { VaultNotice } from "./components/software/VaultNotice";
import { StyledAboutPopup } from "./components/software/popups/AboutPopup";
import { BrowsersPopup } from "./components/software/popups/BrowsersPopup";
import { StyledConfirmPopup } from "./components/software/popups/ConfirmPopup";
import { DirectoryPopup } from "./components/software/popups/DirectoryPopup";
import { StyledEditEntryPopup } from "./components/software/popups/EditEntryPopup";
import { FilePreferencesPopupStyled } from "./components/software/popups/FilePreferencesPopup";
import { StyledGroupsPopup } from "./components/software/popups/GroupsPopup";
import { ImportResultPopup } from "./components/software/popups/ImportResultPopup";
import { StyledOldEntriesPopup } from "./components/software/popups/OldEntriesPopup";
import { StyledOpenSaveFilePopup } from "./components/software/popups/OpenSaveFilePopup";
import { StyledPreferencesPopup } from "./components/software/popups/PreferencesPopup";
import { StyledServerPopup } from "./components/software/popups/ServerPopup";
import { StyledSharingPopup } from "./components/software/popups/SharingPopup";
import { useAntdTheme, useAntdToken } from "./context/AntdThemeContext";
import { useBrowsers } from "./hooks/UseBrowsers";
import { useCaptureClipboardCopy } from "./hooks/UseCaptureClipboardCopy";
import { TimeInterval, useTimeout } from "./hooks/UseTimeout";
import { useVault } from "./hooks/UseVault";
import { canModify, canWrite } from "./misc/DataUtils";
import { addPasskey, getPasskeys } from "./misc/EntryTypes";
import { DialogButtons, DialogResult, FileQueryMode, ModifyType, PopupType } from "./types/Enums";
import type { DataEntry, FileOptions } from "./types/PasswordEntry";
import { type BrowserEvent, browserCommands } from "./utilities/app/Browsers";
import { loadExportFile } from "./utilities/app/ExportFiles";
import { generateTags, loadFile, saveFile } from "./utilities/app/Files";
import { type OpenedEntry, type ServerError, type ServerStatus, toServerError } from "./utilities/app/Server";
import { useSettings } from "./utilities/app/Settings";
import type { ImportResult } from "./utilities/app/Vault";
import { ExportError } from "./utilities/importers/Draft";
import { isExportFile } from "./utilities/importers/ReadExport";
const appWindow = getCurrentWebviewWindow();

/** The key in the local storage for showing the fields without a value. */
const emptyFieldsKey = "emptyFields";

/**
 * The props for the {@link App} component.
 */
type AppProps = CommonProps;

/**
 * The application main component.
 * @param param0 The component props: {@link AppProps}.
 * @returns A component.
 */
const App = ({ className }: AppProps) => {
    // The i18next localization hooks.
    const lm = useLocalize("messages");
    const ls = useLocalize("server");
    const lv = useLocalize("vault");
    const lh = useLocalize("sharing");
    const lb = useLocalize("browsers");

    const { token } = useAntdToken();

    const [contextHolder, notification, closeNotifications] = useNotify();

    const [selectedEntry, setEntry] = React.useState<DataEntry | null>(null);
    const [editEntry, setEditEntry] = React.useState<DataEntry | null>(null);
    const [entryEditVisible, setEntryEditVisible] = React.useState(false);
    const [filePreferencesVisible, setFilePreferencesVisible] = React.useState(false);

    const [entryEditMode, setEntryEditMode] = React.useState<ModifyType>(ModifyType.New);
    const [dialogVisible, setDialogVisible] = React.useState(false);
    const [preferencesVisible, setPreferencesVisible] = React.useState(false);
    const [aboutVisible, setAboutVisible] = React.useState(false);
    const [serverVisible, setServerVisible] = React.useState(false);
    const [browsersVisible, setBrowsersVisible] = React.useState(false);
    // Grows each time the view is locked, also if it already was, so that a half-typed password is erased.
    const [lockCount, setLockCount] = React.useState(0);
    const [timeOut, setTimeOut] = React.useState(10);
    const [passwordFailedCount, setPasswordFailedCount] = React.useState(0);
    const [searchTextBoxValue, setSearchTextBoxValue] = React.useState<SearchTextBoxValue>(searchBoxValueEmpty);
    const [expandedKeys, setExpandedKeys] = React.useState<Array<string>>([]);
    const [lastAddedDeletedId, setLastAddedDeletedId] = React.useState(0);
    const [previewDarkMode, setPreviewDarkMode] = React.useState<boolean | null>(null);
    const [listHeight, setListHeight] = React.useState<number | undefined>();

    // The popups for the vault on the server.
    const [saving, setSaving] = React.useState(false);
    const [directoryVisible, setDirectoryVisible] = React.useState(false);
    const [editDirectory, setEditDirectory] = React.useState<DataEntry>();
    const [sharedDirectoryId, setSharedDirectoryId] = React.useState<number>();
    const [groupsVisible, setGroupsVisible] = React.useState(false);
    const [conflictEntry, setConflictEntry] = React.useState<DataEntry>();
    const [oldEntriesVisible, setOldEntriesVisible] = React.useState(false);
    const [historyEntry, setHistoryEntry] = React.useState<DataEntry>();
    const [vaultFileMode, setVaultFileMode] = React.useState<FileQueryMode>();
    const [importedFile, setImportedFile] = React.useState<{ fileName: string; format?: string; leftOut?: string[] }>();
    const [importResult, setImportResult] = React.useState<ImportResult>();

    // Whether to show the fields without a value. This is only about the view, so it is not saved with the vault.
    const [showEmptyFields, setShowEmptyFields] = React.useState(
        () => localStorage.getItem(emptyFieldsKey) !== "hidden"
    );
    const onShowEmptyFieldsChanged = React.useCallback((value: boolean) => {
        setShowEmptyFields(value);
        localStorage.setItem(emptyFieldsKey, value ? "shown" : "hidden");
    }, []);

    const { setTheme, updateBackround } = useAntdTheme();
    const [settings, settingsLoaded, updateSettings, reloadSettings] = useSettings();

    const expandedKeysRef = React.useRef<Array<string>>([]);

    // Displays an error of the server.
    const notifyServerError = React.useCallback(
        (error: unknown) => {
            const serverError = toServerError(error);
            // The view has already told if the session was lost.
            if (!["session_ended", "signed_out", "locked"].includes(serverError.code)) {
                const unknown = ls("error_unknown", undefined, serverError, false);
                notification("error", ls(`error_${serverError.code}`, unknown), 8);
            }
        },
        [ls, notification]
    );

    // The session has ended. Hide everything that was in the vault and let the user sign in again.
    const onSessionLost = React.useCallback(
        (error: ServerError) => {
            if (error.code === "session_ended") {
                notification("warning", ls("error_session_ended"), 8);
                setServerVisible(true);
            }
        },
        [ls, notification]
    );

    // The vault on the server. It is open when the user has signed in.
    const vault = useVault(onSessionLost);
    const { isOpen, dataSource, options: fileOptions } = vault;

    // The browser extension has done something.
    const [hasBrowserLogin, setHasBrowserLogin] = React.useState(false);
    const [hasBrowserPasskey, setHasBrowserPasskey] = React.useState(false);
    // The passkey in the editor. The page waits until it has been saved.
    const editedPasskeyRef = React.useRef<string>(undefined);
    const [waitedPasskey, setWaitedPasskey] = React.useState<WaitedPasskey>();
    const onBrowserEvent = React.useCallback(
        (event: BrowserEvent) => {
            if (event.type === "given") {
                const { browser, site, what } = event;
                notification("info", lb(`${what}Given`, undefined, { browser, site }, false), 8);
            } else if (event.type === "saved") {
                setHasBrowserLogin(true);
            } else if (event.type === "passkey") {
                setHasBrowserPasskey(true);
            }
        },
        [lb, notification]
    );
    const { status: browserStatus, change: changeBrowsers } = useBrowsers(onBrowserEvent);
    const hasBrowsers = browserStatus?.isAvailable === true;

    // Someone waits until the user accepts their browser.
    const waitingBrowsers = browserStatus?.waiting.length ?? 0;
    React.useEffect(() => {
        if (waitingBrowsers > 0 && isOpen) {
            setBrowsersVisible(true);
        }
    }, [isOpen, waitingBrowsers]);

    // The entry can change or disappear when the vault is synchronized.
    const entry = React.useMemo(
        () => dataSource.find(f => f.id === selectedEntry?.id) ?? null,
        [dataSource, selectedEntry]
    );

    // Reset clipboard functionality.
    const [clipboardValue, resetClipboard] = useCaptureClipboardCopy();

    // Clear the clipboard when the 15 seconds has elapsed.
    const clearClipboard = React.useCallback(() => {
        void invoke("clear_clipboard", { currentSupposedValue: clipboardValue }).then(() => {
            resetClipboard();
        });
    }, [clipboardValue, resetClipboard]);

    // Have the useTimeout hook raise a callback if the 15 seconds has elapsed to clear the clipboard.
    const [clipboardTimeOut, resetClipboardTimeOut] = useTimeout(15, clearClipboard, TimeInterval.Seconds);

    // The clipboard value changed. Reset the useTimeout hook and set it enabled or disabled
    // based on the clipboard value.
    React.useEffect(() => {
        resetClipboardTimeOut();
        clipboardTimeOut(clipboardValue !== "");
    }, [clipboardTimeOut, clipboardValue, resetClipboardTimeOut]);

    // Closes the popups that display something from the vault.
    const closeVaultPopups = React.useCallback(() => {
        setDirectoryVisible(false);
        setSharedDirectoryId(undefined);
        setGroupsVisible(false);
        setConflictEntry(undefined);
        setOldEntriesVisible(false);
        setHistoryEntry(undefined);
        setVaultFileMode(undefined);
        setImportedFile(undefined);
        setImportResult(undefined);
    }, []);

    // A call back to lock the main window and close the popups if any.
    const lockView = React.useCallback(() => {
        setLockCount(count => count + 1);
        // Hide the entry editor to hide sensitive data.
        setEditEntry(null);
        setEntryEditVisible(false);
        setEntry(null);

        // Reset the search box.
        setSearchTextBoxValue(searchBoxValueEmpty);

        // Hide the dialogs.
        setDialogVisible(false);
        setAboutVisible(false);
        setPreferencesVisible(false);
        setServerVisible(false);
        setBrowsersVisible(false);
        setFilePreferencesVisible(false);
        closeVaultPopups();
        closeNotifications();

        // Erase the keys of the server account from the memory. The master password is needed to continue.
        vault.lock();

        // Collapse the tree. Nothing of the vault is kept while it is locked. Locking again must not forget what was open.
        if (!vault.isLocked) {
            expandedKeysRef.current = expandedKeys;
            setExpandedKeys([]);
        }
    }, [closeNotifications, closeVaultPopups, expandedKeys, vault.isLocked, vault.lock]);

    // The system was locked or is going to sleep. The backend has already erased the keys.
    const lockViewRef = React.useRef(lockView);
    React.useEffect(() => {
        lockViewRef.current = lockView;
    }, [lockView]);
    React.useEffect(() => {
        const unlisten = listen("system-locked", () => lockViewRef.current());
        return () => void unlisten.then(stop => stop());
    }, []);

    // A callback to lock the view after a time interval has elapsed.
    const onViewLockTimeout = React.useCallback(() => {
        lockView();
    }, [lockView]);

    const [setTimeoutEnabled, resetTimeOut] = useTimeout(timeOut, onViewLockTimeout, TimeInterval.Minutes);

    // Resetting the time out also enables it, so it must not be done when the user has turned it off.
    const onUserInteraction = React.useCallback(() => {
        if (timeOut > 0) {
            resetTimeOut();
        }
    }, [resetTimeOut, timeOut]);

    React.useEffect(() => {
        if (settings && setTheme) {
            void setLocale(settings.locale);
            setTheme(settings.dark_mode ? "dark" : "light");
            setTimeOut(settings.lock_timeout);
            setTimeoutEnabled(settings.lock_timeout > 0);
        }
    }, [setTheme, setTimeoutEnabled, settings]);

    // Earlier versions kept the password of the open file in the local storage. Erase what an update may have left there.
    React.useEffect(() => {
        for (const key of Object.keys(localStorage).filter(f => f.startsWith("@secure."))) {
            localStorage.removeItem(key);
        }
    }, []);

    const exitApp = React.useCallback(() => {
        void exit(0);
    }, []);

    // Nothing of the vault stays in the view when it is closed.
    React.useEffect(() => {
        if (isOpen) {
            return () => {
                setEntry(null);
                closeVaultPopups();
                setEntryEditVisible(false);
                setEditEntry(null);
                setDialogVisible(false);
                setFilePreferencesVisible(false);
                setSaving(false);
                setListHeight(undefined);
            };
        }
    }, [closeVaultPopups, isOpen]);

    // Start with signing in, as there is nothing else to show.
    const isStartedRef = React.useRef(false);
    React.useEffect(() => {
        if (vault.status && !isStartedRef.current) {
            isStartedRef.current = true;
            setServerVisible(vault.status.state === "signedOut");
        }
    }, [vault.status]);

    // Enable the time out hook if the view was unlocked.
    React.useEffect(() => {
        if (settings && !vault.isLocked) {
            setTimeoutEnabled(settings.lock_timeout > 0);
        }
    }, [setTimeoutEnabled, vault.isLocked, settings]);

    const saveWindow = React.useCallback(async () => {
        if (settings?.save_window_state === true) {
            await saveWindowState(StateFlags.ALL);
        }
    }, [settings?.save_window_state]);

    // Use an effect to listen the Tauri application close request.
    React.useEffect(() => {
        const unlisten = appWindow.onCloseRequested(saveWindow);

        // Stop the event listening.
        return () => {
            void unlisten.then(f => f());
        };
    }, [saveWindow]);

    // Selects an item of the vault both in the list and for the actions. Only the identifier matters here.
    const selectVaultItem = React.useCallback((id: number) => {
        setEntry({ id, name: "", parentId: -1 });
        setLastAddedDeletedId(id);
    }, []);

    // Saves an entry to the server. The editor stays open if that fails, so nothing typed is lost.
    const saveVaultEntry = React.useCallback(
        async (entry: DataEntry) => {
            setSaving(true);
            const passkeyId = editedPasskeyRef.current;
            // The user may have removed it in the editor
            const hasPasskey = getPasskeys(entry).some(({ id }) => id === passkeyId);
            const onSaved = async () => {
                editedPasskeyRef.current = undefined;
                if (passkeyId && !(await browserCommands.answerPasskey(passkeyId, hasPasskey)) && hasPasskey) {
                    notification("warning", lb("passkeyNotReceived"), 15);
                }
            };
            try {
                if (passkeyId && hasPasskey && !(await browserCommands.isPasskeyWaited(passkeyId))) {
                    notification("warning", lb("passkeyNotWaited"), 15);
                    setEntryEditVisible(false);
                    return;
                }
                const id = await vault.saveEntry(entry);
                await onSaved();
                selectVaultItem(id);
                setEntryEditVisible(false);
                setEditEntry(null);
            } catch (error) {
                const { code } = toServerError(error);
                if (code === "revision_conflict") {
                    // Let the user decide with the latest version of the other device already known.
                    await vault.refresh().catch(() => undefined);
                    setConflictEntry(entry);
                } else {
                    notifyServerError(error);
                    if (code === "saved_not_synchronized") {
                        await onSaved();
                        setEntryEditVisible(false);
                        setEditEntry(null);
                    }
                }
            } finally {
                setSaving(false);
            }
        },
        [lb, notification, notifyServerError, selectVaultItem, vault.refresh, vault.saveEntry]
    );

    // The user decided what to do when an entry was changed on two devices.
    const onConflictClose = React.useCallback(
        (result: DialogResult) => {
            setConflictEntry(undefined);
            if (result === DialogResult.Yes && conflictEntry) {
                void saveVaultEntry(vault.rebaseEntry(conflictEntry));
            }
        },
        [conflictEntry, saveVaultEntry, vault.rebaseEntry]
    );

    // The name for a new or renamed directory was given.
    const onDirectoryClose = React.useCallback(
        async (name?: string, isShared?: boolean) => {
            if (name !== undefined) {
                setSaving(true);
                try {
                    if (name !== editDirectory?.name) {
                        const id = await vault.saveDirectory(name, editDirectory, { isShared });
                        selectVaultItem(id);
                        if (isShared && !editDirectory) {
                            setSharedDirectoryId(id);
                        }
                    }
                } catch (error) {
                    notifyServerError(error);
                    if (toServerError(error).code === "revision_conflict") {
                        await vault.refresh().catch(() => undefined);
                    }
                } finally {
                    setSaving(false);
                }
            }
            setDirectoryVisible(false);
        },
        [editDirectory, notifyServerError, selectVaultItem, vault.refresh, vault.saveDirectory]
    );

    // Saves an earlier version or a deleted entry as the latest one. The popup displays the errors.
    const onRestoreEntry = React.useCallback(
        async (oldEntry: OpenedEntry) => {
            selectVaultItem(await vault.restoreEntry(oldEntry));
            setOldEntriesVisible(false);
            notification("success", lv("restored"), 5);
        },
        [lv, notification, selectVaultItem, vault.restoreEntry]
    );

    const onOldEntriesClose = React.useCallback(() => setOldEntriesVisible(false), []);

    // Reads a file to import, and tells if it can't be read.
    const readImportedFile = React.useCallback(
        async (fileName: string, password: string) => {
            try {
                if (isExportFile(fileName)) {
                    const { entries, format, leftOut } = await loadExportFile(fileName);
                    return { entries, format, leftOut, dataOptions: undefined };
                }
                const file = await loadFile(password, fileName);
                if (file.ok) {
                    return { entries: file.fileData, dataOptions: file.dataOptions };
                }
                notification("error", lm("fileOpenFail", undefined, { msg: file.errorMessage }), 5);
            } catch (error) {
                if (error instanceof ExportError) {
                    notification("error", lv(`export_${error.code}`), 12);
                } else {
                    const msg = error instanceof Error ? error.message : String(error);
                    notification("error", lm("fileOpenFail", undefined, { msg }), 5);
                }
            }
            return undefined;
        },
        [lm, lv, notification]
    );

    // Copies a file to the vault.
    const importFile = React.useCallback(
        async (fileName: string, password: string) => {
            const file = await readImportedFile(fileName, password);
            if (!file) {
                return;
            }
            setImportResult(undefined);
            setImportedFile({ fileName, format: file.format, leftOut: file.leftOut });
            try {
                setImportResult(await vault.importFile(file.entries, file.dataOptions));
            } catch (error) {
                setImportedFile(undefined);
                notifyServerError(error);
            }
        },
        [notifyServerError, readImportedFile, vault.importFile]
    );

    // Saves the vault to a file.
    const exportFile = React.useCallback(
        async (fileName: string, password: string) => {
            const { fileData, damaged } = vault.getFileData();
            const saved = await saveFile(fileData, password, fileName);
            // Make sure that the backup can be used.
            const opened = saved.ok ? await loadFile(password, fileName) : saved;
            if (!opened.ok || JSON.stringify(opened.fileData) !== JSON.stringify(fileData.entries)) {
                const message = opened.errorMessage ?? "";
                notification("error", lv("exportFailed", undefined, { message }, false), 8);
            } else if (damaged > 0) {
                notification("warning", lv("exportIncomplete", undefined, { count: damaged }), 8);
            } else {
                notification("success", lv("exportSucceeded", undefined, { file: fileName }, false), 8);
            }
        },
        [lv, notification, vault.getFileData]
    );

    // The file to import or to export to was chosen.
    const onVaultFileClose = React.useCallback(
        (userAccepted: boolean, fileName?: string, password = "") => {
            setVaultFileMode(undefined);
            if (userAccepted && fileName && (password || isExportFile(fileName))) {
                void (vaultFileMode === FileQueryMode.Open ? importFile : exportFile)(fileName, password);
            }
        },
        [exportFile, importFile, vaultFileMode]
    );

    const onImportResultClose = React.useCallback(() => setImportedFile(undefined), []);

    const onSharingClose = React.useCallback(() => setSharedDirectoryId(undefined), []);
    const onGroupsShow = React.useCallback(() => setGroupsVisible(true), []);
    const onGroupsClose = React.useCallback(() => setGroupsVisible(false), []);

    // Gets the latest changes from the server.
    const refreshVault = React.useCallback(() => {
        vault.refresh().catch(notifyServerError);
    }, [notifyServerError, vault.refresh]);

    // A menu item or a button of the vault was clicked.
    const onVaultAction = React.useCallback(
        (action: VaultActionNames) => {
            switch (action) {
                case "sync": {
                    refreshVault();
                    break;
                }
                case "import": {
                    setVaultFileMode(FileQueryMode.Open);
                    break;
                }
                case "export": {
                    setVaultFileMode(FileQueryMode.Save);
                    break;
                }
                case "add_directory": {
                    setEditDirectory(undefined);
                    setDirectoryVisible(true);
                    break;
                }
                case "sharing": {
                    setSharedDirectoryId(entry?.parentId === -1 ? entry.id : entry?.parentId);
                    break;
                }
                case "groups": {
                    setGroupsVisible(true);
                    break;
                }
                case "history": {
                    setHistoryEntry(entry ?? undefined);
                    setOldEntriesVisible(true);
                    break;
                }
                case "deleted_entries": {
                    setHistoryEntry(undefined);
                    setOldEntriesVisible(true);
                    break;
                }
            }
        },
        [entry, refreshVault]
    );

    // Opens the sign-in view after the server didn't answer.
    const signInAgain = React.useCallback(() => {
        void vault.signOut().then(() => setServerVisible(true));
    }, [vault.signOut]);

    // The entry editor popup was closed. Handle the possible changes.
    const onEditClose = React.useCallback(
        (userAccepted: boolean, entry?: DataEntry | undefined) => {
            if (userAccepted && entry) {
                void saveVaultEntry(entry);
            } else {
                setEntryEditVisible(false);
                if (editedPasskeyRef.current) {
                    void browserCommands.answerPasskey(editedPasskeyRef.current, false).catch(() => false);
                    editedPasskeyRef.current = undefined;
                }
            }
        },
        [saveVaultEntry]
    );

    // The user requested to edit a selected entry or category. Set the editor visible.
    const onEditClick = React.useCallback(() => {
        if (entry?.parentId === -1) {
            setEditDirectory(entry);
            setDirectoryVisible(true);
        } else if (entry) {
            setEditEntry({ ...entry });
            setEntryEditMode(ModifyType.Edit);
            setEntryEditVisible(true);
        }
    }, [entry]);

    // Memoize the application title.
    const title = React.useMemo(() => {
        if (isOpen) {
            const server = vault.status?.server?.replace(/^https?:\/\//, "");
            return `Password Keeper [${vault.status?.user?.userName} @ ${server}]`;
        }
        return "Password Keeper";
    }, [isOpen, vault.status]);

    // Increase the failed password count, display a warning message and close the program
    // if the failed password counter reached its predefined limit.
    const increaseUnlockFail = React.useCallback(() => {
        // If the setting is disabled, do nothing.
        if ((settings?.failed_unlock_attempts ?? 0) === 0) {
            return;
        }

        const failed = passwordFailedCount + 1;
        setPasswordFailedCount(failed);
        const lockAfter = (settings?.failed_unlock_attempts ?? 0) - failed;
        if (lockAfter > 0) {
            // Notify about the erroneous password.
            notification("warning", lm("passwordFailLockWarning", undefined, { lockAfter: lockAfter }), 5);
        } else {
            // The count exceeded, exit the software.
            exitApp();
        }
    }, [exitApp, lm, notification, passwordFailedCount, settings]);

    // The exit application menu was chosen.
    const exitClick = React.useCallback(() => {
        void saveWindow().then(exitApp);
    }, [exitApp, saveWindow]);

    // The delete item was selected either for a folder or an entry.
    const deleteClick = React.useCallback(() => {
        // Display the delete verification popup.
        setDialogVisible(true);
    }, []);

    // The preferences was selected.
    const settingsClick = React.useCallback(() => {
        // Display the preferences popup.
        setPreferencesVisible(true);
    }, []);

    // Opens the editor for a new entry in the given directory, or in one of the user's own if there is no such one.
    const editNewEntry = React.useCallback(
        async (values: Partial<DataEntry>, directoryId?: number) => {
            setEntryEditMode(ModifyType.New);
            const directories = dataSource.filter(f => f.parentId === -1 && !f.vault?.isDamaged && canWrite(f));
            const personal = directories.find(f => !f.vault?.isShared);
            let parentId = (directories.find(f => f.id === directoryId) ?? personal)?.id;
            if (parentId === undefined) {
                // There is no directory of the user's own. A shared one is used only if the user has selected it.
                try {
                    parentId = await vault.saveDirectory(lv("general"), undefined, { isGeneral: true });
                } catch (error) {
                    notifyServerError(error);
                    return false;
                }
            }
            setEditEntry({ name: "", notes: "", tags: "", ...values, id: 0, parentId });
            setEntryEditVisible(true);
            return true;
        },
        [dataSource, lv, notifyServerError, vault.saveDirectory]
    );

    // An entry was selected to be added.
    const addItem = React.useCallback(
        () => void editNewEntry({}, entry?.parentId === -1 ? entry.id : entry?.parentId),
        [editNewEntry, entry]
    );

    // Opens a login from the browser for saving. The user hasn't chosen a directory, so it can't be a shared one.
    const editBrowserLogin = React.useCallback(async () => {
        const login = await browserCommands.takeLogin().catch(() => null);
        if (!login) {
            return;
        }
        const { name, site, userName, password, entryId } = login;
        const existing = dataSource.find(f => f.parentId !== -1 && f.vault?.id === entryId);
        if (existing && canModify(existing)) {
            setEditEntry({ ...existing, password });
            setEntryEditMode(ModifyType.Edit);
            setEntryEditVisible(true);
        } else {
            await editNewEntry({ name, domain: name, userName, password, sites: [{ address: site }] });
        }
    }, [dataSource, editNewEntry]);

    // Opens a new passkey for saving, in the login of the same user or in a new one.
    const editBrowserPasskey = React.useCallback(async () => {
        const created = await browserCommands.takePasskey().catch(() => null);
        if (!created) {
            return;
        }
        const { name, site, passkey, entryId, endsAt } = created;
        // Locking the vault ends the waiting of the page, so only closing the editor must tell it
        editedPasskeyRef.current = passkey.id;
        setWaitedPasskey({ id: passkey.id, endsAt });
        const existing = dataSource.find(f => f.parentId !== -1 && f.vault?.id === entryId);
        if (existing && canModify(existing)) {
            setEditEntry(addPasskey(existing, passkey));
            setEntryEditMode(ModifyType.Edit);
            setEntryEditVisible(true);
        } else {
            const { userName } = passkey;
            const values = { name, domain: name, userName, sites: [{ address: site }] };
            if (!(await editNewEntry(addPasskey(values, passkey)))) {
                void browserCommands.answerPasskey(passkey.id, false).catch(() => false);
            }
        }
    }, [dataSource, editNewEntry]);

    // The same entry can be opened later without the page waiting for anything.
    React.useEffect(() => {
        if (!entryEditVisible) {
            setWaitedPasskey(undefined);
        }
    }, [entryEditVisible]);

    // What the user is already editing must not be lost, so the login or the passkey from the browser waits.
    React.useEffect(() => {
        if (!isOpen || entryEditVisible) {
            return;
        }
        if (hasBrowserPasskey) {
            setHasBrowserPasskey(false);
            void editBrowserPasskey();
        } else if (hasBrowserLogin) {
            setHasBrowserLogin(false);
            void editBrowserLogin();
        }
    }, [editBrowserLogin, editBrowserPasskey, entryEditVisible, hasBrowserLogin, hasBrowserPasskey, isOpen]);

    // Memoize the delete query message based on the selected entry.
    const deleteQueryMessage = React.useMemo(() => {
        const count = dataSource.filter(f => f.parentId === entry?.id).length;
        if (entry?.parentId === -1) {
            const values = { name: entry.name, count };
            return entry.vault?.isShared
                ? lh("queryDeleteShared", undefined, values, false)
                : lv("queryDeleteDirectory", undefined, values, false);
        }
        return lv("queryDeleteEntry", undefined, { entry: entry?.name }, false);
    }, [dataSource, entry, lh, lv]);

    // A callback for the ConfirmPopup after querying about deleting a selected category or entry.
    const deleteEntry = React.useCallback(
        (e: DialogResult) => {
            setDialogVisible(false);
            if (e === DialogResult.Yes && entry) {
                const deleted = entry.parentId === -1 ? vault.deleteDirectory(entry) : vault.deleteEntry(entry);
                deleted.catch(error => {
                    notifyServerError(error);
                    refreshVault();
                });
            }
        },
        [entry, notifyServerError, refreshVault, vault.deleteDirectory, vault.deleteEntry]
    );

    // Display the about popup.
    const aboutShowClick = React.useCallback(() => {
        setAboutVisible(true);
    }, []);

    // Display the server account popup.
    const serverClick = React.useCallback(() => {
        setServerVisible(true);
    }, []);

    const browsersClick = React.useCallback(() => setBrowsersVisible(true), []);
    const browsersClose = React.useCallback(() => setBrowsersVisible(false), []);

    // Close the server account popup.
    const serverClose = React.useCallback(() => {
        setServerVisible(false);
    }, []);

    // The master password of the server account was given. Count the wrong ones.
    const serverUnlock = React.useCallback(
        (succeeded: boolean) => {
            if (succeeded) {
                setPasswordFailedCount(0);
            } else {
                increaseUnlockFail();
            }
        },
        [increaseUnlockFail]
    );

    // The user signed in or unlocked the account. Display the vault, unless the popup has something important to tell.
    const serverSignedIn = React.useCallback((status: ServerStatus) => {
        if (status.user?.role !== "admin" && status.isAccountKeySaved) {
            setServerVisible(false);
        }
    }, []);

    // Close the about popup.
    const aboutClose = React.useCallback(() => {
        setAboutVisible(false);
    }, []);

    // Locks the view via user interaction.
    const lockViewClick = React.useCallback(() => {
        lockView();
    }, [lockView]);

    // Open the Help from github.io to an external browser.
    const onHelpClick = React.useCallback(() => {
        void open("https://vpksoft.github.io/PasswordKeeper/");
    }, []);

    // Handles the key down event for the document.
    const handleKeyDown = React.useCallback(
        (e: KeyboardEvent) => {
            if (e.key === "F1") {
                onHelpClick();
                e.stopPropagation();
            }
        },
        [onHelpClick]
    );

    // Add key down event listener to the document.
    React.useEffect(() => {
        document.addEventListener("keydown", handleKeyDown);

        return () => document.removeEventListener("keydown", handleKeyDown);
    }, [handleKeyDown]);

    // Opens the vault again with the master password. The view stays locked while the password is checked.
    const unlockView = React.useCallback(
        async (password: string) => {
            try {
                await vault.unlock(password);
            } catch (error) {
                notifyServerError(error);
                if (toServerError(error).code === "wrong_password") {
                    increaseUnlockFail();
                }
                return false;
            }
            setExpandedKeys(expandedKeysRef.current);
            setPasswordFailedCount(0);
            return true;
        },
        [increaseUnlockFail, notifyServerError, vault.unlock]
    );

    // Restore the window state when the settings have been loaded.
    React.useEffect(() => {
        if (settingsLoaded && settings?.save_window_state === true) {
            void restoreStateCurrent(StateFlags.ALL);
        }
    }, [settingsLoaded, settings]);

    // The options for the notes were changed.
    const fileOptionsChanged = React.useCallback(
        (userAccepted: boolean, fileOptions?: FileOptions) => {
            if (userAccepted && fileOptions) {
                vault.saveOptions(fileOptions).catch(error => {
                    notifyServerError(error);
                    refreshVault();
                });
            }
            setFilePreferencesVisible(false);
        },
        [notifyServerError, refreshVault, vault.saveOptions]
    );

    // The options for the notes were requested to be modified.
    const filePreferencesClick = React.useCallback(() => {
        setFilePreferencesVisible(true);
    }, []);

    // This effect occurs when the theme token has been changed and updates the
    // root and body element colors to match to the new theme.
    React.useEffect(() => {
        updateBackround?.(token);
    }, [token, updateBackround]);

    const toggleDarkMode = React.useCallback(
        (antdTheme: "light" | "dark") => {
            setTheme?.(antdTheme);
            setPreviewDarkMode(antdTheme === "dark");
        },
        [setTheme]
    );

    const onPreferencesClose = React.useCallback(() => {
        setPreferencesVisible(false);
        void reloadSettings().then(() => {
            setPreviewDarkMode(null);
            setTheme?.(settings?.dark_mode ? "dark" : "light");
        });
    }, [reloadSettings, setTheme, settings?.dark_mode]);

    // A hack to keep the scrollbar outlook consistent with the theme.
    const onTreeResize = React.useCallback(() => {
        setListHeight(document.querySelector<HTMLDivElement>(".App-itemsView-list")?.offsetHeight);
    }, []);

    React.useEffect(() => {
        globalThis.addEventListener("resize", onTreeResize);

        return () => globalThis.removeEventListener("resize", onTreeResize);
    }, [onTreeResize]);

    const directories = React.useMemo(() => dataSource.filter(f => f.parentId === -1), [dataSource]);
    const sharedDirectory = directories.find(f => f.id === sharedDirectoryId)?.vault?.id;
    // Someone waits until the user approves them or takes the group into use
    const waitingGroups = React.useMemo(
        () =>
            vault.data.groups
                .filter(f => f.isManager && !f.isDeleted && (!f.isInUse || f.members.some(m => m.isWaiting)))
                .map(f => f.name),
        [vault.data.groups]
    );
    const allTags = React.useMemo(() => generateTags(dataSource), [dataSource]);

    // Don't render the page if the settings have not been loaded yet.
    if (!settingsLoaded || settings === null) {
        return null;
    }

    // Render the main view.
    return (
        <>
            {contextHolder}
            <StyledTitle //
                title={title}
                onUserInteraction={onUserInteraction}
                darkMode={previewDarkMode ?? settings.dark_mode ?? false}
            />
            <StyledAppMenuToolbar //
                entry={entry ?? undefined}
                searchValue={searchTextBoxValue}
                searchValueChanged={setSearchTextBoxValue}
                editClick={onEditClick}
                addClick={addItem}
                settingsClick={settingsClick}
                serverClick={serverClick}
                browsersClick={browsersClick}
                hasBrowsers={hasBrowsers}
                exitClick={exitClick}
                deleteClick={deleteClick}
                lockViewClick={lockViewClick}
                aboutShowClick={aboutShowClick}
                onHelpClick={onHelpClick}
                filePreferencesClick={filePreferencesClick}
                isOpen={isOpen}
                readOnly={!isOpen || vault.isOffline}
                onVaultAction={onVaultAction}
                darkMode={previewDarkMode ?? settings.dark_mode ?? false}
            />
            <div //
                className={classNames(App.name, className)}
                onMouseDown={onUserInteraction}
                onMouseUp={onUserInteraction}
                onMouseMove={onUserInteraction}
                onKeyDown={onUserInteraction}
                onKeyUp={onUserInteraction}
            >
                {isOpen && (
                    <VaultNotice //
                        status={vault.status}
                        isOffline={vault.isOffline}
                        error={vault.connectionError}
                        locale={settings.locale}
                        waitingGroups={waitingGroups}
                        onShowGroups={onGroupsShow}
                        onSignIn={signInAgain}
                        onRetry={refreshVault}
                    />
                )}
                {/* The list is empty while the vault is locked, but it must stay to remember the expanded folders. */}
                {isOpen || (vault.isLocked && vault.status?.user?.role !== "admin") ? (
                    <div id="mainView" className="App-itemsView">
                        <StyledPasswordList //
                            searchValue={searchTextBoxValue}
                            dataSource={dataSource}
                            className="App-itemsView-list"
                            setEntry={setEntry}
                            expandedKeys={expandedKeys}
                            setExpandedKeys={setExpandedKeys}
                            lastAddedDeletedId={lastAddedDeletedId}
                            setLastAddedDeletedId={setLastAddedDeletedId}
                            darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                            height={listHeight}
                        />
                        <StyledEntryEditor //
                            className="App-PasswordEntryEditor"
                            entry={entry}
                            readOnly={true}
                            visible={entry?.parentId !== -1}
                            hidePasswordTimeout={10}
                            showCopyButton={true}
                            hideQrAuthPopup={true}
                            useHtmlOnNotes={fileOptions?.useHtmlOnNotes}
                            defaultUseMarkdown={fileOptions?.useMarkdownOnNotes}
                            defaultUseMonospacedFont={fileOptions?.useMonospacedFont}
                            locale={settings?.locale ?? "en"}
                            darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                            showSites={hasBrowsers}
                            showEmptyFields={showEmptyFields}
                            onShowEmptyFieldsChanged={onShowEmptyFieldsChanged}
                        />
                    </div>
                ) : (
                    <StyledStartView status={vault.status} onServerClick={serverClick} />
                )}
                <StyledEditEntryPopup //
                    entry={editEntry ?? undefined}
                    mode={entryEditMode}
                    visible={entryEditVisible}
                    onClose={onEditClose}
                    directories={directories}
                    busy={saving}
                    allTags={allTags}
                    useHtmlOnNotes={fileOptions?.useHtmlOnNotes}
                    defaultUseMarkdown={fileOptions?.useMarkdownOnNotes}
                    defaultUseMonospacedFont={fileOptions?.useMonospacedFont}
                    locale={settings?.locale ?? "en"}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                    showSites={hasBrowsers}
                    waitedPasskey={waitedPasskey}
                />
                <StyledOpenSaveFilePopup //
                    visible={vaultFileMode !== undefined}
                    onClose={onVaultFileClose}
                    mode={vaultFileMode ?? FileQueryMode.Open}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                />
                <DirectoryPopup //
                    visible={directoryVisible}
                    directory={editDirectory}
                    canShare={vault.status?.user?.role === "manager"}
                    busy={saving}
                    onClose={onDirectoryClose}
                />
                <StyledSharingPopup //
                    directoryId={sharedDirectory}
                    data={vault.data}
                    status={vault.status}
                    readOnly={vault.isOffline}
                    loadTargets={vault.loadShareTargets}
                    onSave={vault.saveAccess}
                    onRefresh={vault.refresh}
                    onClose={onSharingClose}
                />
                <StyledGroupsPopup //
                    visible={isOpen && groupsVisible}
                    data={vault.data}
                    status={vault.status}
                    readOnly={vault.isOffline}
                    loadTargets={vault.loadShareTargets}
                    onCreate={vault.createGroup}
                    onSave={vault.saveMembers}
                    onRefresh={vault.refresh}
                    onClose={onGroupsClose}
                />
                <StyledOldEntriesPopup //
                    visible={oldEntriesVisible}
                    entry={historyEntry}
                    directories={directories}
                    options={fileOptions}
                    locale={settings.locale ?? "en"}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                    showEmptyFields={showEmptyFields}
                    onShowEmptyFieldsChanged={onShowEmptyFieldsChanged}
                    load={vault.loadOldEntries}
                    toDisplayed={vault.toDisplayed}
                    onRestore={onRestoreEntry}
                    onClose={onOldEntriesClose}
                />
                <ImportResultPopup //
                    fileName={importedFile?.fileName}
                    result={importResult}
                    format={importedFile?.format}
                    leftOut={importedFile?.leftOut}
                    onClose={onImportResultClose}
                />
                <StyledConfirmPopup //
                    visible={conflictEntry !== undefined}
                    mode={PopupType.Warning}
                    message={lv("queryReplace")}
                    buttons={DialogButtons.Yes | DialogButtons.No}
                    onClose={onConflictClose}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                />
                <StyledConfirmPopup //
                    visible={dialogVisible}
                    mode={PopupType.Confirm}
                    message={deleteQueryMessage}
                    buttons={DialogButtons.Yes | DialogButtons.No}
                    onClose={deleteEntry}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                />
                {settings && (
                    <StyledPreferencesPopup //
                        visible={preferencesVisible}
                        settings={settings}
                        onClose={onPreferencesClose}
                        toggleDarkMode={toggleDarkMode}
                        updateSettings={updateSettings}
                    />
                )}
                <StyledServerPopup //
                    visible={serverVisible}
                    locale={settings.locale}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                    onClose={serverClose}
                    onStatusChange={vault.setStatus}
                    onSignedIn={serverSignedIn}
                    onUnlock={serverUnlock}
                />
                <BrowsersPopup
                    visible={browsersVisible}
                    status={browserStatus}
                    isOpen={isOpen}
                    locale={settings.locale}
                    onChange={changeBrowsers}
                    onClose={browsersClose}
                />
                <StyledAboutPopup //
                    visible={aboutVisible}
                    onClose={aboutClose}
                    textColor="white"
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                />
                {vault.isLocked && (
                    <StyledLockScreen //
                        key={lockCount}
                        darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                        onUnlock={unlockView}
                        onExit={exitClick}
                        onUserInteraction={onUserInteraction}
                    />
                )}
                <FilePreferencesPopupStyled //
                    visible={filePreferencesVisible}
                    fileOptions={fileOptions}
                    onClose={fileOptionsChanged}
                    darkMode={previewDarkMode ?? settings.dark_mode ?? false}
                />
            </div>
        </>
    );
};

const searchBoxValueEmpty: SearchTextBoxValue = { value: "", searchMode: SearchMode.Or };

const StyledApp = styled(App)`
    height: 100%;
    width: 100%;
    display: contents;    
        .AppMenu {
        overflow: hidden;
    }
    .App-itemsView {
        display: flex;
        height: 100%;
        width: 100%;
        flex-direction row;
        min-height: 0px;
    }
    .App-PasswordEntryEditor {
        width: 60%;
        margin-left: 6px;
        min-height: 0px;
        overflow-y: auto;
        // Leave room for the fields
        .EntryNotesEditor-TextArea {
            min-height: 120px;
        }
    }
    .App-itemsView-list {
        width: 40%;
        overflow: auto;
    }    
`;

export { StyledApp };
