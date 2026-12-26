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

import { getBrowserKey, getPublicKey, signChallenge } from "./BrowserKey";
import type { PasskeyRequest, PasskeyResponse } from "./PasskeyPage";

/** The name of the host program. The build sets it. */
declare const __HOST_NAME__: string;

/** The version of the messages. */
const protocol = 1;

/** The app answers at once, so waiting longer means that something is wrong. */
const answerTime = 15_000;

/** The app waits for the user for five minutes when a passkey is saved. */
const savingTime = 6 * 60_000;

/** The state of the app for a browser that has been accepted. */
type AppState = "signedOut" | "locked" | "unlocked";

/** The answer after signing in to the app. */
type Welcome = {
    /** A value indicating whether the user has accepted this browser in the app. */
    isPaired: boolean;
    state?: AppState;
    /** The code to compare, if this browser is waiting until the user accepts it. */
    code?: string;
    /** A value indicating whether the app has passkeys. Those before version 1.2.0 don't tell this. */
    hasPasskeys?: boolean;
};

/** A login of the open site, without its password. */
type FoundLogin = {
    id: string;
    name: string;
    userName: string;
    isShared: boolean;
    /** A value indicating whether the login has one-time codes. */
    hasCode: boolean;
};

/** A passkey of the open site. */
type FoundPasskey = {
    /** The identifier of the login that has the passkey. */
    id: string;
    passkeyId: string;
    /** The name of the login. */
    name: string;
    userName: string;
    isShared: boolean;
    /** When it was created, in milliseconds since 1970, or zero if that isn't known. */
    createdAt: number;
};

/** The values to fill in. */
type Credentials = {
    userName: string;
    password: string;
};

/** Something failed. There is a localized text `error_<code>` for each code. */
class LinkError extends Error {
    constructor(readonly code: string) {
        super(code);
    }
}

/**
 * Gets the code of an error.
 * @param error The error.
 * @returns The code.
 */
const toCode = (error: unknown) => (error instanceof LinkError ? error.code : "failed");

/** The connection to the app through the host program. It lasts as long as the popup is open. */
class AppLink {
    private readonly port = chrome.runtime.connectNative(__HOST_NAME__);
    private waiting?: { resolve: (answer: unknown) => void; reject: (error: LinkError) => void };
    private queue: Promise<unknown> = Promise.resolve();
    private isClosed = false;

    constructor() {
        this.port.onMessage.addListener(answer => {
            if (typeof answer?.error === "string") {
                this.waiting?.reject(new LinkError(answer.error));
            } else {
                this.waiting?.resolve(answer);
            }
        });
        this.port.onDisconnect.addListener(() => {
            // Reading the error tells the browser that it has been noticed. The host program isn't installed, or it ended
            void chrome.runtime.lastError;
            this.close();
        });
    }

    /** Closes the connection. */
    close() {
        this.isClosed = true;
        this.port.disconnect();
        this.waiting?.reject(new LinkError("no_connection"));
    }

    /** Sends a message and waits for the answer. The answers have no numbers, so only one message waits at a time. */
    private ask<T>(message: object, time = answerTime): Promise<T> {
        const send = () =>
            new Promise<T>((resolve, reject) => {
                if (this.isClosed) {
                    reject(new LinkError("no_connection"));
                    return;
                }
                // Another answer could still come, so the connection can't be used after this
                const timer = setTimeout(() => this.close(), time);
                const finish = () => {
                    clearTimeout(timer);
                    this.waiting = undefined;
                };
                this.waiting = {
                    resolve: answer => {
                        finish();
                        resolve(answer as T);
                    },
                    reject: error => {
                        finish();
                        reject(error);
                    },
                };
                this.port.postMessage(message);
            });
        const result = this.queue.then(send, send);
        this.queue = result.catch(() => undefined);
        return result;
    }

    /** Proves to the app which browser this is. */
    async signIn(): Promise<Welcome> {
        const keys = await getBrowserKey();
        const key = await getPublicKey(keys);
        const { challenge } = await this.ask<{ challenge: string }>({ type: "hello", protocol, key });
        return await this.ask({ type: "prove", signature: await signChallenge(keys, challenge) });
    }

    /** Asks the user to accept this browser in the app. */
    pair = (name: string) => this.ask<{ code: string }>({ type: "pair", name });

    /** Finds the logins of a site. */
    find = async (address: string) => (await this.ask<{ logins: FoundLogin[] }>({ type: "find", address })).logins;

    /** Gets the login that the user chose. */
    get = (id: string, address: string) => this.ask<Credentials>({ type: "get", id, address });

    /** Gets the current one-time code of the login that the user chose. */
    getCode = async (id: string, address: string) =>
        (await this.ask<{ code: string }>({ type: "code", id, address })).code;

    /** Sends a login to the app, where the user finishes saving it. */
    save = (address: string, { userName, password }: Credentials) =>
        this.ask<unknown>({ type: "save", address, userName, password });

    /** Finds the passkeys that the page accepts. */
    findPasskeys = async (address: string, { rpId, allowed }: PasskeyRequest & { action: "get" }) =>
        (await this.ask<{ passkeys: FoundPasskey[] }>({ type: "findPasskeys", address, rpId, allowed })).passkeys;

    /** Signs in with the passkey that the user chose. */
    signInWithPasskey = (address: string, { rpId, challenge }: PasskeyRequest, { id, passkeyId }: FoundPasskey) =>
        this.ask<PasskeyResponse>({ type: "usePasskey", address, rpId, id, passkeyId, challenge });

    /** Creates a passkey. The answer comes when the user has saved it in the app, which must happen in the given time. */
    createPasskey = (
        address: string,
        { action, timeout, ...values }: PasskeyRequest & { action: "create" },
        waitTime: number
    ) => this.ask<PasskeyResponse>({ ...values, type: "createPasskey", address, waitTime }, savingTime);
}

export { AppLink, LinkError, toCode };
export type { Credentials, FoundLogin, FoundPasskey, Welcome };
