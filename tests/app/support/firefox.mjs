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
// Firefox with the extension. It is controlled with Marionette, the protocol of its own tests, as only that can open the
// popup of an extension.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { usePopup } from "./pages.mjs";
import { testExtension } from "./paths.mjs";
import { sleep, waitFor } from "./processes.mjs";

const extensionId = "password-keeper@vpksoft.github.io";

/** Connects to Marionette. A message is its length, a colon and JSON. */
const connectTo = async port => {
    const socket = connect(port, "127.0.0.1");
    await once(socket, "connect");
    let lastId = 0;
    let received = Buffer.alloc(0);
    const waiting = new Map();
    socket.on("data", data => {
        received = Buffer.concat([received, data]);
        for (;;) {
            const colon = received.indexOf(":");
            const end = colon + 1 + Number(received.subarray(0, Math.max(colon, 0)));
            if (colon < 0 || received.length < end) {
                return;
            }
            const message = JSON.parse(received.subarray(colon + 1, end));
            received = received.subarray(end);
            // The first message tells only the version
            if (Array.isArray(message)) {
                const [, id, error, result] = message;
                const { resolve, reject } = waiting.get(id);
                waiting.delete(id);
                error ? reject(new Error(`${error.error}: ${error.message}\n${error.stacktrace}`)) : resolve(result);
            }
        }
    });
    socket.on("error", () => undefined);
    socket.on("close", () => {
        for (const { reject } of waiting.values()) {
            reject(new Error("Firefox closed."));
        }
    });
    return (command, params = {}) =>
        new Promise((resolve, reject) => {
            const id = ++lastId;
            waiting.set(id, { resolve, reject });
            const message = JSON.stringify([0, id, command, params]);
            socket.write(`${Buffer.byteLength(message)}:${message}`);
        });
};

/**
 * Starts Firefox with a new profile and the extension. The functions are the same as those of the other browsers.
 * @param pages The web pages of the test.
 */
export const startFirefox = async pages => {
    const usualProgram =
        process.platform === "win32"
            ? join(process.env.ProgramFiles, "Mozilla Firefox", "firefox.exe")
            : "/usr/bin/firefox";
    const program = process.env.TEST_FIREFOX ?? usualProgram;
    if (!existsSync(program)) {
        throw new Error("Firefox wasn't found. Give the path of the program in the environment variable TEST_FIREFOX.");
    }
    const profile = mkdtempSync(join(tmpdir(), "password-keeper-browser-test-"));
    const [, port] = pages.ports;
    const preferences = {
        "marionette.port": 0,
        // Every address leads to the pages of the test, also those that Firefox itself opens
        "network.proxy.type": 1,
        "network.proxy.http": "127.0.0.1",
        "network.proxy.http_port": port,
        "network.proxy.ssl": "127.0.0.1",
        "network.proxy.ssl_port": port,
        "network.proxy.no_proxies_on": "",
        "network.dns.disabled": true,
        "app.update.enabled": false,
        "browser.shell.checkDefaultBrowser": false,
        "datareporting.policy.dataSubmissionEnabled": false,
        "toolkit.telemetry.enabled": false,
        "dom.security.https_first": false,
        "intl.locale.requested": "en-US",
    };
    writeFileSync(
        join(profile, "user.js"),
        Object.entries(preferences)
            .map(([name, value]) => `user_pref(${JSON.stringify(name)}, ${JSON.stringify(value)});\n`)
            .join("")
    );
    const child = spawn(
        program,
        ["-marionette", "-headless", "-no-remote", "-profile", profile, "about:blank"],
        // Without this, the first process starts another one and ends
        { stdio: "ignore", env: { ...process.env, MOZ_LAUNCHER_PROCESS: "0", MOZ_REMOTE_ALLOW_SYSTEM_ACCESS: "1" } }
    );
    const exited = once(child, "exit");
    process.once("exit", () => child.kill());

    const activePort = await waitFor(
        "Firefox",
        () => Number(readFileSync(join(profile, "MarionetteActivePort"), "utf8")),
        60_000
    );
    const send = await connectTo(activePort);
    await send("WebDriver:NewSession", { acceptInsecureCerts: true });

    /** Runs a function in the open page, or in the window of Firefox itself. */
    const runIn = async (context, action, args) => {
        await send("Marionette:SetContext", { value: context });
        const { value } = await send("WebDriver:ExecuteScript", {
            script: `return (${action})(...arguments);`,
            args,
            ...(context === "content" && { sandbox: null }),
        });
        return value;
    };
    const run = (action, ...args) => runIn("content", action, args);
    const runInWindow = (action, ...args) => runIn("chrome", action, args);

    await send("Addon:Install", { path: join(testExtension, "firefox"), temporary: true });

    const isPopupOpen = () => runInWindow(() => document.querySelector("browser.webextension-popup-browser") !== null);

    /** Runs a function in the popup. */
    const runInPopup = async (action, ...args) => {
        const code = `JSON.stringify((${action})(...${JSON.stringify(args)})) ?? "null"`;
        const { value, error } = await runInWindow(expression => {
            const popup = document.querySelector("browser.webextension-popup-browser");
            if (!popup) {
                return { error: "The popup is closed." };
            }
            // Runs in the process of the popup, with the rights of the popup
            const script = `
                const send = data => sendAsyncMessage("popup-result", data);
                try {
                    const sandbox = Cu.Sandbox(content, { sandboxPrototype: content, wantXrays: false });
                    send({ value: Cu.evalInSandbox(${JSON.stringify(expression)}, sandbox) });
                } catch (error) {
                    send({ error: String(error) });
                }`;
            const manager = popup.messageManager;
            return new Promise(resolve => {
                const listener = {
                    receiveMessage({ data }) {
                        manager.removeMessageListener("popup-result", listener);
                        resolve(data);
                    },
                };
                manager.addMessageListener("popup-result", listener);
                // The popup can change to another process while it opens, and then the answer never comes
                setTimeout(() => resolve({ error: "The popup didn't answer." }), 2000);
                manager.loadFrameScript(`data:,${encodeURIComponent(script)}`, false);
            });
        }, code);
        if (error) {
            throw new Error(error);
        }
        return JSON.parse(value);
    };

    await send("Marionette:SetContext", { value: "content" });
    const { value: ownTab } = await send("WebDriver:GetWindowHandle");
    const switchTo = async handle => {
        await send("Marionette:SetContext", { value: "content" });
        await send("WebDriver:SwitchToWindow", { handle, focus: false });
    };

    /** Runs a function in another tab or window than the usual one. */
    const runInTab = async (handle, action, args = []) => {
        await switchTo(handle);
        try {
            return await run(action, ...args);
        } finally {
            await switchTo(ownTab);
        }
    };
    const findWindow = async () => {
        await send("Marionette:SetContext", { value: "content" });
        for (const handle of await send("WebDriver:GetWindowHandles")) {
            // A window that is closing can't be used
            const path = handle !== ownTab && (await runInTab(handle, () => location.pathname).catch(() => ""));
            if (path === "/passkey.html") {
                return handle;
            }
        }
    };

    const browser = {
        profile,
        run,
        isPopupOpen,
        /** Clicks an element of the page like the user. A click made by a script isn't enough for Firefox. */
        async click(selector) {
            await send("Marionette:SetContext", { value: "content" });
            const { value } = await send("WebDriver:FindElement", { using: "css selector", value: selector });
            await send("WebDriver:ElementClick", { id: Object.values(value)[0] });
        },
        async open(url) {
            await browser.closePopup();
            await send("Marionette:SetContext", { value: "content" });
            await send("WebDriver:Navigate", { url });
            const address = await run(() => location.href);
            if (address !== url) {
                throw new Error(`${address} opened instead of ${url}.`);
            }
        },
        async closePopup() {
            await runInWindow(() =>
                document.querySelector("browser.webextension-popup-browser")?.closest("panel")?.hidePopup()
            );
            await waitFor("the popup to close", async () => !(await isPopupOpen()));
        },
        /** Opens the extension like its keyboard shortcut does, and waits until it displays something. */
        async openPopup() {
            await browser.closePopup();
            await runInWindow(id => {
                const { extension } = WebExtensionPolicy.getByID(id);
                const { ExtensionParent } = ChromeUtils.importESModule(
                    "resource://gre/modules/ExtensionParent.sys.mjs"
                );
                ExtensionParent.apiManager.global.browserActionFor(extension).triggerAction(window);
            }, extensionId);
            await waitFor("the popup", isPopupOpen);
            return await usePopup(runInPopup);
        },
        /** Waits for the window that the extension opens when the page asks for a passkey. */
        async findWindow() {
            const handle = await waitFor("the window of the extension", findWindow);
            return await usePopup((action, ...args) => runInTab(handle, action, args));
        },
        isWindowOpen: async () => (await findWindow()) !== undefined,
        /** Closes Firefox, but keeps its profile. */
        async close() {
            await Promise.race([
                send("Marionette:Quit", { flags: ["eForceQuit"] }).catch(() => undefined),
                sleep(5000),
            ]);
            await Promise.race([exited, sleep(5000)]);
            child.kill();
            pages.close();
        },
        async dispose() {
            await browser.close();
            rmSync(profile, { recursive: true, force: true, maxRetries: 50, retryDelay: 100 });
        },
    };
    return browser;
};
