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
// The app saves the account keys to the Credential Manager of Windows, which all copies of the app share. The server of
// each test file has its own port, which tells the keys of the tests from those of the user.

import { execFileSync } from "node:child_process";

const findTargets = port => {
    // Without a keyring, as on the runner of GitHub, the app saves nothing on Linux
    if (process.platform !== "win32") {
        return [];
    }
    const list = execFileSync("cmdkey", ["/list"], { encoding: "latin1" });
    const pattern = new RegExp(`target=(\\S+@https://localhost:${port}\\.PasswordKeeper account key)`, "g");
    return [...list.matchAll(pattern)].map(([, target]) => target);
};

export const hasAccountKeys = port => findTargets(port).length > 0;

/** Deletes the account keys of the users of a test server. */
export const forgetAccountKeys = port => {
    for (const target of findTargets(port)) {
        // Only the name may be in quotes, not the whole parameter
        execFileSync("cmdkey", [`/delete:"${target}"`], { windowsVerbatimArguments: true });
    }
    // The program tells about its errors only in its output
    if (hasAccountKeys(port)) {
        throw new Error(`The account keys for port ${port} are still in the Credential Manager.`);
    }
};
