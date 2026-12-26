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

/** What the page asks for. The binary values are in Base64 for addresses. */
type PasskeyRequest = {
    challenge: string;
    /** The site of the passkey, if the page tells it. */
    rpId?: string;
    /** How long the page waits, in milliseconds, if it tells that. */
    timeout?: number;
} & (
    | { action: "create"; userId: string; userName: string; excluded: string[] }
    /** An empty list allows all of the passkeys of the site. */
    | { action: "get"; allowed: string[] }
);

/** What the app gives for the page. */
type PasskeyResponse = Record<string, string> & { id: string };

/** The answer to the page. */
type PasskeyAnswer =
    | { type: "done"; response: PasskeyResponse }
    /** The browser asks for a passkey in its own way, like without the extension. */
    | { type: "useBrowser" }
    /** The name of the error is one that the standard has. */
    | { type: "failed"; error: "NotAllowedError" | "InvalidStateError" };

/** What the window of the extension gets from the page. */
type AskedPasskey = {
    origin: string;
    request: PasskeyRequest;
    /** When the page stops waiting, in milliseconds since 1970. */
    endsAt: number;
};

/**
 * Runs in the page, separated from its scripts, and passes the requests of the page to the window of the extension. The
 * browser copies only this function there, so it can't use anything outside of itself.
 *
 * The page can send anything here, but it gets only what it could ask for with its own passkey functions.
 * @param expected The origin of the page that the user opened the extension on.
 */
const passRequests = (expected: string) => {
    const page = globalThis as typeof globalThis & { passwordKeeperPasskeys?: boolean };
    if (page.passwordKeeperPasskeys || window.origin !== expected || window !== window.top) {
        return;
    }
    page.passwordKeeperPasskeys = true;
    /** The request that waits for the user. There is only one at a time, like in the browser itself. */
    let waiting: { id: string; request: PasskeyRequest; endsAt: number; port?: chrome.runtime.Port } | undefined;
    let hasAsked = false;

    const answer = (id: string, value: PasskeyAnswer) =>
        window.postMessage({ passwordKeeperAnswer: { id, value } }, expected);

    window.addEventListener("message", ({ source, data }) => {
        if (source !== window) {
            return;
        }
        const cancelled = data?.passwordKeeperCancel;
        if (waiting && waiting.id === cancelled) {
            // The window closes when the connection does
            waiting.port?.disconnect();
            waiting = undefined;
        }
        const asked = data?.passwordKeeperRequest;
        if (typeof asked?.id !== "string" || typeof asked.request !== "object") {
            return;
        }
        // The page may ask once by itself, but it must not open windows again and again
        if (waiting || (hasAsked && !navigator.userActivation.isActive)) {
            answer(asked.id, { type: "failed", error: "NotAllowedError" });
            return;
        }
        hasAsked = true;
        // The site no longer accepts the passkey after its time. The limits are those of Chrome and the app
        const wanted = asked.request.timeout;
        const time = Number.isFinite(wanted) ? Math.min(Math.max(wanted, 10_000), 300_000) : 300_000;
        const started = { id: asked.id, request: asked.request, endsAt: Date.now() + time };
        waiting = started;
        setTimeout(() => {
            if (waiting === started) {
                // The window closes when the connection does
                waiting.port?.disconnect();
                waiting = undefined;
                answer(started.id, { type: "failed", error: "NotAllowedError" });
            }
        }, time);
        // This fails if the extension has been updated or removed meanwhile
        const leaveToBrowser = () => {
            waiting = undefined;
            answer(asked.id, { type: "useBrowser" });
        };
        try {
            chrome.runtime
                .sendMessage({ type: "passkey", id: asked.id })
                .then(isOpen => isOpen !== true && leaveToBrowser(), leaveToBrowser);
        } catch {
            leaveToBrowser();
        }
    });

    chrome.runtime.onConnect.addListener(port => {
        const current = waiting;
        if (!current || current.id !== port.name || current.port) {
            port.disconnect();
            return;
        }
        current.port = port;
        const finish = (value: PasskeyAnswer) => {
            if (waiting === current) {
                waiting = undefined;
                answer(current.id, value);
            }
        };
        port.onMessage.addListener(finish);
        // The user closed the window
        port.onDisconnect.addListener(() => finish({ type: "failed", error: "NotAllowedError" }));
        const { request, endsAt } = current;
        port.postMessage({ origin: window.origin, request, endsAt } satisfies AskedPasskey);
    });
};

/**
 * Runs together with the scripts of the page, and replaces its passkey functions. The browser copies only this function
 * there, so it can't use anything outside of itself.
 *
 * There is nothing secret here, as the page can see and change all of it.
 * @param expected The origin of the page that the user opened the extension on.
 */
const replacePasskeyFunctions = (expected: string) => {
    const page = globalThis as typeof globalThis & { passwordKeeperPasskeys?: boolean };
    if (
        page.passwordKeeperPasskeys ||
        window.origin !== expected ||
        window !== window.top ||
        !window.isSecureContext ||
        typeof PublicKeyCredential === "undefined"
    ) {
        return;
    }
    Object.defineProperty(page, "passwordKeeperPasskeys", { value: true });

    const toText = (source: BufferSource) => {
        const bytes = ArrayBuffer.isView(source)
            ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
            : new Uint8Array(source);
        return btoa(Array.from(bytes, byte => String.fromCharCode(byte)).join(""))
            .replaceAll("+", "-")
            .replaceAll("/", "_")
            .replaceAll("=", "");
    };
    const toBuffer = (text: string) =>
        Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), character => character.charCodeAt(0))
            .buffer;
    const toIds = (list?: PublicKeyCredentialDescriptor[]) => (list ?? []).map(({ id }) => toText(id));

    const ask = (request: PasskeyRequest, signal?: AbortSignal | null) =>
        new Promise<PasskeyAnswer>((resolve, reject) => {
            signal?.throwIfAborted();
            const id = Array.from(crypto.getRandomValues(new Uint32Array(4)), part => part.toString(36)).join("");
            const listen = ({ source, data }: MessageEvent) => {
                const answer = data?.passwordKeeperAnswer;
                if (source === window && answer?.id === id) {
                    stop();
                    resolve(answer.value);
                }
            };
            const abort = () => {
                stop();
                window.postMessage({ passwordKeeperCancel: id }, expected);
                reject(signal?.reason);
            };
            const stop = () => {
                window.removeEventListener("message", listen);
                signal?.removeEventListener("abort", abort);
            };
            window.addEventListener("message", listen);
            signal?.addEventListener("abort", abort);
            window.postMessage({ passwordKeeperRequest: { id, request } }, expected);
        });

    /** The browser refuses to show its own dialog before the page is in front again. */
    const waitForFocus = async () => {
        for (let i = 0; i < 40 && !document.hasFocus(); i++) {
            await new Promise(resolve => setTimeout(resolve, 50));
        }
    };

    const define = (target: object, values: object) => {
        for (const [key, value] of Object.entries(values)) {
            Object.defineProperty(target, key, { value, enumerable: true });
        }
        return target;
    };

    const toCredential = (
        { id, ...values }: PasskeyResponse,
        prototype: object,
        results: AuthenticationExtensionsClientOutputs,
        /** What only a created passkey has. */
        created?: { json: object; methods: object }
    ) =>
        define(Object.create(PublicKeyCredential.prototype), {
            id,
            rawId: toBuffer(id),
            type: "public-key",
            authenticatorAttachment: "platform",
            response: define(Object.create(prototype), {
                ...Object.fromEntries(Object.entries(values).map(([key, text]) => [key, toBuffer(text)])),
                ...created?.methods,
            }),
            getClientExtensionResults: () => results,
            toJSON: () => ({
                id,
                rawId: id,
                type: "public-key",
                authenticatorAttachment: "platform",
                clientExtensionResults: results,
                response: { ...values, ...created?.json },
            }),
        }) as Credential;

    /** Asks the user. Gives nothing if the browser must do it. */
    const askUser = async (request: PasskeyRequest, signal?: AbortSignal | null) => {
        const answer = await ask(request, signal);
        if (answer.type === "failed") {
            throw new DOMException("The passkey wasn't created or used.", answer.error);
        }
        if (answer.type === "useBrowser") {
            await waitForFocus();
            return;
        }
        return answer.response;
    };

    const algorithm = -7;
    const transports = ["hybrid", "internal"];
    const container = CredentialsContainer.prototype;
    const { create, get } = container;

    const replacements = {
        async create(this: CredentialsContainer, options?: CredentialCreationOptions & { mediation?: string }) {
            const key = options?.publicKey;
            const isSuitable =
                key &&
                // The site offers a passkey without the user asking for it
                options.mediation !== "conditional" &&
                key.authenticatorSelection?.authenticatorAttachment !== "cross-platform" &&
                (key.pubKeyCredParams.length === 0 || key.pubKeyCredParams.some(({ alg }) => alg === algorithm));
            const response =
                isSuitable &&
                (await askUser(
                    {
                        action: "create",
                        challenge: toText(key.challenge),
                        rpId: key.rp.id,
                        timeout: key.timeout,
                        userId: toText(key.user.id),
                        userName: String(key.user.name),
                        excluded: toIds(key.excludeCredentials),
                    },
                    options.signal
                ));
            if (!response) {
                return await create.call(this, options);
            }
            const { publicKey, authenticatorData } = response;
            return toCredential(
                response,
                AuthenticatorAttestationResponse.prototype,
                key.extensions?.credProps ? { credProps: { rk: true } } : {},
                {
                    json: { publicKeyAlgorithm: algorithm, transports },
                    methods: {
                        getPublicKey: () => toBuffer(publicKey),
                        getPublicKeyAlgorithm: () => algorithm,
                        getAuthenticatorData: () => toBuffer(authenticatorData),
                        getTransports: () => [...transports],
                    },
                }
            );
        },
        async get(this: CredentialsContainer, options?: CredentialRequestOptions & { uiMode?: string }) {
            const key = options?.publicKey;
            // Suggestions in a text field, and asking only if there is a passkey, are left to the browser
            const isSuitable =
                key && ["optional", "required", undefined].includes(options.mediation) && options.uiMode === undefined;
            const response =
                isSuitable &&
                (await askUser(
                    {
                        action: "get",
                        challenge: toText(key.challenge),
                        rpId: key.rpId,
                        timeout: key.timeout,
                        allowed: toIds(key.allowCredentials),
                    },
                    options.signal
                ));
            return response
                ? toCredential(response, AuthenticatorAssertionResponse.prototype, {})
                : await get.call(this, options);
        },
    };
    for (const [name, value] of Object.entries(replacements)) {
        Object.defineProperty(container, name, { value, configurable: true, enumerable: true, writable: true });
    }
    // Some pages show their button only if the computer itself can have passkeys
    Object.defineProperty(PublicKeyCredential, "isUserVerifyingPlatformAuthenticatorAvailable", {
        value: async () => true,
        configurable: true,
        enumerable: true,
        writable: true,
    });
};

/**
 * Makes the passkey buttons of a page use the extension. The browser gives the access only after the user has opened the
 * extension there.
 * @param tabId The tab.
 * @param origin The origin of the page.
 */
const preparePage = async (tabId: number, origin: string) => {
    const common = { target: { tabId }, args: [origin] as [string], injectImmediately: true };
    await chrome.scripting.executeScript({ ...common, func: passRequests });
    await chrome.scripting.executeScript({ ...common, func: replacePasskeyFunctions, world: "MAIN" });
};

export { preparePage };
export type { AskedPasskey, PasskeyAnswer, PasskeyRequest, PasskeyResponse };
