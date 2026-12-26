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

import type { DataEntry } from "../../types/PasswordEntry.ts";
import { readBitwarden } from "./Bitwarden.ts";
import { readTable } from "./Csv.ts";
import { readCsvFormat } from "./CsvFormats.ts";
import { ExportError, type ReadDrafts, toEntries, toObject } from "./Draft.ts";
import { type XmlNode, readKeePass } from "./KeePass.ts";
import { readOnePassword } from "./OnePassword.ts";
import { readProtonPass } from "./ProtonPass.ts";

/** A text file, or one of those in a ZIP file. */
type ExportedFile = {
    name: string;
    text: string;
};

/** The contents of the file of another password manager. */
type ExportedData = {
    /** The name of the password manager. */
    format: string;
    /** The folders and entries, like in a file of this app. */
    entries: DataEntry[];
    /** The names of the entries and files that had something that can't be imported. */
    leftOut: string[];
};

type ReadFile = ReadDrafts & { format: string };

/** The kinds of files that can be imported, other than those of this app. */
const exportExtensions = ["csv", "json", "xml", "zip", "1pux"];

/**
 * Tells by the name if a file is from another password manager. The files of this app have a password.
 * @param fileName The name of the file.
 * @returns `true` if the file is from another password manager; otherwise `false`.
 */
const isExportFile = (fileName: string) =>
    exportExtensions.some(extension => fileName.toLowerCase().endsWith(`.${extension}`));

const readJson = (text: string): ReadFile | undefined => {
    const data = toObject(JSON.parse(text));
    if (Array.isArray(data.accounts)) {
        return { format: "1Password", ...readOnePassword(data) };
    }
    if (typeof data.vaults === "object") {
        return { format: "Proton Pass", ...readProtonPass(data) };
    }
    // The encrypted file of Bitwarden has only a text instead of the items
    if (Array.isArray(data.items) || typeof data.encrypted === "boolean") {
        return { format: "Bitwarden", ...readBitwarden(data) };
    }
    return undefined;
};

const readFile = ({ text }: ExportedFile, parseXml: (text: string) => XmlNode): ReadFile | undefined => {
    const start = text.trimStart();
    try {
        // The first character tells more than the name, which can be changed
        if (start.startsWith("{") || start.startsWith("[")) {
            return readJson(text);
        }
        if (start.startsWith("<")) {
            const result = readKeePass(parseXml(text));
            return result && { format: "KeePass", ...result };
        }
        return readCsvFormat(readTable(text));
    } catch (error) {
        throw error instanceof ExportError ? error : new ExportError("damaged");
    }
};

/**
 * Reads the file of another password manager. The contents tell which one it is.
 * @param files The file, or the files in it.
 * @param parseXml Parses an XML file.
 * @returns The contents.
 * @throws {ExportError} The file can't be imported.
 */
const readExport = (files: ExportedFile[], parseXml: (text: string) => XmlNode): ExportedData => {
    const results = files.map(file => ({ file, result: readFile(file, parseXml) }));
    const known = results.flatMap(({ result }) => result ?? []);
    if (known.length === 0) {
        throw new ExportError("unknown");
    }
    const drafts = known.flatMap(result => result.drafts);
    if (drafts.length === 0) {
        throw new ExportError("empty");
    }
    const entries = toEntries(drafts);
    // The folders are before the entries
    const names = entries.filter(({ parentId }) => parentId !== -1).map(({ name }) => name);
    return {
        format: known[0].format,
        entries,
        leftOut: [
            ...names.filter((_, i) => drafts[i].isIncomplete),
            ...results.filter(({ result }) => !result).map(({ file }) => file.name),
        ],
    };
};

export { exportExtensions, isExportFile, readExport };
export type { ExportedData, ExportedFile };
