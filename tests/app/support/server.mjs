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
// The real server with the test database.

import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { get } from "node:https";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { forgetAccountKeys, hasAccountKeys } from "./credentials.mjs";
import { connectionString, emptyDatabase } from "./database.mjs";
import { serverProgram, serverProject } from "./paths.mjs";
import { getFreePort, start, stop, waitFor } from "./processes.mjs";

/** The master password of every test user. */
export const password = "correct horse battery";

const setupCodePattern = /setup code ([0-9A-Z-]+)/;
const serverCodePattern = /server code ([0-9A-Z-]+)/;

/** Tells if the server is ready. Fails if it doesn't answer with its own certificate. */
const isReady = (address, keyFolder) =>
    new Promise((resolve, reject) => {
        const ca = readFileSync(join(keyFolder, "server.crt"));
        get(`${address}/health/ready`, { ca }, response => {
            response.resume();
            resolve(response.statusCode === 200);
        }).on("error", reject);
    });

/**
 * Starts the server with an empty database.
 * @returns The address and the setup code of the server, and the functions to use it.
 */
export const startServer = async () => {
    await emptyDatabase();
    let port = await getFreePort();
    // The app would save its account keys over the earlier ones
    while (hasAccountKeys(port)) {
        port = await getFreePort();
    }
    const address = `https://localhost:${port}`;
    const keyFolder = mkdtempSync(join(tmpdir(), "password-keeper-test-"));
    const child = start("dotnet", [serverProgram], {
        cwd: serverProject,
        env: {
            ...process.env,
            ConnectionStrings__PasswordKeeper: connectionString,
            ASPNETCORE_ENVIRONMENT: "Production",
            ASPNETCORE_URLS: address,
            ServerKey__Folder: keyFolder,
        },
    });
    try {
        await waitFor(
            "the server",
            async () => (await isReady(address, keyFolder)) && setupCodePattern.test(child.output),
            60_000
        );
    } catch (error) {
        await stop(child);
        rmSync(keyFolder, { recursive: true });
        throw new Error(`${error.message}\n${child.output}`);
    }
    return {
        address,
        host: address.replace("https://", ""),
        setupCode: child.output.match(setupCodePattern)[1],
        serverCode: child.output.match(serverCodePattern)[1],
        /** The self-signed certificate and its key, which the web pages of the tests can use too. */
        certificate: {
            cert: readFileSync(join(keyFolder, "server.crt")),
            key: readFileSync(join(keyFolder, "server.key")),
        },
        /** Stops the server, but keeps what the app has saved about it. */
        stop: () => stop(child),
        /** Stops the server and deletes the account keys the app has saved for it. */
        dispose: async () => {
            await stop(child);
            rmSync(keyFolder, { recursive: true });
            forgetAccountKeys(port);
        },
    };
};
