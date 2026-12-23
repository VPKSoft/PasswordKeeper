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

import { type Credentials, LinkError } from "./AppLink";
import { type PageAction, type PageFields, runInPage } from "./PageScript";

/** The page that the user has open. */
type CurrentPage = {
    tabId: number;
    /** The scheme, the host and the port. The rest of the address is nobody's business. */
    origin: string;
    /** The host and the port, for displaying. */
    name: string;
};

/** A frame of the page. */
type Frame = { target: chrome.scripting.InjectionTarget; fields: PageFields };

/**
 * Gets the page that the user has open.
 * @returns The page.
 */
const getCurrentPage = async (): Promise<CurrentPage> => {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    const url = URL.parse(tab?.url ?? "");
    if (tab?.id === undefined || !url || !["http:", "https:"].includes(url.protocol)) {
        throw new LinkError("not_a_site");
    }
    return { tabId: tab.id, origin: url.origin, name: url.host };
};

/** Makes sure that the user still has the same site open. */
const checkIsSame = async (page: CurrentPage) => {
    const { tabId, origin } = await getCurrentPage();
    if (tabId !== page.tabId || origin !== page.origin) {
        throw new LinkError("page_changed");
    }
};

const run = async (
    page: CurrentPage,
    target: chrome.scripting.InjectionTarget,
    action: PageAction
): Promise<Frame[]> => {
    const results = await chrome.scripting
        .executeScript({ target, func: runInPage, args: [page.origin, action] })
        .catch(() => {
            // For example the web stores don't let extensions in
            throw new LinkError("page_closed");
        });
    return results.flatMap(({ result, frameId, documentId }) =>
        result
            ? [
                  {
                      // Chrome can point out the document, so that another one loaded meanwhile gets nothing
                      target: {
                          tabId: page.tabId,
                          ...(documentId ? { documentIds: [documentId] } : { frameIds: [frameId] }),
                      },
                      fields: result,
                  },
              ]
            : []
    );
};

const look = (page: CurrentPage, action: PageAction) => run(page, { tabId: page.tabId, allFrames: true }, action);

/**
 * Fills in a login. It is asked from the app only after the page has been found to have a place for it.
 * @param page The page.
 * @param getCredentials Gets the login from the app.
 */
const fillLogin = async (page: CurrentPage, getCredentials: () => Promise<Credentials>) => {
    await checkIsSame(page);
    const frames = await look(page, { type: "look" });
    const frame = frames.find(({ fields }) => fields.password) ?? frames.find(({ fields }) => fields.userName);
    if (!frame) {
        throw new LinkError("no_fields");
    }
    const { userName, password } = await getCredentials();
    await checkIsSame(page);
    // The password isn't given to a page that asks only for the user name
    const action: PageAction = { type: "fill", userName, password: frame.fields.password ? password : "" };
    const filled = await run(page, frame.target, action);
    if (!filled.some(({ fields }) => fields.userName || fields.password)) {
        throw new LinkError("no_fields");
    }
};

/**
 * Fills in a one-time code.
 * @param page The page.
 * @param getCode Gets the code from the app.
 */
const fillCode = async (page: CurrentPage, getCode: () => Promise<string>) => {
    await checkIsSame(page);
    const frame = (await look(page, { type: "look" })).find(({ fields }) => fields.code);
    if (!frame) {
        throw new LinkError("no_code_field");
    }
    const code = await getCode();
    await checkIsSame(page);
    const filled = await run(page, frame.target, { type: "fillCode", code });
    if (!filled.some(({ fields }) => fields.code)) {
        throw new LinkError("no_code_field");
    }
};

/**
 * Reads the user name and the password that the user has typed.
 * @param page The page.
 * @returns The values, which are empty if there are none.
 */
const readLogin = async (page: CurrentPage): Promise<Credentials> => {
    await checkIsSame(page);
    const frames = await look(page, { type: "read" });
    const frame = frames.find(({ fields }) => fields.password) ?? frames.find(({ fields }) => fields.userName);
    return frame?.fields.typed ?? { userName: "", password: "" };
};

export { fillCode, fillLogin, getCurrentPage, readLogin };
export type { CurrentPage };
