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

import type { DataEntry } from "../types/PasswordEntry";

/** The identifier of the category for the uncategorized entries in a file. */
const generalId = -1_000;

/**
 * Tells if the user may add, change and delete entries in a directory, or change an entry.
 * @param item The directory or the entry.
 * @returns `true` if the user may; `false` if they can only read.
 */
const canWrite = (item: DataEntry) => item.vault?.permission !== "read";

/**
 * Tells if the user may change or delete an item. A shared directory can be changed only by those who manage it.
 * @param item The directory or the entry.
 * @returns `true` if the user may; otherwise `false`.
 */
const canModify = (item: DataEntry) =>
    item.parentId === -1 && item.vault?.permission ? item.vault.permission === "manage" : canWrite(item);

export { canModify, canWrite, generalId };
