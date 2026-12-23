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

import { generalId } from "../../misc/DataUtils";
import { hasSecret } from "../../misc/EntryTypes";
import type { DataEntry, FileData, FileOptions } from "../../types/PasswordEntry";
import { generateTags, unCategorized } from "./Files";
import type {
    EntryToSave,
    KnownUser,
    OpenedDirectory,
    OpenedEntry,
    OpenedGroup,
    Permission,
    VaultContents,
} from "./Server";

/** The largest content of an entry in bytes. The server doesn't accept more than 1 MiB with the padding. */
const maxContentLength = 1024 * 1024 - 4;

/** What the app keeps in a directory. */
type DirectoryProperties = {
    /** The name of the directory. */
    name: string;
    /** A value indicating whether this is the directory for entries that belong nowhere else. */
    isGeneral?: boolean;
};

/** The opened vault. */
type VaultData = {
    directories: OpenedDirectory[];
    /** The entries by their identifiers. */
    entries: ReadonlyMap<string, OpenedEntry>;
    groups: OpenedGroup[];
    users: KnownUser[];
};

const emptyVault: VaultData = { directories: [], entries: new Map(), groups: [], users: [] };

/** The names to display for the items that can't be opened. */
type PlaceholderNames = {
    /** The data has been damaged. */
    damaged: string;
    /** Nobody has given the key of the directory yet. */
    waiting: string;
};

/** What to do to import a file. */
type ImportPlan = {
    /** The directories to use. Those without an identifier must be created. */
    directories: (DirectoryProperties & { id?: string; contents: string[] })[];
    /** The number of the entries that are already in the vault. */
    existing: number;
    /** The names of the entries that are too large. */
    tooLarge: string[];
};

/** The result of importing a file. */
type ImportResult = {
    /** The number of the entries that were saved. */
    saved: number;
    /** The number of the entries that already were in the vault. */
    existing: number;
    /** The names of the entries that are too large. */
    tooLarge: string[];
    /** The names of the entries that were not the same when read back from the server. */
    different: string[];
};

/**
 * Applies changes from the server.
 * @param data The vault before the changes.
 * @param changes The changes.
 * @returns The vault after the changes.
 */
const applyChanges = (data: VaultData, changes: VaultContents): VaultData => {
    const entries = new Map(data.entries);
    for (const id of changes.removed) {
        entries.delete(id);
    }
    for (const entry of changes.entries) {
        entries.set(entry.id, entry);
    }
    return { directories: changes.directories, entries, groups: changes.groups, users: changes.users };
};

/**
 * Parses JSON that should contain an object.
 * @param json The JSON, or `null` if the data could not be opened.
 * @returns The object, or `undefined` if there is none.
 */
const parseObject = <T extends object>(json: string | null): T | undefined => {
    try {
        const value = JSON.parse(json ?? "null");
        return typeof value === "object" && value !== null && !Array.isArray(value) ? value : undefined;
    } catch {
        return undefined;
    }
};

const directoryProperties = (directory: OpenedDirectory) => {
    const properties = parseObject<DirectoryProperties>(directory.properties);
    return typeof properties?.name === "string" ? properties : undefined;
};

/**
 * Gets what the user can do in a directory.
 * @param directory The directory.
 * @returns The permission. Without a proof of a better one, the user can only read.
 */
const directoryPermission = (directory: OpenedDirectory): Permission =>
    directory.isShared ? (directory.access?.permission ?? "read") : "manage";

/**
 * Converts an entry of the vault for displaying and editing.
 * @param entry The entry.
 * @param id The identifier used in the user interface.
 * @param parentId The identifier of the directory in the user interface.
 * @param damagedName The name to display if the entry could not be opened.
 * @param directory The directory of the entry.
 * @returns The converted entry.
 */
const toDataEntry = (
    entry: OpenedEntry,
    id: number,
    parentId: number,
    damagedName: string,
    directory?: OpenedDirectory
): DataEntry => {
    const content = parseObject<DataEntry>(entry.content);
    const isDamaged = typeof content?.name !== "string";
    return {
        ...(isDamaged ? { name: damagedName } : content),
        id,
        parentId,
        vault: {
            id: entry.id,
            revision: entry.revision,
            isDamaged,
            ...(directory && { isShared: directory.isShared, permission: directoryPermission(directory) }),
        },
    };
};

/**
 * Converts the vault to a list of categories and entries like those of a file.
 * @param data The vault.
 * @param getId Gets an identifier for the user interface. It must stay the same for the same item.
 * @param names The names to display for items that could not be opened.
 * @returns The list.
 */
const toDataSource = (data: VaultData, getId: (id: string) => number, names: PlaceholderNames): DataEntry[] => {
    const directories = new Map(data.directories.map(directory => [directory.id, directory]));
    return [
        ...data.directories.map(directory => {
            const properties = directoryProperties(directory);
            return {
                name: properties?.name ?? (directory.isWaitingForKey ? names.waiting : names.damaged),
                id: getId(directory.id),
                parentId: -1,
                vault: {
                    id: directory.id,
                    revision: directory.revision,
                    isDamaged: !properties,
                    isShared: directory.isShared,
                    isWaiting: directory.isWaitingForKey,
                    permission: directoryPermission(directory),
                },
            };
        }),
        ...[...data.entries.values()].map(entry =>
            toDataEntry(
                entry,
                getId(entry.id),
                getId(entry.directoryId),
                names.damaged,
                directories.get(entry.directoryId)
            )
        ),
    ];
};

/**
 * Finds the passwords and other secrets that someone may still know after losing the access to directories.
 * @param data The vault.
 * @param directoryIds The identifiers of the directories.
 * @returns The names of the entries with a secret.
 */
const getKnownPasswords = (data: VaultData, directoryIds: string[]) =>
    [...data.entries.values()]
        .filter(entry => directoryIds.includes(entry.directoryId))
        .map(entry => parseObject<DataEntry>(entry.content))
        .filter(entry => entry !== undefined && hasSecret(entry))
        .map(entry => entry?.name ?? "")
        .sort((a, b) => a.localeCompare(b));

/**
 * Converts an entry to the content that is encrypted.
 * @param entry The entry.
 * @returns The content as JSON.
 */
const toContent = ({ id: _id, parentId: _parentId, vault: _vault, ...content }: DataEntry) => JSON.stringify(content);

/**
 * Makes contents comparable, as the order of the values can vary.
 * @param content The content as JSON.
 * @returns The content with the values sorted.
 */
const normalize = (content: string) => {
    const values = parseObject<Record<string, unknown>>(content);
    return values ? JSON.stringify(Object.entries(values).sort(([a], [b]) => (a < b ? -1 : 1))) : content;
};

/**
 * Finds an item equal to each of the contents in the entries of a directory. An entry is used only once.
 * @param contents The contents to find.
 * @param data The vault.
 * @param directoryId The identifier of the directory.
 * @returns The contents without an equal entry.
 */
const findMissing = (contents: string[], data: VaultData, directoryId: string) => {
    const counts = new Map<string, number>();
    for (const entry of data.entries.values()) {
        if (entry.directoryId === directoryId && entry.content !== null) {
            const key = normalize(entry.content);
            counts.set(key, (counts.get(key) ?? 0) + 1);
        }
    }
    return contents.filter(content => {
        const key = normalize(content);
        const count = counts.get(key) ?? 0;
        counts.set(key, count - 1);
        return count <= 0;
    });
};

const nameOf = (content: string) => parseObject<DataEntry>(content)?.name ?? "";

/**
 * Finds out what must be saved to import a file. Entries that are already there are left out, so an import that failed
 * can be run again.
 * @param entries The categories and entries of the file.
 * @param data The vault.
 * @param generalName The name for the directory of the entries without a category.
 * @returns The plan.
 */
const planImport = (entries: DataEntry[], data: VaultData, generalName: string): ImportPlan => {
    const plan: ImportPlan = { directories: [], existing: 0, tooLarge: [] };
    // Nothing of a file may end up in a directory that others can see
    const known = data.directories
        .filter(directory => !directory.isShared)
        .map(directory => ({ id: directory.id, properties: directoryProperties(directory) }));

    const getDirectory = (name: string, isGeneral: boolean) => {
        const isSame = (item?: DirectoryProperties) =>
            isGeneral ? item?.isGeneral === true : item?.name === name && !item.isGeneral;
        let directory = plan.directories.find(isSame);
        if (!directory) {
            const id = known.find(item => isSame(item.properties))?.id;
            directory = { name, ...(isGeneral && { isGeneral }), id, contents: [] };
            plan.directories.push(directory);
        }
        return directory;
    };

    // The categories without entries too, but the general one only when it is needed
    const categories = new Map(entries.filter(f => f.parentId === -1).map(f => [f.id, f.name]));
    for (const [id, name] of categories) {
        if (id !== generalId && name !== unCategorized) {
            getDirectory(name, false);
        }
    }
    for (const entry of entries.filter(f => f.parentId !== -1)) {
        const category = entry.parentId === generalId ? undefined : categories.get(entry.parentId);
        const isGeneral = category === undefined || category === unCategorized;
        const content = toContent(entry);
        if (new TextEncoder().encode(content).length > maxContentLength) {
            plan.tooLarge.push(entry.name);
        } else {
            getDirectory(isGeneral ? generalName : category, isGeneral).contents.push(content);
        }
    }
    return plan;
};

/**
 * Leaves out what the vault already has.
 * @param plan The plan. It is not changed.
 * @param data The vault.
 * @returns The entries to save for the directories, which must all have an identifier.
 */
const getEntriesToImport = (plan: ImportPlan, data: VaultData): EntryToSave[] =>
    plan.directories.flatMap(({ id = "", contents }) =>
        findMissing(contents, data, id).map(content => ({ directoryId: id, revision: 0, content }))
    );

/**
 * Compares the vault with the file after importing.
 * @param plan The plan with the identifiers of the directories.
 * @param data The vault as read back from the server.
 * @returns The names of the entries that are missing or different.
 */
const compareImported = (plan: ImportPlan, data: VaultData) => {
    return plan.directories.flatMap(({ id = "", name, isGeneral, contents }) => {
        const directory = data.directories.find(item => item.id === id);
        const properties = directory && directoryProperties(directory);
        const isSame = isGeneral ? properties?.isGeneral === true : properties?.name === name;
        // A directory that is missing makes also the empty categories count
        return isSame ? findMissing(contents, data, id).map(nameOf) : [name, ...contents.map(nameOf)];
    });
};

/**
 * Converts the vault to the format of a file.
 * @param data The vault.
 * @param dataOptions The options for the notes.
 * @returns The data for the file and the number of the items that could not be opened and are missing from it.
 */
const toFileData = (data: VaultData, dataOptions?: FileOptions): { fileData: FileData; damaged: number } => {
    const generalDirectoryId = data.directories.find(item => directoryProperties(item)?.isGeneral)?.id;
    const ids = new Map<string, number>(generalDirectoryId ? [[generalDirectoryId, generalId]] : []);
    let nextId = 1;
    const getId = (id: string) => {
        const known = ids.get(id);
        if (known !== undefined) {
            return known;
        }
        ids.set(id, nextId);
        return nextId++;
    };
    const items = toDataSource(data, getId, { damaged: "", waiting: "" });
    // The entries of a directory that could not be opened can still be saved
    const damagedDirectories = new Set(items.filter(f => f.parentId === -1 && f.vault?.isDamaged).map(f => f.id));
    const entries: DataEntry[] = items
        .filter(f => !f.vault?.isDamaged && f.id !== generalId)
        .map(({ vault: _vault, ...entry }) =>
            damagedDirectories.has(entry.parentId) ? { ...entry, parentId: generalId } : entry
        );
    entries.push({ name: unCategorized, id: generalId, parentId: -1 });
    return {
        fileData: {
            entries,
            metaData: [{ type: "tags", values: generateTags(entries) }],
            dataOptions,
            version: 1,
        },
        damaged: items.filter(f => f.vault?.isDamaged).length,
    };
};

export {
    applyChanges,
    compareImported,
    directoryProperties,
    directoryPermission,
    emptyVault,
    getEntriesToImport,
    getKnownPasswords,
    parseObject,
    planImport,
    toContent,
    toDataEntry,
    toDataSource,
    toFileData,
};
export type { DirectoryProperties, ImportPlan, ImportResult, PlaceholderNames, VaultData };
