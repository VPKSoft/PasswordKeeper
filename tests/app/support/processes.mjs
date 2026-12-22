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
// Starting and stopping programs. Only those started here are ever stopped.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:net";

const started = new Set();

// Nothing is left running if a test file ends early
process.on("exit", () => {
    for (const child of started) {
        child.kill();
    }
});
for (const signal of ["SIGINT", "SIGTERM", "SIGBREAK"]) {
    process.on(signal, () => process.exit(1));
}

export const sleep = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));

/**
 * Waits until an action gives something else than a false value.
 * @param what What is waited for, for the error message.
 * @param action The action. An error means that it isn't ready yet.
 * @param timeout The time to wait in milliseconds.
 * @returns The value.
 */
export const waitFor = async (what, action, timeout = 10_000) => {
    const end = Date.now() + timeout;
    let lastError;
    do {
        try {
            const value = await action();
            if (value) {
                return value;
            }
            lastError = undefined;
        } catch (error) {
            lastError = error;
        }
        await sleep(100);
    } while (Date.now() < end);
    throw new Error(`Waited for: ${what}${lastError ? ` (${lastError.message})` : ""}`);
};

/**
 * Starts a program that runs until it is stopped.
 * @returns The process, with everything it has written in `output`.
 */
export const start = (command, args, options) => {
    const child = spawn(command, args, { ...options, stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
    child.output = "";
    for (const stream of [child.stdout, child.stderr]) {
        stream.setEncoding("utf8").on("data", text => {
            child.output += text;
        });
    }
    started.add(child);
    child.once("error", error => {
        child.output += error.message;
    });
    child.once("exit", () => started.delete(child));
    return child;
};

export const isRunning = child => child.pid !== undefined && child.exitCode === null && child.signalCode === null;

export const stop = async child => {
    if (child && isRunning(child)) {
        const exited = once(child, "exit");
        child.kill();
        await exited;
    }
};

/** Gets a port that nothing uses at the moment. */
export const getFreePort = async () => {
    const server = createServer().listen(0, "127.0.0.1");
    await once(server, "listening");
    const { port } = server.address();
    server.close();
    await once(server, "close");
    return port;
};
