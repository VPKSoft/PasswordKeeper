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

/**
 * The file data, entries, metadata and file global options.
 */
type FileData = {
    /** The password entries and categories. */
    entries: DataEntry[];
    /** The metadata information, e.g. The tags used for the entries in the file. */
    metaData?: GeneralEntry<string>[];
    /** Global file options. */
    dataOptions?: FileOptions;
    /** The version of the file. */
    version: number;
};

/**
 * CSS font properties.
 */
type CssFont = {
    /** The `font-size` CSS property value. */
    fontSize?: string;
    /** The `font-family` CSS property value. */
    fontFamily?: string;
    /** The `font-weight` CSS property value. */
    fontWeight?: string;
    /** The `font-style` CSS property value. */
    FontStyle: "normal" | "italic" | "oblique" | "initial" | "inherit";
};

/**
 * An entry or a directory of the vault on the server.
 */
type VaultItem = {
    /** The identifier on the server. */
    id: string;
    /** The version of the item, which grows each time it is saved. */
    revision: number;
    /** A value indicating whether the item could not be opened. */
    isDamaged: boolean;
    /** A value indicating whether the item is in a shared directory, or is one. */
    isShared?: boolean;
    /** A value indicating whether the directory can't be opened yet, as nobody has given the key. */
    isWaiting?: boolean;
    /** What the user can do in the directory. */
    permission?: "read" | "write" | "manage";
};

/**
 * A field that the user has added to an entry.
 */
type CustomField = {
    /** An identifier that is unique in the entry. */
    id: number;
    /** The name given by the user. */
    name: string;
    /** The value of the field. */
    value: string;
    /** A value indicating whether the value is hidden until the user wants to see it. */
    isSecret?: boolean;
    /** A value indicating whether the value can have many lines. */
    isMultiline?: boolean;
};

/**
 * A site where the browser extension can fill in a login.
 */
type Site = {
    /** What the user has typed, e.g. `example.com`. An unencrypted site begins with `http://`. */
    address: string;
    /** A value indicating whether the login can also be used on the subdomains of the site. */
    includesSubdomains?: boolean;
};

/**
 * A passkey of a login. The binary values are in Base64 for addresses, without padding.
 */
type Passkey = {
    /** The identifier that the site knows the passkey by. */
    id: string;
    /** The site that the passkey is for, e.g. `example.com`. */
    rpId: string;
    /** The identifier that the site has given to the user. */
    userId: string;
    userName: string;
    /** In the format PKCS #8. Never displayed. */
    privateKey: string;
    /** When the passkey was created, in milliseconds since 1970. */
    createdAt: number;
};

/**
 * The entry / category data format for the program.
 */
type DataEntry = {
    /** The name of the entry or a category. */
    name: string;
    /** The optional domain for the login credentials. */
    domain?: string | undefined;
    /** The host address where the login information is to be used. */
    address?: string | undefined;
    /** The user name for the credentials. */
    userName?: string | undefined;
    /** The password for the login credentials. */
    password?: string | undefined;
    /** Additional notes for the login information. */
    notes?: string | undefined;
    /** An unique identifier for an entry or a category. */
    id: number;
    /** In case of an entry the parent category for the entry. Otherwise -1. */
    parentId: number;
    /** The key <--> URL for OTP authentication. */
    otpAuthKey?: string;
    /** The tags assigned for the item. These are separated with the `|` character. */
    tags?: string;
    /** A value indicating whether to use markdown for the {@link DataEntry.notes} rendering. */
    useMarkdown?: boolean;
    /** A value indicating whether to use monospaced font for the {@link DataEntry.notes} rendering. */
    useMonospacedFont?: boolean;
    /** What the entry is for, e.g. `card`. A login has no type. A newer version of the app may have saved an unknown one. */
    type?: string;
    /** The values of the fields that only some types have, by the keys in `EntryTypes.ts`. */
    typeFields?: Record<string, string>;
    /** The fields added by the user. */
    customFields?: CustomField[];
    /** The sites of a login. Unlike the domain, which can be any text, these decide where a browser gets it. */
    sites?: Site[];
    /** The passkeys of a login. The browser extension signs in with them on their own sites. */
    passkeys?: Passkey[];
    /** What the vault on the server knows of the item. This is never saved with the item. */
    vault?: VaultItem;
};

/**
 * An additional generic metadata to save along the password items.
 */
type GeneralEntry<T> = {
    /** The type of the metadata. */
    type: "tags";
    /** The values in the metadata. */
    values: Array<T>;
};

/**
 * File-level options for some entry styling, etc.
 */
type FileOptions = {
    /** A value indicating whether to use markdown by default on entry editing and rendering. */
    useMarkdownOnNotes?: boolean;
    /** An optional CSS style for the notes. Not used, but the files of earlier versions may have it. */
    notesFont?: CssFont;
    /** A value indicating whether to use monospaced font by default on entry editing and rendering. */
    useMonospacedFont?: boolean;
    /** A value indicating whether to use HTML on entry editing and rendering. */
    useHtmlOnNotes?: boolean;
};

/**
 * A type guard for the {@link DataEntry} type.
 * @param value Either {@link DataEntry} or {@link GeneralEntry} type to check if the parameter is of type of {@link DataEntry}.
 * @returns `true` if the specified parameter type was {@link DataEntry}; otherwise false.
 */
const isDataEntry = (value: DataEntry | GeneralEntry<unknown>): value is DataEntry => {
    return (value as DataEntry).id !== undefined;
};

export { isDataEntry };
export type { CustomField, DataEntry, GeneralEntry, FileData, FileOptions, Passkey, Site };
