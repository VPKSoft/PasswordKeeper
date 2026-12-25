// Tries the prototype of the passkeys in a real browser: node tests/app/passkey-prototype.mjs [chrome|edge|firefox]
// Needs openssl for the certificate of the test pages. The app and the server aren't used.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startBrowser } from "./support/browser.mjs";
import { root } from "./support/paths.mjs";
import { waitFor } from "./support/processes.mjs";

const site = "https://login.example.com";
const rpId = "example.com";
const sha256 = data => createHash("sha256").update(data).digest();
const fromText = text => Buffer.from(text, "base64url");

const folder = mkdtempSync(join(tmpdir(), "passkey-prototype-"));
const [key, cert] = ["key.pem", "cert.pem"].map(name => join(folder, name));
execFileSync(
    "openssl",
    ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "2", "-subj", "/CN=test"],
    { stdio: "ignore", env: { ...process.env, MSYS_NO_PATHCONV: "1" } }
);

// The page has a strict policy, as many login pages do
const page = `<!doctype html><title>Test</title>
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'nonce-test'; require-trusted-types-for 'script'">
<script nonce="test">
window.early = navigator.credentials.get.bind(navigator.credentials);
const toBytes = text => Uint8Array.from(text, c => c.charCodeAt(0));
const show = promise => {
    window.result = undefined;
    promise.then(
        credential => { window.result = {
            json: credential.toJSON(),
            isCredential: credential instanceof PublicKeyCredential,
            isBuffer: credential.rawId instanceof ArrayBuffer && credential.response.clientDataJSON instanceof ArrayBuffer,
        }; },
        error => { window.result = { error: error.name }; }
    );
};
window.create = (rpId, excluded = []) => show(navigator.credentials.create({ publicKey: {
    challenge: toBytes("challenge-1"), rp: { id: rpId, name: "Test" },
    user: { id: toBytes("user-1"), name: "maria", displayName: "Maria" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }],
    excludeCredentials: excluded.map(id => ({ type: "public-key", id: Uint8Array.fromBase64(id, { alphabet: "base64url" }) })),
} }));
window.get = rpId => show(navigator.credentials.get({ publicKey: { challenge: toBytes("challenge-2"), rpId } }));
</script>`;

const results = [];
const check = async (name, action) => {
    try {
        await action();
        results.push(true);
        console.log(`ok      ${name}`);
    } catch (error) {
        results.push(false);
        console.log(`FAILED  ${name}\n        ${error.message.replaceAll("\n", "\n        ")}`);
    }
};

const name = process.argv[2] ?? "chrome";
const browser = await startBrowser(
    { key: readFileSync(key), cert: readFileSync(cert) },
    () => page,
    name,
    join(root, "extension", "passkey-prototype")
);
const isReplaced = () => browser.run(() => navigator.credentials.get.isPasskeyPrototype === true);
const getResult = () => waitFor("the answer to the page", () => browser.run(() => window.result), 10_000);
const answer = async button => {
    const text = await browser.runInExtension("confirm.html", () => document.querySelector("main").textContent);
    // The window closes before the click has been answered
    await browser
        .runInExtension("confirm.html", id => void setTimeout(() => document.getElementById(id).click(), 50), button)
        .catch(() => undefined);
    return text;
};
const checkClientData = ({ response }, type, challenge) => {
    const data = JSON.parse(fromText(response.clientDataJSON));
    assert.deepEqual([data.type, fromText(data.challenge).toString(), data.origin], [type, challenge, site]);
};

try {
    let created;
    await browser.open(`${site}/register`);
    await check("nothing is changed before the extension is opened", async () =>
        assert.equal(await isReplaced(), false)
    );
    await check("opening the extension replaces the functions on a page with a strict policy", async () => {
        const popup = await browser.openPopup();
        assert.match(await popup.text(), /^Ready/);
        await browser.closePopup();
        assert.equal(await isReplaced(), true);
    });
    await check("a passkey is created after the popup has closed", async () => {
        await browser.run(id => void create(id), rpId);
        assert.equal(await answer("accept"), "Create a passkey for maria on example.com?");
        const { json, isCredential, isBuffer, error } = await getResult();
        assert.equal(error, undefined);
        assert.deepEqual([isCredential, isBuffer], [true, true]);
        checkClientData(json, "webauthn.create", "challenge-1");
        const data = fromText(json.response.authenticatorData);
        assert.deepEqual(data.subarray(0, 32), sha256(rpId));
        assert.equal(data[32], 0x5d);
        assert.deepEqual(data.subarray(55, 87), fromText(json.id));
        // The public key is read from the signed data, like a server does
        const cose = data.subarray(87);
        const [x, y] = [cose.subarray(10, 42), cose.subarray(45, 77)].map(part => part.toString("base64url"));
        created = { id: json.id, key: createPublicKey({ key: { kty: "EC", crv: "P-256", x, y }, format: "jwk" }) };
        assert.ok(fromText(json.response.attestationObject).subarray(-data.length).equals(data));
    });
    const signIn = async () => {
        await browser.run(id => void get(id), rpId);
        assert.equal(await answer("accept"), "Sign in to example.com as maria?");
        const { json, error } = await getResult();
        assert.equal(error, undefined);
        assert.equal(json.id, created.id);
        checkClientData(json, "webauthn.get", "challenge-2");
        const data = fromText(json.response.authenticatorData);
        const signed = Buffer.concat([data, sha256(fromText(json.response.clientDataJSON))]);
        assert.ok(verify("sha256", signed, created.key, fromText(json.response.signature)));
        assert.equal(fromText(json.response.userHandle).toString(), "user-1");
    };
    await check("signing in gives a correct signature", signIn);
    await check("cancelling is told to the page", async () => {
        await browser.run(id => void get(id), rpId);
        await answer("refuse");
        assert.equal((await getResult()).error, "NotAllowedError");
    });
    await check("another passkey for the same account is refused", async () => {
        await browser.run((id, old) => void create(id, [old]), rpId, created.id);
        assert.equal((await getResult()).error, "InvalidStateError");
    });
    await check("a passkey of another site is refused", async () => {
        await browser.run(() => void get("example.org"));
        assert.equal((await getResult()).error, "SecurityError");
    });
    await check("a function the page saved earlier is NOT replaced (known limit)", async () =>
        assert.equal(await browser.run(() => early.name.includes("get") && early.isPasskeyPrototype), undefined)
    );
    const next = `${site}/login`;
    if (name === "firefox") {
        await check("the next page of the same site needs opening the extension again (known limit)", async () => {
            await browser.open(next);
            await assert.rejects(waitFor("the functions to be replaced", isReplaced, 3000));
            await browser.openPopup();
            await browser.closePopup();
            await signIn();
        });
    } else {
        await check("the next page of the same site works without opening the extension again", async () => {
            await browser.open(next);
            await waitFor("the functions to be replaced", isReplaced, 3000);
            await signIn();
        });
    }
    await check("another site gets nothing", async () => {
        await browser.open("https://example.org/");
        assert.equal(await isReplaced(), false);
    });
} finally {
    await browser.dispose();
    rmSync(folder, { recursive: true, force: true });
}
console.log(`${name}: ${results.filter(Boolean).length} of ${results.length} passed`);
process.exitCode = results.every(Boolean) ? 0 : 1;
