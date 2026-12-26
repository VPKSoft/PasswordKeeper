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
// A running copy of the app and the things a user does in it.

import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { browserArguments } from "./browser-arguments.mjs";
import { connect } from "./devtools.mjs";
import { pageHelpers } from "./page-helpers.mjs";
import { appConfig, dataFolders, testApp } from "./paths.mjs";
import { isRunning, start, stop, waitFor } from "./processes.mjs";
import { password } from "./server.mjs";
import { startWithWebDriver } from "./webdriver.mjs";

const clickable = "button, .ant-tabs-tab, .ant-menu-item, .ant-select-item";
const popup = ".ant-modal";

/** Deletes what the copies of the app have saved outside of the data of the page. Only the test copy uses these folders. */
export const deleteAppData = () => {
    const { identifier } = JSON.parse(readFileSync(appConfig, "utf8"));
    for (const folder of Object.values(dataFolders)) {
        rmSync(join(folder, identifier), { recursive: true, force: true, maxRetries: 50, retryDelay: 100 });
    }
};

/** Starts a copy of the app that has never been used. */
export const startApp = async () => {
    if (process.platform !== "win32") {
        const { child, page, dispose } = await startWithWebDriver(testApp, process.env);
        const app = createApp(child, page, dispose);
        await app.prepare();
        return app;
    }
    const dataFolder = mkdtempSync(join(tmpdir(), "password-keeper-app-test-"));
    const child = start(testApp, [], {
        env: {
            ...process.env,
            // The data of the page is what makes this a separate copy
            WEBVIEW2_USER_DATA_FOLDER: dataFolder,
            WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: browserArguments,
        },
    });
    const dispose = async () => {
        await stop(child);
        // The processes of WebView2 close a moment later
        rmSync(dataFolder, { recursive: true, force: true, maxRetries: 50, retryDelay: 100 });
    };
    try {
        const app = createApp(child, await connect(dataFolder), dispose);
        await app.prepare();
        return app;
    } catch (error) {
        await dispose();
        throw new Error(`${error.message}\n${child.output}`);
    }
};

// Finds the hidden window of the process and sends the same message as Windows does: WM_WTSSESSION_CHANGE
// with WTS_SESSION_LOCK
const systemLockScript = `
param($processId)
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Test -Name User32 -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string className, string title);
[DllImport("user32.dll")]
public static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
[DllImport("user32.dll")]
public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr type, IntPtr session);
'@
$window = [IntPtr]::Zero
while ($true) {
    $window = [Test.User32]::FindWindowEx([IntPtr]-3, $window, 'PasswordKeeperSystemLock', [NullString]::Value)
    if ($window -eq [IntPtr]::Zero) { throw 'The app has no window for the signal.' }
    $owner = 0
    [void][Test.User32]::GetWindowThreadProcessId($window, [ref]$owner)
    if ($owner -eq $processId) { break }
}
[void][Test.User32]::SendMessage($window, 0x2B1, [IntPtr]7, [IntPtr]::Zero)
`;

const sendSystemLock = processId => {
    const command = `& { ${systemLockScript} } ${processId}`;
    const encoded = Buffer.from(command, "utf16le").toString("base64");
    const { status, stderr } = spawnSync("powershell", ["-NoProfile", "-EncodedCommand", encoded], {
        encoding: "utf8",
        windowsHide: true,
    });
    if (status !== 0) {
        throw new Error(`The signal could not be sent: ${stderr}`);
    }
};

const createApp = (child, page, dispose) => {
    const { send, run, check, problems } = page;

    const wait = (what, action, ...args) => waitFor(what, () => check(action, ...args));

    const moveMouse = (x, y) => send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });

    const clickAt = async (x, y) => {
        await moveMouse(x, y);
        await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 });
        await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 });
    };

    // Waits until the element has stopped moving and nothing covers it
    const getPoint = async (selector, options) => {
        let previous;
        const what = `${options?.text ?? ""} ${selector} to be clickable`.trim();
        return await waitFor(what, async () => {
            const point = await run((...args) => appTest.getClickPoint(...args), selector, options);
            const isSteady = point && previous && point.every((value, i) => Math.abs(value - previous[i]) < 0.5);
            previous = point;
            return isSteady ? point : null;
        });
    };

    const app = {
        run,
        problems,
        clickAt,
        dispose: async () => {
            page.close();
            await dispose();
        },
        isRunning: () => isRunning(child),
        /** Tells the app that Windows has been locked, without locking it. */
        lockSystem: () => sendSystemLock(child.pid),

        async prepare() {
            // The window first has an empty page
            await wait(
                "the first page",
                () =>
                    (location.hostname === "tauri.localhost" || location.protocol === "tauri:") &&
                    document.readyState === "complete"
            );
            await send("Page.enable");
            await send("Runtime.enable");
            await send("Animation.enable");
            await send("Page.addScriptToEvaluateOnNewDocument", { source: `(${pageHelpers})()` });
            // The windows can't all have the focus
            await send("Emulation.setFocusEmulationEnabled", { enabled: true });
            await app.reload();
        },
        /** Loads the page again. The session and the vault stay open in the backend. */
        async reload() {
            await run(() => {
                window.isOldPage = true;
            });
            await send("Page.reload");
            await wait(
                "the page to load",
                () => !window.isOldPage && window.appTest && document.querySelector("#root")?.childElementCount > 0
            );
            // Reloading interrupts the commands that are running, and Tauri writes about it to the console
            const others = problems.filter(
                problem => !/^(IPC custom protocol failed|\[TAURI\] Couldn't find callback id)/.test(problem)
            );
            problems.splice(0, problems.length, ...others);
            await send("Animation.setPlaybackRate", { playbackRate: 10 });
        },
        /** Runs a command of the backend, for what isn't being tested. */
        call: (command, args = {}) =>
            run(
                (name, values) =>
                    window.__TAURI_INTERNALS__.invoke(name, values).catch(error => {
                        throw new Error(JSON.stringify(error));
                    }),
                command,
                args
            ),
        /** Saves a picture of the window, or of a part of it. */
        async screenshot(fileName, area) {
            const clip = area && { ...area, scale: 1 };
            const { data } = await send("Page.captureScreenshot", { format: "png", clip });
            writeFileSync(fileName, Buffer.from(data, "base64"));
        },

        // What is displayed
        wait,
        text: (selector = "body") => run(name => appTest.find(name)?.innerText ?? "", selector),
        waitForText: text => wait(`the text ${text}`, value => document.body.innerText.includes(value), text),
        waitForNoText: text => wait(`no text ${text}`, value => !document.body.innerText.includes(value), text),
        waitForNoPopup: () => wait("the popups to close", name => appTest.findAll(name).length === 0, popup),
        errors: () =>
            run(() =>
                appTest.findAll(".ant-alert-error, .ant-form-item-explain-error").map(element => element.innerText)
            ),
        /** The names in the list of folders and entries. */
        list: () =>
            run(() =>
                appTest
                    .findAll(".ant-tree-treenode")
                    .map(element => element.innerText.trim())
                    .filter(Boolean)
            ),
        waitForItem: name =>
            wait(
                `${name} in the list`,
                text => appTest.findAll(".ant-tree-treenode").some(element => element.innerText.trim() === text),
                name
            ),
        waitForNoItem: name =>
            wait(
                `no ${name} in the list`,
                text => !appTest.findAll(".ant-tree-treenode").some(element => element.innerText.trim() === text),
                name
            ),

        // What a user does
        async click(text, selector = clickable) {
            await clickAt(...(await getPoint(selector, { text })));
        },
        async clickOn(selector, index = 0) {
            await clickAt(...(await getPoint(selector, { index })));
        },
        /** Replaces the text of a field. */
        async type(selector, text, index = 0) {
            await wait(`the field ${selector}`, (...args) => appTest.focusField(...args), selector, { index });
            await send("Input.insertText", { text });
            await wait(
                `the typed text in ${selector}`,
                (name, options, value) => appTest.find(name, options)?.value === value,
                selector,
                { index },
                text
            );
        },
        fill: (id, text) => app.type(`[id="${id}"]`, text, -1),
        async choose(label, option) {
            await app.clickOn(`${popup} .ant-select:has([aria-label="${label}"])`);
            await app.click(option, ".ant-select-item-option");
        },
        async openMenu(menu) {
            await app.waitForNoPopup();
            await moveMouse(600, 600);
            await wait("the menus to close", () => appTest.findAll(".ant-menu-submenu-popup").length === 0);
            await app.click(menu, ".ant-menu-submenu-title");
            await wait("the menu to open", () => appTest.findAll(".ant-menu-submenu-popup .ant-menu-item").length > 0);
        },
        async menu(menu, item) {
            await app.openMenu(menu);
            await app.click(item, ".ant-menu-item");
            await moveMouse(600, 600);
        },
        /** Gets the items of a menu that can be used at the moment. */
        async enabledItems(menu) {
            await app.openMenu(menu);
            const items = await run(() =>
                appTest
                    .findAll(".ant-menu-submenu-popup .ant-menu-item:not(.ant-menu-item-disabled)")
                    .map(element => element.innerText.trim())
            );
            await moveMouse(600, 600);
            return items;
        },
        async select(name) {
            await app.waitForNoPopup();
            await app.click(name, ".ant-tree-node-content-wrapper");
            await wait(
                `${name} to be selected`,
                text => appTest.find(".ant-tree-node-selected")?.innerText.trim() === text,
                name
            );
        },
        expand: name =>
            wait(
                `${name} to open`,
                text => {
                    const item = appTest
                        .findAll(".ant-tree-treenode")
                        .find(element => element.innerText.trim() === text);
                    const switcher = item?.querySelector(".ant-tree-switcher");
                    if (switcher?.classList.contains("ant-tree-switcher_close")) {
                        switcher.click();
                        return false;
                    }
                    return switcher;
                },
                name
            ),
        /** Chooses a file with the button that opens the dialog of the system, and gives its password. */
        async chooseFile(item, fileName, filePassword, menu = "File") {
            await app.menu(menu, item);
            await run(name => {
                appTest.answers["plugin:dialog|open"] = name;
                appTest.answers["plugin:dialog|save"] = name;
            }, fileName);
            await app.clickOn(`${popup} .FileQueryTextbox-button`);
            await wait("the file name", name => appTest.find(".FileQueryTextbox-textBox")?.value === name, fileName);
            // The files of other password managers have no password
            if (filePassword !== undefined) {
                await app.type(`${popup} input[type=password]`, filePassword);
            }
            if (item === "Export to a file") {
                await app.type(`${popup} input[type=password]`, filePassword, 1);
            }
            await app.click("Ok");
        },

        // Accounts
        /** Signs in with the command, on a device that may not have been used by the user before. */
        async signInAs({ address }, userName, accountKey) {
            await app.call("server_sign_out");
            await app.call("server_sign_in", { server: address, userName, password, accountKey });
            await app.reload();
        },
    };
    return app;
};

/**
 * Creates the admin and other users with the commands of the app.
 * @param app The app, where the last user stays signed in.
 * @param server The server. It must not have an admin yet.
 * @param users The user names and roles of the others.
 * @returns The account keys by the user names.
 */
export const createUsers = async (app, server, users) => {
    const keys = {};
    const join = async (userName, command, args) => {
        const { accountKey, recoveryKey } = await app.call("server_create_keys");
        await app.call(command, { ...args, password, confirmation: recoveryKey.slice(-8) });
        keys[userName] = accountKey;
    };
    const { address, setupCode: code } = server;
    await app.call("server_trust", { server: address, code: server.serverCode });
    const admin = { server: address, code, userName: "admin", displayName: "Admin" };
    await join("admin", "server_create_admin", admin);
    const invitations = [];
    for (const [userName, role] of Object.entries(users)) {
        const displayName = userName[0].toUpperCase() + userName.slice(1);
        const { text } = await app.call("server_invite_user", { userName, displayName, role });
        invitations.push([userName, text]);
    }
    for (const [userName, invitation] of invitations) {
        await app.call("server_sign_out");
        await join(userName, "server_accept_invitation", { invitation });
    }
    await app.reload();
    return keys;
};
