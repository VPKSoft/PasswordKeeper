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

import { invoke } from "@tauri-apps/api/core";
import { type UnlistenFn, listen } from "@tauri-apps/api/event";
import type { Passkey } from "../../types/PasswordEntry";

/** A browser that the user has accepted. */
type PairedBrowser = {
    id: string;
    name: string;
    /** When the browser was accepted, in milliseconds since 1970. */
    pairedAt: number;
    /** When the extension was last opened, in milliseconds since 1970. */
    usedAt: number;
};

/** A browser that waits until the user accepts it. */
type WaitingBrowser = {
    id: string;
    name: string;
    /** The code that the extension also shows. */
    code: string;
};

/** The state of the connection to the browser extension. */
type BrowserStatus = {
    /** A value indicating whether this version of the app has the feature. */
    isAvailable: boolean;
    /** A value indicating whether the user has turned the feature on. */
    isEnabled: boolean;
    browsers: PairedBrowser[];
    waiting: WaitingBrowser[];
};

/** A login that the user wants to save from a browser. */
type BrowserLogin = {
    /** The name for a new entry. */
    name: string;
    /** The address of the site. */
    site: string;
    userName: string;
    password: string;
    /** The identifier of the login with the same site and user name, if there is one. */
    entryId: string | null;
};

/** A new passkey. The page gets it only after it has been saved. */
type BrowserPasskey = {
    /** The name for a new entry. */
    name: string;
    /** The address of the site. */
    site: string;
    passkey: Passkey;
    /** The identifier of the login with the same site and user name, if there is one. */
    entryId: string | null;
    /** When the page stops waiting, in milliseconds since 1970. */
    endsAt: number;
};

/** Something the browser extension has done. */
type BrowserEvent =
    | { type: "changed" }
    | { type: "saved" }
    | { type: "passkey" }
    | {
          type: "given";
          browser: string;
          site: string;
          what: "login" | "code" | "passkey";
      };

/** The commands of the backend. They fail with the same kind of errors as those of the server. */
const browserCommands = {
    status: () => invoke<BrowserStatus>("browser_status"),
    setEnabled: (isEnabled: boolean) => invoke<BrowserStatus>("browser_set_enabled", { isEnabled }),
    answer: (id: string, isAccepted: boolean) => invoke<BrowserStatus>("browser_answer", { id, isAccepted }),
    remove: (id: string) => invoke<BrowserStatus>("browser_remove", { id }),
    /** Gets the login that waits for saving. It is given only once. */
    takeLogin: () => invoke<BrowserLogin | null>("browser_take_login"),
    /** Gets the passkey that waits for saving. It is given only once. */
    takePasskey: () => invoke<BrowserPasskey | null>("browser_take_passkey"),
    /** Tells if the page still waits for the passkey. */
    isPasskeyWaited: (id: string) => invoke<boolean>("browser_is_passkey_waited", { id }),
    /** Tells the page whether the passkey was saved. Gives `false` if the page no longer waits for it. */
    answerPasskey: (id: string, isSaved: boolean) => invoke<boolean>("browser_answer_passkey", { id, isSaved }),
    listen: (onEvent: (event: BrowserEvent) => void): Promise<UnlistenFn> =>
        listen<BrowserEvent>("browser", ({ payload }) => onEvent(payload)),
};

export { browserCommands };
export type { BrowserEvent, BrowserLogin, BrowserPasskey, BrowserStatus };
