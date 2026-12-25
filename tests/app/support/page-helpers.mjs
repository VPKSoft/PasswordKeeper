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
// This function runs inside the page of the app, before anything of the app itself.

/** Adds `appTest` to the window, for finding elements the way a user sees them. */
export const pageHelpers = () => {
    // Loading another page or a frame must not be given anything
    if (window.appTest || (location.hostname !== "tauri.localhost" && location.protocol !== "tauri:")) {
        return;
    }

    const isVisible = element => element.checkVisibility({ visibilityProperty: true });

    /** Finds the visible elements, optionally only those with exactly the given text. */
    const findAll = (selector, text) =>
        [...document.querySelectorAll(selector)].filter(
            element => isVisible(element) && (text === undefined || element.innerText.trim() === text)
        );

    // The last one is in the topmost popup
    const find = (selector, { text, index = -1 } = {}) => findAll(selector, text).at(index);

    /** Gets where to click an element, or nothing if a user couldn't click it at the moment. */
    const getClickPoint = (selector, options) => {
        const element = find(selector, options);
        const control = element?.closest("button, [aria-disabled]") ?? element;
        if (!element || control.disabled || control.getAttribute("aria-disabled") === "true") {
            return null;
        }
        element.scrollIntoView({ block: "nearest" });
        const { x, y, width, height } = element.getBoundingClientRect();
        const point = [x + width / 2, y + height / 2];
        const top = document.elementFromPoint(...point);
        return top && (control.contains(top) || top.contains(element)) ? point : null;
    };

    /** Selects the contents of a field, so that typing replaces them. */
    const focusField = (selector, options) => {
        const element = find(selector, options);
        element?.focus();
        element?.select?.();
        return document.activeElement === element && element !== undefined;
    };

    // Commands that would open something outside of the page get their answer from the test
    const answers = { "plugin:dialog|open": null, "plugin:dialog|save": null, "plugin:shell|open": null };
    const asked = [];
    const { fetch } = window;
    window.fetch = (resource, options) => {
        const url = new URL(resource instanceof Request ? resource.url : resource, location.href);
        const command = decodeURIComponent(url.pathname.slice(1));
        if (url.hostname !== "ipc.localhost" || !(command in answers)) {
            return fetch(resource, options);
        }
        const { body } = options;
        asked.push({ command, args: JSON.parse(typeof body === "string" ? body : new TextDecoder().decode(body)) });
        const headers = { "Content-Type": "application/json", "Tauri-Response": "ok" };
        return Promise.resolve(new Response(JSON.stringify(answers[command]), { headers }));
    };

    const violations = [];
    document.addEventListener("securitypolicyviolation", event =>
        violations.push(`${event.effectiveDirective} ${event.blockedURI}`)
    );

    // Cleaning a note first parses it in a document that is never displayed. See the test of the notes
    const parsed = [];
    const { parseFromString } = DOMParser.prototype;
    DOMParser.prototype.parseFromString = function (html, type) {
        parsed.push(String(html));
        return parseFromString.call(this, html, type);
    };

    window.appTest = { answers, asked, find, findAll, focusField, getClickPoint, isVisible, parsed, violations };
};
