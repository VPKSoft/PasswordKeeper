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
// A test file is one scenario: its steps continue from each other in the same running app.

import { basename, join } from "node:path";
import { after, test } from "node:test";
import { deleteAppData, startApp } from "./app.mjs";
import { outputFolder } from "./paths.mjs";
import { startServer } from "./server.mjs";

/**
 * Starts the server and the app for the tests of a file, and stops them in the end.
 * @param url The `import.meta.url` of the file.
 * @param prepare Gets the server and the apps before the first step.
 * @param appCount How many copies of the app to start.
 * @returns A function for adding a step. The steps after a failed one are skipped, as they would fail because of it.
 */
export const scenario = (url, prepare, appCount = 1) => {
    const name = basename(url, ".test.mjs");
    const apps = [];
    const atEnd = [];
    let server;
    let failed = false;

    const saveScreenshots = async step => {
        for (const [i, app] of apps.entries()) {
            const file = join(outputFolder, `${name}-${step.replaceAll(/[^\w]+/g, "-")}-${i + 1}.png`);
            await app.screenshot(file).catch(() => undefined);
        }
    };

    after(async () => {
        for (const action of atEnd) {
            await action();
        }
        for (const app of apps) {
            await app.dispose();
        }
        await server?.dispose();
        deleteAppData();
    });

    const step = (stepName, action) =>
        test(stepName, async context => {
            if (failed) {
                context.skip("an earlier step failed");
                return;
            }
            try {
                await action();
            } catch (error) {
                failed = true;
                await saveScreenshots(stepName);
                throw error;
            }
        });

    step("starting", async () => {
        deleteAppData();
        server = await startServer();
        for (let i = 0; i < appCount; i++) {
            apps.push(await startApp());
        }
        await prepare({
            server,
            apps,
            app: apps[0],
            /** Adds something to do in the end, before the apps are stopped. */
            onEnd: action => atEnd.push(action),
        });
    });

    return step;
};
