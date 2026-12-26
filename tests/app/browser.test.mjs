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

// The browser extension in a real browser: connecting it, and what it fills in and where.

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { createUsers } from "./support/app.mjs";
import { startBrowser } from "./support/browser.mjs";
import { browserHostName, dataFolders } from "./support/paths.mjs";
import { sleep, waitFor } from "./support/processes.mjs";
import { scenario } from "./support/scenario.mjs";
import { password } from "./support/server.mjs";

const popup = ".ant-modal";
const site = "https://example.com";
const passwords = { maria: "example-pass-Ä1", work: "work-pass-2", card: "card-pass-3", typed: "typed-pass-4" };
const base32 = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

const sites = [{ address: "example.com" }];
const entries = [
    {
        name: "Maria",
        userName: "maria",
        password: passwords.maria,
        sites,
        otpAuthKey: `otpauth://totp/x?secret=${base32}`,
    },
    { name: "Work", userName: "maria@work", password: passwords.work, sites },
    { name: "Other site", userName: "maria", password: "other-pass", sites: [{ address: "example.org" }] },
    { name: "Only a domain", userName: "maria", password: "domain-pass", domain: "example.com" },
    // Changed from a login to a card, so that the old values are still there
    { name: "Card", type: "card", password: passwords.card, sites, typeFields: { cardNumber: "4111 1111 1111 1111" } },
    { name: "Key", type: "apiKey", sites, typeFields: { apiKey: "secret-key" } },
    { name: "Future", type: "future", password: "future-pass", sites },
];

const form = `
    <form onsubmit="window.wasSent = true; return false">
        <input name="search" type="search">
        <input name="user" oninput="window.noticed = this.value">
        <input name="hidden" type="password" style="opacity: 0">
        <input name="password" type="password">
        <button>Sign in</button>
    </form>`;

// A page that uses passkeys, with a strict policy like many of them have. The functions of the browser are replaced with ones
// that only tell that they were called, as the dialogs of the browser can't be used in a test
const passkeyPage = `
    <meta http-equiv="Content-Security-Policy"
        content="default-src 'none'; script-src 'nonce-test'; require-trusted-types-for 'script'">
    <button>Passkey</button>
    <script nonce="test">
        for (const name of ["create", "get"]) {
            CredentialsContainer.prototype[name] = async () => ({ toJSON: () => "browser " + name });
        }
        const toBytes = text => Uint8Array.from(text, character => character.charCodeAt(0));
        const fromText = text => toBytes(atob(text.replaceAll("-", "+").replaceAll("_", "/")));
        const toList = ids => ids.map(id => ({ type: "public-key", id: fromText(id) }));
        const ask = (action, id, ids = [], { timeout, ...more } = {}) => {
            const publicKey = {
                create: {
                    challenge: toBytes("challenge 1"),
                    rp: { id, name: "Test" },
                    user: { id: toBytes("user 1"), name: "maria", displayName: "Maria" },
                    pubKeyCredParams: [{ type: "public-key", alg: -8 }, { type: "public-key", alg: -7 }],
                    excludeCredentials: toList(ids),
                    extensions: { credProps: true },
                },
                get: { challenge: toBytes("challenge 2"), rpId: id, allowCredentials: toList(ids) },
            }[action];
            navigator.credentials[action]({ publicKey: { ...publicKey, timeout }, ...more }).then(
                credential => {
                    window.credential = credential;
                    window.result = { json: credential.toJSON() };
                },
                error => { window.result = { error: error.name }; }
            );
        };
        document.querySelector("button").addEventListener("click", () => ask(...window.asked));
    </script>`;

const pages = {
    "/passkey": passkeyPage,
    "/passkey2": passkeyPage,
    "/login": form,
    "/text": "<p>No fields</p>",
    "/user": '<input name="user" autocomplete="username">',
    "/own-frame": '<iframe src="/login"></iframe>',
    "/other-frame": '<iframe src="https://evil.example.net/login"></iframe>',
    // The innermost frame has the right site, but the one around it could show anything
    "/nested": '<iframe src="https://evil.example.net/around"></iframe>',
    "/around": '<iframe src="https://example.com/login"></iframe>',
    "/sandbox": '<iframe sandbox="allow-scripts" src="/login"></iframe>',
    "/shadow": `<div id="host"></div><script>
        document.querySelector("#host").attachShadow({ mode: "open" }).innerHTML =
            '<input name="user"><input name="password" type="password">';
    </script>`,
    "/change": `
        <input name="old" type="password" autocomplete="current-password">
        <input name="new" type="password" autocomplete="new-password">
        <input name="again" type="password" autocomplete="new-password">`,
    "/new": '<input name="new" type="password" autocomplete="new-password">',
    "/code": '<input name="password" type="password"><input name="code" autocomplete="one-time-code">',
    "/digits": '<input class="digit" maxlength="1">'.repeat(6),
};

let app;
let server;
let browser;

const step = scenario(import.meta.url, async started => {
    ({ app, server } = started);
    started.onEnd(async () => {
        await browser?.dispose();
        // Nothing is left when a step fails either
        for (const key of hostKeys.filter(isRegistered)) {
            unregister(key);
        }
    });
    await createUsers(app, server, { maria: "manager" });
    const [directoryId] = await app.call("server_create_directory", { properties: '{"name":"Web"}' });
    const saved = entries.map(content => ({ directoryId, revision: 0, content: JSON.stringify(content) }));
    await app.call("server_change_entries", { changes: { saved, deleted: [] } });
    await app.reload();
    await app.expand("Web");
    browser = await startBrowser(server.certificate, path => pages[path] && `<!doctype html>${pages[path]}`);
});

const isWindows = process.platform === "win32";

/** Where the host program is registered: the keys in the registry, or the files on Linux. */
const windowsKeys = [
    "Google\\Chrome",
    "Microsoft\\Edge",
    "Mozilla",
    "Chromium",
    "Vivaldi",
    "BraveSoftware\\Brave-Browser",
].map(name => `HKCU\\Software\\${name}\\NativeMessagingHosts\\${browserHostName}`);
const linuxFiles = [
    ".config/google-chrome/NativeMessagingHosts",
    ".config/microsoft-edge/NativeMessagingHosts",
    ".mozilla/native-messaging-hosts",
].map(folder => join(homedir(), folder, `${browserHostName}.json`));
const hostKeys = isWindows ? windowsKeys : linuxFiles;
const isRegistered = key => (isWindows ? spawnSync("reg", ["query", key]).status === 0 : existsSync(key));
const unregister = key => (isWindows ? execFileSync("reg", ["delete", key, "/f"]) : rmSync(key));

const searches = [];

/** Waits if needed, as the app lets a browser search for logins and passkeys only 30 times in a minute. */
const waitForTurn = async () => {
    while (searches.length >= 28 && Date.now() - searches.at(-28) < 60_000) {
        await sleep(500);
    }
    searches.push(Date.now());
};

/** Opens a page and the popup. */
const openAt = async (path, origin = site) => {
    await waitForTurn();
    await browser.open(`${origin}${path}`);
    // The frames load a moment later
    await sleep(300);
    return await browser.openPopup();
};

/** Fills in a login, and returns what the popup displays. */
const fill = async (path, name = "Maria") => {
    const opened = await openAt(path);
    await opened.click(name);
    return await waitFor("the result", () =>
        opened.run(() => document.querySelector("[role=status], [role=alert]")?.innerText)
    );
};

/** The values of the fields in the open page and its frames of the same site. */
const readValues = () =>
    browser.run(() => {
        const read = root =>
            [...root.querySelectorAll("*")].flatMap(element => {
                const inner = element.shadowRoot ?? element.contentDocument;
                return [
                    ...(element.tagName === "INPUT" ? [[element.name, element.value]] : []),
                    ...(inner ? read(inner) : []),
                ];
            });
        return Object.fromEntries(read(document));
    });

const openBrowsers = async () => {
    await app.menu("Tools", "Browsers");
    await app.waitForText("Allow the browser extension to connect");
};

const closeBrowsers = async () => {
    await app.click("Close", `${popup} .ant-modal-footer button`);
    await app.waitForNoPopup();
};

step("the extension can't connect before the user allows it", async () => {
    assert.ok(!hostKeys.some(isRegistered));
    const opened = await openAt("/login");
    await opened.waitForText("The PasswordKeeper app wasn't found");
    await openBrowsers();
    await app.clickOn(`${popup} .ant-switch`);
    await app.waitForText("No browsers yet");
    assert.ok(hostKeys.some(isRegistered));
    await closeBrowsers();
});

step("the browser doesn't make the text smaller", async () => {
    const opened = await openAt("/login");
    await opened.waitForText("isn't connected");
    const sizes = await opened.run(() =>
        [...document.querySelectorAll("body, p, button")].map(element => getComputedStyle(element).fontSize)
    );
    assert.deepEqual(sizes, ["14px", "14px", "14px"]);
});

step("a browser that the user refuses gets nothing", async () => {
    const opened = await openAt("/login");
    await opened.waitForText("isn't connected");
    await opened.click("Connect");
    // Opens by itself
    await app.wait("the code in the app", () => appTest.find(".BrowsersPopup-code"));
    const code = await app.text(".BrowsersPopup-code");
    assert.match(code, /^\d{3} \d{3}$/);
    await opened.waitForText(code);
    assert.deepEqual(await opened.logins(), []);
    await app.click("Refuse");
    await app.waitForNoText("wants to connect");
    await (await openAt("/login")).waitForText("isn't connected");
});

step("accepting a browser", async () => {
    const opened = await openAt("/login");
    await opened.click("Connect");
    await app.wait("the code in the app", () => appTest.find(".BrowsersPopup-code"));
    await opened.waitForText(await app.text(".BrowsersPopup-code"));
    await app.click("Accept");
    await app.waitForNoText("wants to connect");
    await closeBrowsers();
});

step("only the logins of the site are offered", async () => {
    assert.deepEqual((await (await openAt("/login")).logins()).sort(), ["Maria", "Work"]);
    assert.deepEqual((await (await openAt("/login", "https://www.example.com")).logins()).sort(), ["Maria", "Work"]);
    for (const other of [
        "http://example.com",
        "https://login.example.com",
        "https://example.com.evil.net",
        "https://examp1e.com",
    ]) {
        assert.deepEqual(await (await openAt("/login", other)).logins(), [], other);
    }
    assert.deepEqual(await (await openAt("/login", "https://example.org")).logins(), ["Other site"]);
});

step("filling in the chosen login", async () => {
    assert.equal(await fill("/login", "Work"), "Filled in.");
    assert.deepEqual(await readValues(), { search: "", user: "maria@work", hidden: "", password: passwords.work });
    assert.deepEqual(await browser.run(() => [window.noticed, window.wasSent === true]), ["maria@work", false]);
    await app.waitForText("got a login for example.com");
    await waitFor("the popup to close by itself", async () => !(await browser.isPopupOpen()));
    assert.equal(await fill("/login"), "Filled in.");
    assert.equal((await readValues()).password, passwords.maria);
});

step("other kinds of pages", async () => {
    assert.equal(await fill("/user"), "Filled in.");
    assert.deepEqual(await readValues(), { user: "maria" });
    for (const path of ["/own-frame", "/shadow"]) {
        assert.equal(await fill(path), "Filled in.", path);
        const values = await readValues();
        assert.deepEqual([values.user, values.password], ["maria", passwords.maria], path);
    }
    assert.equal(await fill("/change"), "Filled in.");
    assert.deepEqual(await readValues(), { old: passwords.maria, new: "", again: "" });
});

step("the frames of other sites and new passwords aren't filled in", async () => {
    for (const path of ["/other-frame", "/nested", "/sandbox", "/new", "/text"]) {
        assert.match(await fill(path), /^No login fields were found/, path);
    }
});

step("the one-time code", async () => {
    for (const path of ["/code", "/digits"]) {
        // Not when the code is just changing
        while (30 - ((Date.now() / 1000) % 30) < 6) {
            await sleep(1000);
        }
        const opened = await openAt(path);
        await opened.click("Code");
        await opened.waitForText("The code was filled in");
        const typed = await browser.run(() =>
            [...document.querySelectorAll("[name=code], .digit")].map(({ value }) => value).join("")
        );
        const { key } = await app.call("gen_otpauth", { otpauth: entries[0].otpAuthKey });
        assert.equal(typed, key, path);
        assert.ok(!(await readValues()).password);
    }
    await app.waitForText("got a one-time code for example.com");
});

step("saving a login that was typed in the page", async () => {
    const origin = "https://shop.example.com";
    await browser.open(`${origin}/login`);
    await browser.run(typed => {
        document.querySelector("[name=user]").value = "maria2";
        document.querySelector("[name=password]").value = typed;
    }, passwords.typed);
    const opened = await browser.openPopup();
    await opened.click("Save a login for this site");
    await waitFor("the form", () => opened.run(() => document.querySelector("form") !== null));
    await opened.click("Continue in the app");
    await opened.waitForText("Finish saving in the PasswordKeeper app");

    await app.wait("the editor", () => appTest.find(".Popup-entryEditor"));
    await app.waitForText("Sites for browsers");
    await app.click("Ok");
    await app.waitForNoPopup();
    const contents = (await app.call("server_vault_contents")).entries.map(({ content }) => JSON.parse(content));
    const {
        userName,
        password: savedPassword,
        sites: savedSites,
    } = contents.find(({ name }) => name === "shop.example.com");
    assert.deepEqual([userName, savedPassword], ["maria2", passwords.typed]);
    assert.deepEqual(savedSites, [{ address: "shop.example.com" }]);
    assert.deepEqual(await (await openAt("/login", origin)).logins(), ["shop.example.com"]);
});

/** Opens a page and then the extension, which makes the passkey buttons of the page use it. */
const openForPasskey = async (origin = site) => {
    const opened = await openAt("/passkey", origin);
    await opened.waitForText("You can now use the passkey button");
    await browser.closePopup();
};
/** Clicks the button of the page, as the extension opens its window again only after a click of the user. */
const askPasskey = async (...asked) => {
    await waitForTurn();
    await browser.run(values => {
        window.asked = values;
        window.result = undefined;
    }, asked);
    await browser.click("button");
};
const getPasskeyResult = () => waitFor("the answer to the page", () => browser.run(() => window.result));
const waitForNoWindow = () => waitFor("the window to close", async () => !(await browser.isWindowOpen()));

/** Clicks something in the window for passkeys, which can close before the click has been answered. */
const clickInWindow = async (name, expected) => {
    const opened = await browser.findWindow();
    const text = await opened.text();
    assert.ok(text.includes(expected), text);
    await opened.click(name).catch(() => undefined);
};

const fromBase64 = text => Buffer.from(text, "base64url");
const sha256 = data => createHash("sha256").update(data).digest();
let passkey;

/** Checks an answer like a site does. */
const checkSignIn = ({ json, error }, origin) => {
    assert.equal(error, undefined);
    const { clientDataJSON, authenticatorData, signature, userHandle } = json.response;
    assert.deepEqual(JSON.parse(fromBase64(clientDataJSON)), {
        type: "webauthn.get",
        challenge: Buffer.from("challenge 2").toString("base64url"),
        origin,
        crossOrigin: false,
    });
    const data = fromBase64(authenticatorData);
    assert.deepEqual(data.subarray(0, 32), sha256("example.com"));
    const signed = Buffer.concat([data, sha256(fromBase64(clientDataJSON))]);
    assert.ok(verify("sha256", signed, passkey.key, fromBase64(signature)));
    assert.equal(json.id, passkey.id);
    assert.equal(fromBase64(userHandle).toString(), "user 1");
};

step("a page gets a new passkey only after it has been saved in the app", async () => {
    await browser.open(`${site}/passkey`);
    await askPasskey("create", "example.com");
    assert.deepEqual(await getPasskeyResult(), { json: "browser create" });

    await openForPasskey();
    await askPasskey("create", "example.com");
    await clickInWindow("Continue in the app", "Save a passkey for maria in PasswordKeeper?");
    await app.wait("the editor", () => appTest.find(".Popup-entryEditor .EntryPasskeys-passkey"));
    // The login of the same user
    assert.equal(await app.run(() => document.querySelector(".Popup-entryEditor input").value), "Maria");
    assert.equal(await browser.run(() => window.result === undefined), true);
    await app.click("Cancel");
    await app.waitForNoPopup();
    assert.deepEqual(await getPasskeyResult(), { error: "NotAllowedError" });
    await waitForNoWindow();

    // The site gives too little time for the user
    await askPasskey("create", "example.com", [], { timeout: 10_000 });
    await clickInWindow("Continue in the app", "Save a passkey");
    await app.waitForText("The page waits for the passkey for 0:0");
    await app.waitForText("The page no longer waits for the passkey");
    assert.deepEqual(await getPasskeyResult(), { error: "NotAllowedError" });
    await waitForNoWindow();
    await app.click("Ok");
    await app.waitForText("so it wasn't saved");
    await app.waitForNoPopup();

    await askPasskey("create", "example.com");
    await clickInWindow("Continue in the app", "Save a passkey");
    await app.waitForText("The page waits for the passkey for 4:");
    await app.click("Ok");
    await app.waitForNoPopup();
    const { json, error } = await getPasskeyResult();
    assert.equal(error, undefined);
    assert.deepEqual(json.clientExtensionResults, { credProps: { rk: true } });
    assert.equal(JSON.parse(fromBase64(json.response.clientDataJSON)).origin, site);
    const key = createPublicKey({ key: fromBase64(json.response.publicKey), format: "der", type: "spki" });
    passkey = { id: json.id, key };
    // The site reads the key from here
    const { x } = key.export({ format: "jwk" });
    assert.ok(fromBase64(json.response.attestationObject).includes(fromBase64(x)));
    assert.deepEqual(
        await browser.run(() => {
            const { credential } = window;
            const { response } = credential;
            return [
                credential instanceof PublicKeyCredential,
                response instanceof AuthenticatorAttestationResponse,
                // In Firefox this function has an ArrayBuffer of its own
                credential.rawId instanceof window.ArrayBuffer,
                response.getPublicKeyAlgorithm(),
                response.getPublicKey().byteLength > 0,
            ];
        }),
        [true, true, true, -7, true]
    );
    await app.waitForText("example.com (maria)");
    const contents = (await app.call("server_vault_contents")).entries.map(({ content }) => JSON.parse(content));
    const saved = contents.flatMap(({ name, passkeys = [] }) => passkeys.map(value => [name, value]));
    assert.deepEqual(
        saved.map(([name, { id, rpId }]) => [name, id, rpId]),
        [["Maria", passkey.id, "example.com"]]
    );
    passwords.passkey = saved[0][1].privateKey;
    assert.ok(!JSON.stringify(json).includes(passwords.passkey));
});

step("signing in with a passkey", async () => {
    for (const origin of [site, "https://login.example.com"]) {
        await openForPasskey(origin);
        await askPasskey("get", "example.com");
        await clickInWindow("Maria", "Choose the passkey");
        checkSignIn(await getPasskeyResult(), origin);
        await waitForNoWindow();
    }
    await app.waitForText("signed in to login.example.com with a passkey");
    await askPasskey("create", "example.com", [passkey.id]);
    await clickInWindow("Continue in the app", "Save a passkey");
    assert.deepEqual(await getPasskeyResult(), { error: "InvalidStateError" });
    await waitForNoWindow();
});

step("telling apart two passkeys of the same user", async () => {
    await openForPasskey();
    await askPasskey("create", "example.com");
    await clickInWindow("Continue in the app", "Save a passkey");
    await app.waitForText("The page waits for the passkey");
    await app.click("Ok");
    await app.waitForNoPopup();
    const { json } = await getPasskeyResult();
    await waitForNoWindow();

    await askPasskey("get", "example.com");
    // Both have the time, and the newest one is the first
    const opened = await browser.findWindow();
    assert.equal((await opened.text()).match(/maria, .*\d:\d\d/g)?.length, 2, await opened.text());
    await clickInWindow("Maria", "Choose the passkey");
    assert.equal((await getPasskeyResult()).json.id, json.id);
    await waitForNoWindow();

    await app.select("Maria");
    await app.menu("Items", "Edit");
    const row = ".Popup-entryEditor .EntryPasskeys-passkey";
    const texts = await app.run(name => appTest.findAll(name).map(({ innerText }) => innerText), row);
    assert.ok(
        texts.length === 2 && texts.every(text => /^example\.com \(maria\), .*\d:\d\d/.test(text)),
        String(texts)
    );
    // The page doesn't wait for these any more
    assert.equal(await app.run(() => appTest.find(".PasskeyWaitNotice") === undefined), true);
    await app.clickOn(`${row} button`);
    await app.click("Ok");
    await app.waitForNoPopup();
    const contents = (await app.call("server_vault_contents")).entries.map(({ content }) => JSON.parse(content));
    assert.deepEqual(
        contents.flatMap(({ passkeys = [] }) => passkeys.map(({ id }) => id)),
        [passkey.id]
    );
});

step("the browser is asked when the app has no suitable passkey", async () => {
    // The site doesn't accept the passkey that there is
    await askPasskey("get", "example.com", ["AAAA"]);
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    // The user wants to use another one
    await askPasskey("get", "example.com", [passkey.id]);
    await clickInWindow("Use another passkey or device", "Maria");
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    await waitForNoWindow();
    // The suggestions of a text field
    await askPasskey("get", "example.com", [], { mediation: "conditional" });
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    assert.ok(!(await browser.isWindowOpen()));
    // Another site asks for the passkeys of this one
    await openForPasskey("https://example.com.evil.net");
    await askPasskey("get", "example.com");
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    await waitForNoWindow();
});

step("the passkey button on the next page", async () => {
    await openForPasskey();
    await browser.open(`${site}/passkey2`);
    if (process.env.TEST_BROWSER === "firefox") {
        // Firefox takes the access away when the page changes
        await sleep(500);
        await askPasskey("get", "example.com");
        assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    } else {
        await waitFor("the page to be ready", () => browser.run(() => window.passwordKeeperPasskeys === true));
        await askPasskey("get", "example.com");
        await clickInWindow("Maria", "Choose the passkey");
        checkSignIn(await getPasskeyResult(), site);
        await waitForNoWindow();
    }
    // Another site needs opening the extension again
    await browser.open("https://example.org/passkey");
    await sleep(500);
    await askPasskey("get", "example.org");
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
});

step("a locked app creates and uses no passkeys", async () => {
    await openForPasskey();
    await askPasskey("create", "example.com");
    await clickInWindow("Continue in the app", "Save a passkey");
    await app.wait("the editor", () => appTest.find(".Popup-entryEditor .EntryPasskeys-passkey"));
    // The editor covers the button
    await app.run(() =>
        document.querySelector("svg[data-icon=lock]").dispatchEvent(new MouseEvent("click", { bubbles: true }))
    );
    const opened = await browser.findWindow();
    await opened.waitForText("The app is locked");
    await app.waitForText("The program is locked");
    await clickInWindow("Use another passkey or device", "The app is locked");
    assert.deepEqual(await getPasskeyResult(), { json: "browser create" });
    await waitForNoWindow();
    await askPasskey("get", "example.com");
    await clickInWindow("Use another passkey or device", "The app is locked");
    assert.deepEqual(await getPasskeyResult(), { json: "browser get" });
    await app.type(".LockScreen-form input[type=password]", password);
    await app.click("Unlock");
    await app.waitForItem("Web");
    await app.waitForNoPopup();
});

step("adding a site to an old login", async () => {
    await app.select("Only a domain");
    await app.menu("Items", "Edit");
    await app.click("Add example.com");
    await app.click("Ok");
    await app.waitForNoPopup();
    assert.ok((await (await openAt("/login")).logins()).includes("Only a domain"));
});

step("a locked app gives nothing", async () => {
    await browser.open(`${site}/login`);
    const opened = await browser.openPopup();
    await app.clickOn("svg[data-icon=lock]");
    await app.waitForText("The program is locked");
    await opened.click("Maria");
    await opened.waitForText("The app is locked");
    assert.equal((await readValues()).password, "");
    await (await browser.openPopup()).waitForText("The app is locked");
    await app.type(".LockScreen-form input[type=password]", password);
    await app.click("Unlock");
    await app.waitForItem("Web");
});

step("a removed browser gets nothing", async () => {
    await browser.open(`${site}/login`);
    const opened = await browser.openPopup();
    await openBrowsers();
    await app.clickOn(`${popup} [aria-label=Remove]`);
    await app.waitForText("No browsers yet");
    await opened.click("Maria");
    await waitFor("an error", () => opened.run(() => document.querySelector("[role=alert]") !== null));
    assert.equal((await readValues()).password, "");
    await (await browser.openPopup()).waitForText("isn't connected");
});

step("turning the connection off removes it from the browsers", async () => {
    await app.clickOn(`${popup} .ant-switch`);
    await app.waitForNoText("No browsers yet");
    assert.ok(!hostKeys.some(isRegistered));
    await (await browser.openPopup()).waitForText("The PasswordKeeper app wasn't found");
    await closeBrowsers();
});

/** Finds the files that have one of the texts, also as UTF-16. */
const findFilesWith = (folder, texts) => {
    const wanted = texts.flatMap(text => [Buffer.from(text, "utf8"), Buffer.from(text, "utf16le")]);
    return readdirSync(folder, { recursive: true, withFileTypes: true })
        .filter(file => file.isFile())
        .map(file => join(file.parentPath, file.name))
        .filter(file => {
            const content = readFileSync(file);
            return wanted.some(text => content.includes(text));
        });
};

step("no password is left in the files of the browser or the app", async () => {
    await browser.close();
    // The search itself works, as the browser remembers the addresses
    assert.ok(findFilesWith(browser.profile, ["example.com"]).length > 0);
    const secrets = [...Object.values(passwords), base32];
    assert.deepEqual(findFilesWith(browser.profile, secrets), []);
    assert.deepEqual(findFilesWith(join(dataFolders.data, "PasswordKeeperAppTests"), [...secrets, "example.com"]), []);
});

step("nothing has caused errors in the console", () => {
    assert.deepEqual(app.problems, []);
});
