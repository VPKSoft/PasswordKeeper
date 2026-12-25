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
// Builds the server and the test copy of the app, and runs the tests:
//
//   npm run test-app                          everything
//   npm run test-app -- sharing               only sharing.test.mjs
//   npm run test-app -- --no-build sharing    without building first

import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { appConfig, browserHostName, builtApp, root, serverProject, testApp, testExtension } from "./support/paths.mjs";

const run = (command, args) => {
    const { status, error } = spawnSync(command, args, { cwd: root, stdio: "inherit" });
    if (error || status !== 0) {
        console.error(`Failed: ${command} ${args.join(" ")}${error ? ` (${error.message})` : ""}`);
        process.exit(status || 1);
    }
};

const args = process.argv.slice(2);
const names = args.filter(arg => arg !== "--no-build");
if (process.platform !== "win32" && (process.platform !== "linux" || names.join() !== "browser")) {
    console.error("These tests work only on Windows, except the test of the browser, which also works on Linux.");
    process.exit(1);
}
const folder = join(root, "tests", "app");
const files = readdirSync(folder)
    .filter(file => file.endsWith(".test.mjs"))
    .filter(file => names.length === 0 || names.includes(file.replace(".test.mjs", "")));
if (files.length === 0) {
    console.error(`There are no tests called ${names.join(", ")}.`);
    process.exit(1);
}

if (!args.includes("--no-build")) {
    run("dotnet", ["build", serverProject, "--configuration", "Debug", "--nologo", "--verbosity", "quiet"]);
    // A debug build is much faster to make. Unlike "tauri dev", it has the same pages and security policy as a release
    const tauri = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");
    run(process.execPath, [tauri, "build", "--debug", "--no-bundle", "--config", appConfig]);
    copyFileSync(builtApp, testApp);
    const extension = join(root, "extension");
    if (!existsSync(join(extension, "node_modules"))) {
        console.error('Run "npm ci --prefix extension" first.');
        process.exit(1);
    }
    run(process.execPath, [join(extension, "Build.mjs"), "--host", browserHostName, "--out", testExtension]);
}

// One file at a time, as there is only one test database
run(process.execPath, ["--test", "--test-concurrency=1", ...files.map(file => join(folder, file))]);
