// Makes and uses passkeys. In the real feature this is done in the app, and the private keys never come to the browser.

const encoder = new TextEncoder();

export const toText = bytes =>
    btoa(String.fromCharCode(...new Uint8Array(bytes)))
        .replaceAll("+", "-")
        .replaceAll("/", "_")
        .replaceAll("=", "");
export const toBytes = text =>
    Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), c => c.charCodeAt(0));
const join = (...parts) => new Uint8Array(parts.flatMap(part => [...part]));
const sha256 = async bytes => new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));

// The little of CBOR that is needed. All lengths here are below 65536
const head = (type, value) =>
    value < 24
        ? [(type << 5) | value]
        : value < 256
          ? [(type << 5) | 24, value]
          : [(type << 5) | 25, value >> 8, value & 255];
const cborBytes = bytes => join(head(2, bytes.length), bytes);
const cborText = text => join(head(3, encoder.encode(text).length), encoder.encode(text));

// The user was present and verified, and the passkey can be and is synchronized
const flags = 0x01 | 0x04 | 0x08 | 0x10;
const hasCredential = 0x40;

const getClientData = (type, challenge, origin) =>
    encoder.encode(JSON.stringify({ type, challenge, origin, crossOrigin: false }));

/** WebCrypto gives the two numbers of a signature one after the other, but passkeys use DER. */
const toDer = signature => {
    const toInteger = bytes => {
        const start = bytes.findIndex(byte => byte !== 0);
        const trimmed = bytes.slice(start < 0 ? bytes.length - 1 : start);
        const value = trimmed[0] & 0x80 ? join([0], trimmed) : trimmed;
        return join([0x02, value.length], value);
    };
    const numbers = join(toInteger(signature.slice(0, 32)), toInteger(signature.slice(32)));
    return join([0x30, numbers.length], numbers);
};

export const createPasskey = async ({ challenge, rpId, userId, userName, origin }) => {
    const keys = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, ["sign", "verify"]);
    const id = crypto.getRandomValues(new Uint8Array(32));
    const point = new Uint8Array(await crypto.subtle.exportKey("raw", keys.publicKey));
    const publicKey = join(
        // A map with { 1: 2, 3: -7, -1: 1, -2: x, -3: y }
        [0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21],
        cborBytes(point.slice(1, 33)),
        [0x22],
        cborBytes(point.slice(33))
    );
    const authenticatorData = join(
        await sha256(encoder.encode(rpId)),
        [flags | hasCredential, 0, 0, 0, 0],
        new Uint8Array(16),
        [0, id.length],
        id,
        publicKey
    );
    const attestationObject = join(
        head(5, 3),
        cborText("fmt"),
        cborText("none"),
        cborText("attStmt"),
        head(5, 0),
        cborText("authData"),
        cborBytes(authenticatorData)
    );
    return {
        passkey: { id: toText(id), rpId, userId, userName, privateKey: keys.privateKey },
        answer: {
            id: toText(id),
            response: {
                clientDataJSON: toText(getClientData("webauthn.create", challenge, origin)),
                attestationObject: toText(attestationObject),
                authenticatorData: toText(authenticatorData),
                publicKey: toText(await crypto.subtle.exportKey("spki", keys.publicKey)),
            },
        },
    };
};

export const usePasskey = async (passkey, { challenge, origin }) => {
    const clientData = getClientData("webauthn.get", challenge, origin);
    const authenticatorData = join(await sha256(encoder.encode(passkey.rpId)), [flags, 0, 0, 0, 0]);
    const signature = await crypto.subtle.sign(
        { name: "ECDSA", hash: "SHA-256" },
        passkey.privateKey,
        join(authenticatorData, await sha256(clientData))
    );
    return {
        id: passkey.id,
        response: {
            clientDataJSON: toText(clientData),
            authenticatorData: toText(authenticatorData),
            signature: toText(toDer(new Uint8Array(signature))),
            userHandle: passkey.userId,
        },
    };
};
