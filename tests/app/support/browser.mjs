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

// A real browser with the extension, and the web pages it opens. Nothing goes to the Internet: every address leads to the
// pages here.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { createServer as createHttpServer } from "node:http";
import { createServer } from "node:https";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { testExtension } from "./paths.mjs";
import { sleep, waitFor } from "./processes.mjs";

const programs = {
    chrome: ["Google", "Chrome", "Application", "chrome.exe"],
    edge: ["Microsoft", "Edge", "Application", "msedge.exe"],
};

const findProgram = name => {
    const folders = [process.env.ProgramFiles, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA];
    const found = folders.map(folder => join(folder ?? "", ...programs[name])).find(existsSync);
    if (!found) {
        throw new Error(`The browser ${name} isn't installed.`);
    }
    return found;
};

/**
 * Starts the web pages.
 * @param certificate The certificate for the encrypted pages.
 * @param getPage Gets the HTML of a page by its path. The same pages are on every site.
 */
const startPages = async (certificate, getPage) => {
    const answer = (request, response) => {
        const html = getPage(new URL(request.url, "https://localhost").pathname);
        response.writeHead(html === undefined ? 404 : 200, { "Content-Type": "text/html; charset=utf-8" });
        response.end(html);
    };
    const servers = [createServer(certificate, answer), createHttpServer(answer)];
    for (const server of servers) {
        await once(server.listen(0, "127.0.0.1"), "listening");
    }
    return {
        ports: servers.map(server => server.address().port),
        close: () => {
            for (const server of servers) {
                server.close();
                server.closeAllConnections();
            }
        },
    };
};

/**
 * Starts a browser with a new profile and the extension.
 * @param certificate The certificate for the encrypted pages.
 * @param getPage Gets the HTML of a page by its path.
 * @param name The browser: `chrome` or `edge`.
 */
export const startBrowser = async (certificate, getPage, name = process.env.TEST_BROWSER ?? "chrome") => {
    const pages = await startPages(certificate, getPage);
    const [securePort, port] = pages.ports;
    const profile = mkdtempSync(join(tmpdir(), "password-keeper-browser-test-"));
    const child = spawn(
        findProgram(name),
        [
            "--headless=new",
            `--user-data-dir=${profile}`,
            "--remote-debugging-pipe",
            // Loading and opening an extension with the debugging protocol needs this
            "--enable-unsafe-extension-debugging",
            "--ignore-certificate-errors",
            // The accounts of the user must not get into the test profile either
            `--host-resolver-rules=MAP *:443 127.0.0.1:${securePort}, MAP *:80 127.0.0.1:${port}, MAP * ~NOTFOUND`,
            "--no-proxy-server",
            "--disable-sync",
            "--allow-browser-signin=false",
            "--disable-background-networking",
            // The first one would open the unencrypted pages encrypted
            "--disable-features=HttpsUpgrades,HttpsFirstBalancedMode,HttpsFirstBalancedModeAutoEnable,msForceBrowserSignIn,msImplicitSignin",
            "--no-first-run",
            "--no-default-browser-check",
            "--lang=en",
            "about:blank",
        ],
        { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] }
    );
    const exited = once(child, "exit");
    process.once("exit", () => child.kill());

    let lastId = 0;
    let received = "";
    const waiting = new Map();
    const [, , , input, output] = child.stdio;
    input.on("error", () => undefined);
    output.setEncoding("utf8").on("data", text => {
        const messages = (received + text).split("\0");
        received = messages.pop();
        for (const { id, result, error } of messages.map(message => JSON.parse(message))) {
            const request = waiting.get(id);
            waiting.delete(id);
            error ? request?.reject(new Error(error.message)) : request?.resolve(result);
        }
    });
    child.once("exit", () => {
        for (const { reject } of waiting.values()) {
            reject(new Error("The browser closed."));
        }
    });
    const send = (method, params = {}, sessionId = undefined) =>
        new Promise((resolve, reject) => {
            waiting.set(++lastId, { resolve, reject });
            input.write(`${JSON.stringify({ id: lastId, method, params, sessionId })}\0`);
        });

    const findTarget = async (type, isRight) =>
        (await send("Target.getTargets", { filter: [{ type }] })).targetInfos.find(({ url }) => isRight(url));

    /** Attaches to a page, and gives a function for running others in it. */
    const attach = async ({ targetId }) => {
        const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
        const run = async (action, ...args) => {
            const { result, exceptionDetails } = await send(
                "Runtime.evaluate",
                {
                    expression: `(${action})(${args.map(arg => JSON.stringify(arg)).join(", ")})`,
                    awaitPromise: true,
                    returnByValue: true,
                    // Like a click of the user
                    userGesture: true,
                },
                sessionId
            );
            if (exceptionDetails) {
                throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
            }
            return result.value;
        };
        return { targetId, run, send: (method, params) => send(method, params, sessionId) };
    };

    const { id: extensionId } = await send("Extensions.loadUnpacked", { path: join(testExtension, "chromium") });
    const isPopup = url => url === `chrome-extension://${extensionId}/popup.html`;
    const tab = await waitFor("the tab", () => findTarget("tab", url => url === "about:blank"));
    const page = await attach(await findTarget("page", url => url === "about:blank"));
    await page.send("Page.enable");

    const browser = {
        profile,
        /** Runs a function in the open page. */
        run: page.run,
        async open(url) {
            await browser.closePopup();
            const { errorText } = await page.send("Page.navigate", { url });
            if (errorText) {
                throw new Error(`${url}: ${errorText}`);
            }
            await waitFor(url, () =>
                page.run(address => location.href === address && document.readyState === "complete", url)
            );
        },
        isPopupOpen: async () => (await findTarget("page", isPopup)) !== undefined,
        async closePopup() {
            const popup = await findTarget("page", isPopup);
            if (popup) {
                await send("Target.closeTarget", { targetId: popup.targetId });
                await waitFor("the popup to close", async () => !(await browser.isPopupOpen()));
            }
        },
        /** Opens the extension like its button does, and waits until it displays something. */
        async openPopup() {
            await browser.closePopup();
            await send("Extensions.triggerAction", { id: extensionId, targetId: tab.targetId });
            const popup = await attach(await waitFor("the popup", () => findTarget("page", isPopup)));
            const text = () => popup.run(() => document.body.innerText);
            const waitForText = expected =>
                waitFor(`the text ${expected} in the popup`, async () => (await text()).includes(expected));
            await waitFor("the popup to be ready", () =>
                popup.run(() => document.querySelector("main")?.getAttribute("aria-busy") === "false")
            );
            return {
                run: popup.run,
                text,
                waitForText,
                /** The names of the logins. */
                logins: () => popup.run(() => [...document.querySelectorAll(".login span")].map(e => e.innerText)),
                click: name =>
                    popup.run(wanted => {
                        const button = [...document.querySelectorAll("button")].find(
                            ({ innerText }) => innerText.split("\n")[0] === wanted
                        );
                        if (!button) {
                            throw new Error(`There is no button ${wanted}.`);
                        }
                        button.click();
                    }, name),
            };
        },
        /** Closes the browser, but keeps its profile. */
        async close() {
            pages.close();
            await Promise.race([send("Browser.close").catch(() => undefined), sleep(2000)]);
            await Promise.race([exited, sleep(5000)]);
            child.kill();
        },
        async dispose() {
            await browser.close();
            rmSync(profile, { recursive: true, force: true, maxRetries: 50, retryDelay: 100 });
        },
    };
    return browser;
};
