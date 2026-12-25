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

// Runs when a page asks for a passkey or changes. It remembers nothing, as the browser stops it when it isn't needed.

import { preparePage } from "./PasskeyPage";

const windowSize = { width: 380, height: 420 };

chrome.runtime.onMessage.addListener((message, { tab, frameId }, sendResponse) => {
    if (message?.type === "passkey" && typeof message.id === "string" && tab?.id !== undefined && frameId === 0) {
        // The window asks the page for the rest, and the browser for the address of the page
        const query = new URLSearchParams({ tab: String(tab.id), id: message.id });
        const url = chrome.runtime.getURL(`passkey.html?${query}`);
        chrome.windows.create({ url, type: "popup", ...windowSize }).then(
            () => sendResponse(true),
            () => sendResponse(false)
        );
        // The answer comes later
        return true;
    }
});

// In Chrome the access lasts while the user stays on the same site, and the button can be on the next page. The address is
// there only when there is access
chrome.tabs.onUpdated.addListener((tabId, { status }, { url }) => {
    if (status === "loading" && url?.startsWith("https://")) {
        preparePage(tabId, new URL(url).origin).catch(() => undefined);
    }
});
