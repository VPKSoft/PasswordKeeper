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
// The web pages that the browsers of the tests open, and what the tests do in the popup of the extension.

import { once } from "node:events";
import { createServer as createHttpServer } from "node:http";
import { createServer } from "node:https";
import { connect } from "node:net";
import { waitFor } from "./processes.mjs";

/**
 * Starts the web pages.
 * @param certificate The certificate for the encrypted pages.
 * @param getPage Gets the HTML of a page by its path. The same pages are on every site.
 */
export const startPages = async (certificate, getPage) => {
    const answer = (request, response) => {
        const html = getPage(new URL(request.url, "https://localhost").pathname);
        response.writeHead(html === undefined ? 404 : 200, { "Content-Type": "text/html; charset=utf-8" });
        response.end(html);
    };
    const servers = [createServer(certificate, answer), createHttpServer(answer)];
    // The second one is also a proxy for Firefox, which can't be told where the addresses lead. It leads all of them here
    servers[1].on("connect", (_, socket, head) => {
        const page = connect(servers[0].address().port, "127.0.0.1", () => {
            socket.write("HTTP/1.1 200 OK\r\n\r\n");
            page.write(head);
            page.pipe(socket).pipe(page);
        });
        page.on("error", () => socket.destroy());
        socket.on("error", () => page.destroy());
    });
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
 * Gets what a user can do in the popup, and waits until it displays something.
 * @param run Runs a function in the popup.
 */
export const usePopup = async run => {
    await waitFor("the popup to be ready", () =>
        run(() => document.querySelector("main")?.getAttribute("aria-busy") === "false")
    );
    const text = () => run(() => document.body.innerText);
    return {
        run,
        text,
        waitForText: expected =>
            waitFor(`the text ${expected} in the popup`, async () => (await text()).includes(expected)),
        /** The names of the logins. */
        logins: () => run(() => [...document.querySelectorAll(".login span")].map(({ innerText }) => innerText)),
        click: name =>
            run(wanted => {
                const button = [...document.querySelectorAll("button")].find(
                    ({ innerText }) => innerText.split("\n")[0] === wanted
                );
                if (!button) {
                    throw new Error(`There is no button ${wanted}.`);
                }
                button.click();
            }, name),
    };
};
