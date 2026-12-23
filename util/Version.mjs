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

// Sets or checks the version of the app and the server. The rules are in docs/versioning.md.
//   node util/Version.mjs check
//   node util/Version.mjs set major|minor|patch|X.Y.Z

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The places with the version. Each pattern has the text before the version as its first group. */
const places = [
    // The first one is what the others are compared with
    { file: "package.json", pattern: /^(\t"version": ")([^"]*)/m },
    { file: "package-lock.json", pattern: /^(\t"version": ")([^"]*)/m },
    { file: "package-lock.json", pattern: /^(\t\t"": \{\n\t\t\t"name": "password-keeper",\n\t\t\t"version": ")([^"]*)/m },
    { file: "extension/package.json", pattern: /^(\t"version": ")([^"]*)/m },
    { file: "extension/package-lock.json", pattern: /^(\t"version": ")([^"]*)/m },
    {
        file: "extension/package-lock.json",
        pattern: /^(\t\t"": \{\n\t\t\t"name": "password-keeper-extension",\n\t\t\t"version": ")([^"]*)/m,
    },
    { file: "src-tauri/tauri.conf.json", pattern: /^( {2}"version": ")([^"]*)/m },
    { file: "src-tauri/Cargo.toml", pattern: /^(\[package\]\nname = "password_keeper"\nversion = ")([^"]*)/m },
    { file: "src-tauri/Cargo.lock", pattern: /^(name = "password_keeper"\nversion = ")([^"]*)/m },
    { file: "server/Directory.Build.props", pattern: /^( *<Version>)([^<]*)/m },
];

/** A semantic version without a pre-release or build part, as those are not used. */
const versionPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

const pathOf = (file) => fileURLToPath(new URL(`../${file}`, import.meta.url));

const fail = (message) => {
    console.error(message);
    process.exit(1);
};

/** Reads the version from each place. */
const readVersions = () =>
    places.map(({ file, pattern }) => {
        const match = readFileSync(pathOf(file), "utf8").match(pattern);
        return match ? match[2] : fail(`The version was not found in ${file}.`);
    });

/** Checks that each place has the same valid version. */
const check = () => {
    const versions = readVersions();
    if (!versionPattern.test(versions[0])) {
        fail(`"${versions[0]}" in ${places[0].file} is not a version like 1.2.3.`);
    }
    const different = places.flatMap(({ file }, i) => (versions[i] === versions[0] ? [] : [`${file}: ${versions[i]}`]));
    if (different.length > 0) {
        fail(`The version in ${places[0].file} is ${versions[0]}, but not in:\n${different.join("\n")}`);
    }
    console.log(`The version is ${versions[0]} everywhere.`);
};

/** Gets the new version from the current one and what the user gave. */
const nextVersion = (current, change) => {
    if (versionPattern.test(change)) {
        return change;
    }
    const [major, minor, patch] = (current.match(versionPattern) ?? fail(`"${current}" is not a version like 1.2.3.`))
        .slice(1)
        .map(Number);
    switch (change) {
        case "major":
            return `${major + 1}.0.0`;
        case "minor":
            return `${major}.${minor + 1}.0`;
        case "patch":
            return `${major}.${minor}.${patch + 1}`;
        default:
            return fail("Give major, minor, patch or a version like 1.2.3.");
    }
};

/** Writes the new version to each place. */
const set = (change) => {
    // Also ensures that every place is found before anything is written
    const version = nextVersion(readVersions()[0], change);
    for (const { file, pattern } of places) {
        const path = pathOf(file);
        writeFileSync(path, readFileSync(path, "utf8").replace(pattern, (_, before) => before + version));
    }
    check();
};

const [command, change] = process.argv.slice(2);
if (command === "check") {
    check();
} else if (command === "set") {
    set(change ?? "");
} else {
    fail("Use: node util/Version.mjs check, or node util/Version.mjs set major|minor|patch|X.Y.Z");
}
