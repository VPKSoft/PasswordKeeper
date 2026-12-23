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

/** The algorithm of the keys. The app knows only this one. */
const algorithm = "Ed25519";
const storeName = "keys";
const keyName = "browser";

/** Waits for a request of the database. */
const toPromise = <T>(request: IDBRequest<T>) =>
    new Promise<T>((resolve, reject) => {
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });

const openDatabase = () => {
    const request = indexedDB.open("password-keeper", 1);
    request.onupgradeneeded = () => request.result.createObjectStore(storeName);
    return toPromise(request);
};

/**
 * Gets the signing key that identifies this browser to the app, and creates it the first time.
 *
 * It is the only thing the extension saves. The private key can be used, but not read.
 * @returns The keys.
 */
const getBrowserKey = async (): Promise<CryptoKeyPair> => {
    const database = await openDatabase();
    try {
        const read = () => toPromise(database.transaction(storeName).objectStore(storeName).get(keyName));
        const known: CryptoKeyPair | undefined = await read();
        if (known) {
            return known;
        }
        const created = (await crypto.subtle.generateKey(algorithm, false, ["sign", "verify"])) as CryptoKeyPair;
        const store = database.transaction(storeName, "readwrite").objectStore(storeName);
        // Another window may have created one meanwhile
        await toPromise(store.add(created, keyName)).catch(() => undefined);
        return await read();
    } finally {
        database.close();
    }
};

const toBase64 = (bytes: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(bytes)));

/**
 * Gets the public key in the format of the app.
 * @param keys The keys.
 * @returns The key in Base64.
 */
const getPublicKey = async ({ publicKey }: CryptoKeyPair) => toBase64(await crypto.subtle.exportKey("raw", publicKey));

/**
 * Proves to the app that this browser has the private key.
 * @param keys The keys.
 * @param challenge The random value from the app in Base64.
 * @returns The signature in Base64.
 */
const signChallenge = async ({ privateKey }: CryptoKeyPair, challenge: string) => {
    const prefix = new TextEncoder().encode("PasswordKeeper browser 1\0");
    const random = Uint8Array.from(atob(challenge), character => character.charCodeAt(0));
    return toBase64(await crypto.subtle.sign(algorithm, privateKey, new Uint8Array([...prefix, ...random])));
};

export { getBrowserKey, getPublicKey, signChallenge };
