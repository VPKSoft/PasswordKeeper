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
// Controls the app on Linux with WebDriver, the only way to control WebKitGTK. Offers what the tests use of the Chrome
// DevTools Protocol, see `devtools.mjs`. The errors in the console of the page can't be read.

import { getFreePort, isRunning, start, stop, waitFor } from "./processes.mjs";

/** The WebDriver element ID in the answers of the driver. */
const elementKey = "element-6066-11e4-a52e-4f735466cecf";

/**
 * Starts the app and connects to its page.
 * @param program The path of the app.
 * @param env The environment variables of the app.
 */
export const startWithWebDriver = async (program, env) => {
    const port = await getFreePort();
    const driver = start("WebKitWebDriver", [`--port=${port}`], {
        env: { ...env, TAURI_WEBVIEW_AUTOMATION: "true" },
    });
    const request = async (method, path, body) => {
        const response = await fetch(`http://127.0.0.1:${port}${path}`, {
            method,
            ...(body && { body: JSON.stringify(body), headers: { "Content-Type": "application/json" } }),
        });
        const { value } = await response.json();
        if (!response.ok) {
            throw new Error(`${value.error}: ${value.message}`);
        }
        return value;
    };
    await waitFor("WebKitWebDriver", async () => (await request("GET", "/status")).ready);
    const { sessionId } = await request("POST", "/session", {
        capabilities: { alwaysMatch: { "webkitgtk:browserOptions": { binary: program, args: [] } } },
    });
    const call = (method, path, body) => request(method, `/session/${sessionId}${path}`, body);

    const evaluate = async expression => {
        const script = `
            const done = arguments[arguments.length - 1];
            (async () => (${expression}))().then(
                value => done(JSON.stringify({ value })),
                error => done(JSON.stringify({ error: String(error?.stack || error) + " " + String(error) }))
            );`;
        const { value, error } = JSON.parse(await call("POST", "/execute/async", { script, args: [] }));
        if (error) {
            throw new Error(error);
        }
        return value;
    };
    const toExpression = (action, args) =>
        `(${action})(${args.map(arg => JSON.stringify(arg) ?? "undefined").join(", ")})`;
    const run = (action, ...args) => evaluate(toExpression(action, args));
    const check = (action, ...args) => evaluate(`Boolean(${toExpression(action, args)})`);

    const mouse = action =>
        call("POST", "/actions", {
            actions: [{ type: "pointer", id: "mouse", parameters: { pointerType: "mouse" }, actions: [action] }],
        });
    const newPageScripts = [];
    const commands = {
        "Input.dispatchMouseEvent": ({ type, x, y }) =>
            mouse(
                {
                    mouseMoved: { type: "pointerMove", duration: 0, x: Math.round(x), y: Math.round(y) },
                    mousePressed: { type: "pointerDown", button: 0 },
                    mouseReleased: { type: "pointerUp", button: 0 },
                }[type]
            ),
        "Input.insertText": async ({ text }) => {
            const element = await call("GET", "/element/active");
            await call("POST", `/element/${element[elementKey]}/value`, { text });
        },
        "Page.addScriptToEvaluateOnNewDocument": async ({ source }) => {
            newPageScripts.push(source);
        },
        "Page.reload": async () => {
            await call("POST", "/refresh", {});
            for (const source of newPageScripts) {
                await evaluate(source);
            }
        },
        "Page.captureScreenshot": async () => ({ data: await call("GET", "/screenshot") }),
    };
    // The others only prepare WebView2
    const send = async (method, params = {}) => await commands[method]?.(params);

    const page = { send, run, check, problems: [], close: () => undefined };
    const dispose = async () => {
        if (isRunning(driver)) {
            // Closes the app too
            await request("DELETE", `/session/${sessionId}`).catch(() => undefined);
        }
        await stop(driver);
    };
    return { child: driver, page, dispose };
};
