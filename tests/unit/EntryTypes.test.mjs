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

// Reads the same example entries as the Rust code of the browser extension, so that both understand them alike.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { getEntryType, getFieldValue, getPasskeys, getSites, loginType } from "../../src/misc/EntryTypes.ts";

const examples = JSON.parse(
    readFileSync(new URL("../../src-tauri/test_data/browser_entries.json", import.meta.url), "utf8")
);

for (const { about, content, login } of examples) {
    // The vault itself leaves out what isn't an entry with a name
    if (typeof content.name === "string") {
        test(about, () => {
            assert.equal(getEntryType(content) === loginType, login !== null);
            if (login) {
                for (const key of ["userName", "password", "otpAuthKey"]) {
                    assert.equal(getFieldValue(content, key), login[key], key);
                }
                assert.deepEqual(
                    getSites(content).map(({ index, ...site }) => site),
                    login.sites
                );
                assert.deepEqual(
                    getPasskeys(content).map(({ index, ...passkey }) => passkey),
                    login.passkeys
                );
            }
        });
    }
}
