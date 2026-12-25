// The two functions that run in the page. They can't use anything outside themselves.

/** Runs in the isolated world: passes requests of the page to the extension. */
export const relay = () => {
    if (globalThis.passkeyRelay) {
        return;
    }
    globalThis.passkeyRelay = true;
    window.addEventListener("message", async ({ source, data }) => {
        if (source !== window || data?.passkeyRequest === undefined) {
            return;
        }
        const answer = await chrome.runtime
            .sendMessage({ type: "passkey", action: data.action, options: data.options })
            .catch(() => ({ error: "NotAllowedError" }));
        window.postMessage({ passkeyAnswer: data.passkeyRequest, answer }, location.origin);
    });
};

/** Runs in the world of the page: replaces its passkey functions. */
export const replaceFunctions = () => {
    const container = CredentialsContainer.prototype;
    if (container.create.isPasskeyPrototype) {
        return;
    }
    const toText = buffer => {
        const bytes = ArrayBuffer.isView(buffer)
            ? new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength)
            : new Uint8Array(buffer);
        return btoa(String.fromCharCode(...bytes))
            .replaceAll("+", "-")
            .replaceAll("/", "_")
            .replaceAll("=", "");
    };
    const toBuffer = text =>
        Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), c => c.charCodeAt(0)).buffer;

    let lastId = 0;
    const ask = (action, options, signal) =>
        new Promise((resolve, reject) => {
            const id = `${Date.now()}-${++lastId}`;
            const listen = ({ source, data }) => {
                if (source === window && data?.passkeyAnswer === id) {
                    window.removeEventListener("message", listen);
                    resolve(data.answer);
                }
            };
            signal?.throwIfAborted();
            signal?.addEventListener("abort", () => reject(signal.reason));
            window.addEventListener("message", listen);
            window.postMessage({ passkeyRequest: id, action, options }, location.origin);
        });

    const define = (object, values) => {
        for (const [key, value] of Object.entries(values)) {
            Object.defineProperty(object, key, { value, enumerable: true });
        }
        return object;
    };
    const toCredential = ({ id, response }, prototype, methods) =>
        define(Object.create(PublicKeyCredential.prototype), {
            id,
            rawId: toBuffer(id),
            type: "public-key",
            authenticatorAttachment: "platform",
            response: define(Object.create(prototype), {
                ...Object.fromEntries(Object.entries(response).map(([key, text]) => [key, toBuffer(text)])),
                ...methods(response),
            }),
            getClientExtensionResults: () => ({}),
            toJSON: () => ({
                id,
                rawId: id,
                type: "public-key",
                authenticatorAttachment: "platform",
                clientExtensionResults: {},
                response,
            }),
        });

    const toIds = list => (list ?? []).map(({ id }) => toText(id));
    const { create, get } = container;
    const replacements = {
        async create(options) {
            const key = options?.publicKey;
            if (!key) {
                return await create.call(this, options);
            }
            const answer = await ask(
                "create",
                {
                    challenge: toText(key.challenge),
                    rpId: key.rp.id,
                    userId: toText(key.user.id),
                    userName: key.user.name,
                    algorithms: key.pubKeyCredParams.map(({ alg }) => alg),
                    excluded: toIds(key.excludeCredentials),
                },
                options.signal
            );
            if (answer.useBrowser) {
                return await create.call(this, options);
            }
            if (answer.error) {
                throw new DOMException("The passkey wasn't created.", answer.error);
            }
            return toCredential(answer, AuthenticatorAttestationResponse.prototype, response => ({
                getAuthenticatorData: () => toBuffer(response.authenticatorData),
                getPublicKey: () => toBuffer(response.publicKey),
                getPublicKeyAlgorithm: () => -7,
                getTransports: () => ["internal", "hybrid"],
            }));
        },
        async get(options) {
            const key = options?.publicKey;
            // Suggestions in a text field are left to the browser
            if (!key || options.mediation === "conditional") {
                return await get.call(this, options);
            }
            const answer = await ask(
                "get",
                { challenge: toText(key.challenge), rpId: key.rpId, allowed: toIds(key.allowCredentials) },
                options.signal
            );
            if (answer.useBrowser) {
                return await get.call(this, options);
            }
            if (answer.error) {
                throw new DOMException("The passkey wasn't used.", answer.error);
            }
            return toCredential(answer, AuthenticatorAssertionResponse.prototype, () => ({}));
        },
    };
    for (const [name, value] of Object.entries(replacements)) {
        value.isPasskeyPrototype = true;
        Object.defineProperty(container, name, { value, configurable: true, enumerable: true, writable: true });
    }
};
