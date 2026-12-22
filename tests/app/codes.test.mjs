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
// The one-time codes: they must be right, and change at the right time.

import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { createUsers } from "./support/app.mjs";
import { sleep } from "./support/processes.mjs";
import { scenario } from "./support/scenario.mjs";

// The secrets as text and in Base32. The first one is from RFC 6238
const first = { secret: "12345678901234567890", base32: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ" };
const second = { secret: "Hello! This is a test.", base32: "JBSWY3DPEEQFI2DJOMQGS4ZAMEQHIZLTOQXA" };

const toUrl = ({ base32 }, rest = "") => `otpauth://totp/Example:maria?secret=${base32}&issuer=Example${rest}`;

const entries = {
    usual: { ...first, period: 30, digits: 6, url: toUrl(first) },
    other: { ...second, period: 30, digits: 6, url: toUrl(second) },
    // Its codes change often, so the tests don't have to wait
    quick: { ...second, period: 6, digits: 6, url: toUrl(second, "&period=6") },
    long: { ...first, period: 60, digits: 8, url: toUrl(first, "&period=60&digits=8") },
    "bad secret": { url: "otpauth://totp/Example:maria?secret=!!!" },
    "bad period": { url: toUrl(first, "&period=0") },
};

let app;

const step = scenario(import.meta.url, async ({ app: started, server }) => {
    app = started;
    await createUsers(app, server, { maria: "manager" });
    const [directoryId] = await app.call("server_create_directory", { properties: '{"name":"Codes"}' });
    const saved = Object.entries(entries).map(([name, { url }]) => ({
        directoryId,
        revision: 0,
        content: JSON.stringify({ name, password: "example", otpAuthKey: url }),
    }));
    await app.call("server_change_entries", { changes: { saved, deleted: [] } });
    await app.reload();
    await app.expand("Codes");
});

/** Calculates a code as told in RFC 6238, without the code of the app. */
const calculateCode = ({ secret, period, digits }, time) => {
    const counter = Buffer.alloc(8);
    counter.writeBigUInt64BE(BigInt(Math.floor(time / period)));
    const hash = createHmac("sha1", secret).update(counter).digest();
    const number = hash.readUInt32BE(hash.at(-1) & 15) & 0x7fffffff;
    return String(number % 10 ** digits).padStart(digits, "0");
};

const readDisplayed = () =>
    app.run(() => ({
        code: appTest
            .findAll(".NumberBoxBorder")
            .map(element => element.innerText.trim())
            .join(""),
        left: appTest.find(".CountDown")?.innerText,
        time: Date.now() / 1000,
    }));

/** Checks the displayed code and the seconds left. The app may be late by the time given for updating the view. */
const checkCode = async name => {
    const entry = entries[name];
    const untilChange = () => entry.period - ((Date.now() / 1000) % entry.period);
    // Not when the code is just changing
    if (untilChange() < 1 || untilChange() > entry.period - 1) {
        await sleep(2000);
    }
    const { code, left, time } = await readDisplayed();
    assert.equal(code, calculateCode(entry, time), `the code of ${name}`);
    const reallyLeft = entry.period - (time % entry.period);
    assert.ok(
        Math.abs(Number(left) - reallyLeft) <= 1.5,
        `${name} shows ${left} s when ${reallyLeft.toFixed(1)} s are left`
    );
};

const select = async name => {
    await app.select(name);
    await app.wait("the code", () => appTest.find(".NumberBoxBorder"));
    await sleep(500);
};

step("the code of the first selected entry", async () => {
    await select("usual");
    await checkCode("usual");
});

step("the code follows the selected entry", async () => {
    for (const name of ["other", "usual", "other"]) {
        // The counter must not continue from that of the previous entry
        await sleep(1500);
        await select(name);
        await checkCode(name);
    }
});

step("60 seconds and 8 digits", async () => {
    await select("long");
    await checkCode("long");
});

step("the code changes when its time ends", async () => {
    await select("quick");
    for (let i = 0; i < 2; i++) {
        await checkCode("quick");
        await sleep(6000);
    }
});

step("the code is right after the app has been held up when it should change", async () => {
    await app.run(
        period =>
            new Promise(resolve => {
                const untilChange = (period - ((Date.now() / 1000) % period)) * 1000;
                setTimeout(
                    () => {
                        const end = Date.now() + 1700;
                        while (Date.now() < end) {
                            // Nothing else runs in the page meanwhile
                        }
                        resolve();
                    },
                    Math.max(untilChange - 300, 0)
                );
            }),
        entries.quick.period
    );
    await sleep(500);
    await checkCode("quick");
});

for (const name of ["bad secret", "bad period"]) {
    step(`a warning instead of a code: ${name}`, async () => {
        await select(name);
        const { code, left } = await readDisplayed();
        assert.match(code, /^⚠+$/);
        assert.equal(left, undefined);
    });
}

step("a good code after a bad one", async () => {
    await select("quick");
    await checkCode("quick");
    await sleep(6000);
    await checkCode("quick");
});

step("nothing has caused errors in the console", () => {
    assert.deepEqual(app.problems, []);
});
