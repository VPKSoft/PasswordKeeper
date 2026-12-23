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
// Where everything is. Nothing here may depend on the computer.

import { mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The root folder of the repository. */
export const root = fileURLToPath(new URL("../../..", import.meta.url));

/** The Tauri settings of the test copy. Its own identifier keeps it away from the data of the real app. */
export const appConfig = join(root, "tests", "app", "tauri.conf.json");

/** The files the tests write, such as the screenshots of failures. Not in Git. */
export const outputFolder = join(root, "tests", "app", ".output");
mkdirSync(outputFolder, { recursive: true });

/** Where the build leaves the app, and the copy of it that the tests use. */
export const builtApp = join(root, "src-tauri", "target", "debug", "password_keeper.exe");
export const testApp = join(outputFolder, "PasswordKeeperAppTests.exe");

/** The browser extension that connects only to the test copy of the app, and the name it uses for that. */
export const testExtension = join(outputFolder, "extension");
export const browserHostName = "io.github.vpksoft.passwordkeeperapptests";

export const serverProject = join(root, "server", "src", "PasswordKeeper.Server");
export const serverProgram = join(serverProject, "bin", "Debug", "net10.0", "PasswordKeeper.Server.dll");
export const serverTests = join(root, "server", "tests", "PasswordKeeper.Server.Tests");

/** Gets the name for a file that a test writes, and deletes an old one. */
export const outputFile = name => {
    const file = join(outputFolder, name);
    rmSync(file, { force: true });
    return file;
};
