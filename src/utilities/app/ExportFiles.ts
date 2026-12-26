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
import type { XmlNode } from "../importers/KeePass";
import { type ExportedData, type ExportedFile, readExport } from "../importers/ReadExport";

/** The result of the command `load_export_file`. */
type LoadedFiles = {
    /** The file, or the files in it. */
    files: ExportedFile[];
    /** A message if the file could not be read; otherwise empty. */
    error: string;
};

const toXmlNode = (element: Element): XmlNode => ({
    name: element.tagName,
    attributes: Object.fromEntries([...element.attributes].map(({ name, value }) => [name, value])),
    children: [...element.children].map(toXmlNode),
    text: element.textContent ?? "",
});

const parseXml = (text: string): XmlNode => {
    const document = new DOMParser().parseFromString(text, "application/xml");
    // The parser gives a document that describes the error instead of throwing one
    if (document.querySelector("parsererror")) {
        throw new SyntaxError("The file is not XML");
    }
    return toXmlNode(document.documentElement);
};

/**
 * Loads the file of another password manager.
 * @param fileName The name of the file.
 * @returns The contents.
 * @throws {ExportError} The file can't be imported.
 */
const loadExportFile = async (fileName: string): Promise<ExportedData> => {
    const { files, error } = await invoke<LoadedFiles>("load_export_file", { fileName });
    if (error) {
        throw new Error(error);
    }
    return readExport(files, parseXml);
};

export { loadExportFile };
