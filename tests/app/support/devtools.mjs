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
// Connects to the debugging port of WebView2 with the Chrome DevTools Protocol.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { waitFor } from "./processes.mjs";

/**
 * Connects to the page of the app.
 * @param dataFolder The data folder of WebView2, where it writes its debugging port.
 * @returns The functions to use the page, and the errors it has written to the console.
 */
export const connect = async dataFolder => {
    const portFile = join(dataFolder, "EBWebView", "DevToolsActivePort");
    const page = await waitFor(
        "the window of the app",
        async () => {
            const [port] = readFileSync(portFile, "utf8").split("\n");
            const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
            return pages.find(
                ({ type, url }) => type === "page" && URL.parse(url)?.origin === "http://tauri.localhost"
            );
        },
        60_000
    );
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
        socket.addEventListener("open", resolve, { once: true });
        socket.addEventListener("error", () => reject(new Error("The page can't be debugged.")), { once: true });
    });

    let lastId = 0;
    const waiting = new Map();
    const problems = [];
    socket.addEventListener("message", ({ data }) => {
        const { id, method, params, result, error } = JSON.parse(data);
        if (id) {
            const { resolve, reject } = waiting.get(id);
            waiting.delete(id);
            error ? reject(new Error(error.message)) : resolve(result);
        } else if (method === "Runtime.exceptionThrown") {
            const { exception, text } = params.exceptionDetails;
            problems.push(exception?.description ?? text);
        } else if (method === "Runtime.consoleAPICalled" && ["error", "warning"].includes(params.type)) {
            problems.push(params.args.map(({ value, description }) => value ?? description).join(" "));
        }
    });
    socket.addEventListener("close", () => {
        for (const { reject } of waiting.values()) {
            reject(new Error("The app closed."));
        }
        waiting.clear();
    });

    const send = (method, params = {}) =>
        new Promise((resolve, reject) => {
            if (socket.readyState !== WebSocket.OPEN) {
                reject(new Error("The app has closed."));
                return;
            }
            waiting.set(++lastId, { resolve, reject });
            socket.send(JSON.stringify({ id: lastId, method, params }));
        });

    const evaluate = async expression => {
        const { result, exceptionDetails } = await send("Runtime.evaluate", {
            expression,
            awaitPromise: true,
            returnByValue: true,
        });
        if (exceptionDetails) {
            throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
        }
        return result.value;
    };

    const toExpression = (action, args) =>
        `(${action})(${args.map(arg => JSON.stringify(arg) ?? "undefined").join(", ")})`;

    /**
     * Runs a function in the page.
     * @param action The function. It can't use anything outside of itself, except its arguments and `appTest`.
     * @param args The arguments. They must be possible to convert to JSON.
     */
    const run = (action, ...args) => evaluate(toExpression(action, args));

    /** Tells if a function in the page gives something, such as an element, which can't be returned as it is. */
    const check = (action, ...args) => evaluate(`Boolean(${toExpression(action, args)})`);

    return { send, run, check, problems, close: () => socket.close() };
};
