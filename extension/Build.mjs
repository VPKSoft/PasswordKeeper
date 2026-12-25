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

// Builds the extension into dist/chromium and dist/firefox. Only the manifests are different.
//
//   npm run build               for loading from the folder during development
//   npm run build -- --store    for sending to the stores
//
// Other options:
//   --host <name>      which copy of the app to use: io.github.vpksoft.<identifier of the app in lower case>
//   --out <folder>     another folder than dist. Everything in it is deleted

import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { build } from "vite";

const folder = fileURLToPath(new URL(".", import.meta.url));
const { values: options } = parseArgs({
    options: {
        store: { type: "boolean", default: false },
        host: { type: "string", default: "io.github.vpksoft.passwordkeeper" },
        out: { type: "string", default: join(folder, "dist") },
    },
});
const outFolder = resolve(options.out);
const { version } = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));

/** Gives the extension the ID mkoahdbfjbfgndmomalnkenlgabdiehp. The stores give their own, and don't accept a key. */
const developmentKey =
    "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAzRRp1UOm2uH5hl5xONsXaSF5N/BAUns/zc/oJKfmNUKat/Dfud5K4/qabeeMmBS2Ht0W5" +
    "5jO9ws7lh9s+ensHF37IRb3Fl1ksrna+HIA8dxKbw3PdjkBRFf+BX9rhTQTodeRyRmu5N7/Oa4f9WwjTOtLYkjlEQcQtbs3Lugp7Ja6t55HokpDm9" +
    "elAAbcsDJfDk5znb7uZIqgYTEIi4ULa6whAqt0rIstKmh2PTVCi0XKliA0xUnZZpYFMALt5twdRqienT+ildEyRmkZyPhgUFYKBTS3+9G0nZuEuxo" +
    "vjdmH/TCaWgunlCZkWcMqjTBq1jPIjXj6GHjWyklvQx9SfwIDAQAB";

const icons = Object.fromEntries([16, 32, 48, 128].map(size => [size, `icons/${size}.png`]));

const manifest = {
    manifest_version: 3,
    name: "__MSG_extensionName__",
    description: "__MSG_extensionDescription__",
    default_locale: "en",
    version,
    icons,
    action: { default_popup: "popup.html", default_icon: icons, default_title: "__MSG_extensionName__" },
    // Chrome uses the first one and Firefox the second one
    background: { service_worker: "background.js", scripts: ["background.js"], type: "module" },
    commands: { _execute_action: { suggested_key: { default: "Alt+Shift+K" } } },
    // activeTab gives access to the page only after the user opens the extension there
    permissions: ["activeTab", "nativeMessaging", "scripting"],
};

const manifests = {
    chromium: {
        ...manifest,
        // The first one with Ed25519 keys
        minimum_chrome_version: "137",
        ...(!options.store && { key: developmentKey }),
    },
    firefox: {
        ...manifest,
        browser_specific_settings: {
            gecko: {
                id: "password-keeper@vpksoft.github.io",
                strict_min_version: "140.0",
                // Giving data to the app counts too, although it stays on the computer
                data_collection_permissions: { required: ["authenticationInfo", "browsingActivity"] },
            },
        },
    },
};

const common = join(outFolder, "common");
rmSync(outFolder, { recursive: true, force: true });
await build({
    root: folder,
    configFile: false,
    logLevel: "warn",
    define: { __HOST_NAME__: JSON.stringify(options.host), "process.env.NODE_ENV": '"production"' },
    esbuild: { jsx: "transform" },
    build: {
        outDir: common,
        emptyOutDir: true,
        target: "es2022",
        modulePreload: false,
        // Readable, as the stores review the code
        minify: false,
        rollupOptions: {
            input: {
                popup: join(folder, "popup.html"),
                passkey: join(folder, "passkey.html"),
                background: join(folder, "src", "Background.ts"),
            },
            output: { entryFileNames: ({ name }) => (name === "background" ? "[name].js" : "assets/[name]-[hash].js") },
        },
    },
});
for (const [name, content] of Object.entries(manifests)) {
    const target = join(outFolder, name);
    mkdirSync(target);
    cpSync(common, target, { recursive: true });
    writeFileSync(join(target, "manifest.json"), `${JSON.stringify(content, undefined, 4)}\n`);
}
rmSync(common, { recursive: true });
