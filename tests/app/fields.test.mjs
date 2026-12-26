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
// The types of the entries, the fields added by the user, and hiding the empty ones.

import assert from "node:assert/strict";
import { createUsers } from "./support/app.mjs";
import { scenario } from "./support/scenario.mjs";

const editor = ".Popup-entryEditor";
const view = ".App-PasswordEntryEditor";
const cardNumber = "4111 1111 1111 1111";
const privateKey = "-----BEGIN KEY-----\nexample\n-----END KEY-----";

/** What a newer version of the app, or someone who wants to do harm, could have saved. */
const strange = {
    name: "Strange",
    type: "constructor",
    typeFields: { future: "from the future", number: 5 },
    customFields: [null, { id: "x", name: {}, value: [] }, { id: 3, name: "Good", value: "kept", unit: "kg" }],
    other: { nested: true },
};

let app;

const step = scenario(import.meta.url, async ({ app: started, server }) => {
    app = started;
    await createUsers(app, server, { maria: "manager" });
    const [directoryId] = await app.call("server_create_directory", { properties: '{"name":"Fields"}' });
    const contents = [
        { name: "Old login", domain: "old.example.com", userName: "", password: "example-pass", notes: "", tags: "" },
        { name: "Other card", type: "card", typeFields: { cardNumber: "5555 5555 5555 4444" } },
        strange,
        { name: "Broken", type: 5, typeFields: "text", customFields: "text" },
    ];
    const saved = contents.map(content => ({ directoryId, revision: 0, content: JSON.stringify(content) }));
    await app.call("server_change_entries", { changes: { saved, deleted: [] } });
    await app.reload();
    await app.expand("Fields");
});

/** Reads an entry as it is on the server. */
const readSaved = async name => {
    const { entries } = await app.call("server_vault_contents");
    return entries.map(({ content }) => JSON.parse(content)).find(content => content.name === name);
};

/** The fields that are displayed: the names, values and whether they are hidden. */
const readFields = selector =>
    app.run(
        parent =>
            appTest.findAll(`${parent} tr[data-field]`).map(row => {
                const field = [...row.querySelectorAll("td:last-child input, td:last-child textarea")].at(0);
                return [
                    row.querySelector("td").innerText.trim() || row.querySelector("td input")?.value,
                    field.value,
                    field.type === "password" || field.value.startsWith("•"),
                ];
            }),
        selector
    );

const save = async () => {
    await app.click("Ok");
    await app.waitForNoPopup();
};

step("the editor scrolls only its fields, and its buttons stay visible", async () => {
    await app.select("Old login");
    await app.menu("Items", "Edit");
    for (let i = 0; i < 6; i++) {
        await app.click("Add field");
    }
    const [fields, outside, buttons] = await app.run(name => {
        const canScroll = element => element.scrollHeight > element.clientHeight + 1;
        const parents = [];
        for (let element = appTest.find(name).parentElement; element; element = element.parentElement) {
            parents.push(element);
        }
        const ok = [...document.querySelectorAll(".ant-modal .Popup-ButtonRow button")];
        return [
            canScroll(appTest.find(name)),
            parents.filter(canScroll).map(({ className }) => className),
            ok.map(button => button.getBoundingClientRect().bottom <= innerHeight),
        ];
    }, editor);
    assert.deepEqual([fields, outside, buttons], [true, [], [true, true]]);
    // The scroll bars have the color of the theme
    const style = await app.run(name => {
        const read = (part, property) => getComputedStyle(appTest.find(name), part).getPropertyValue(property);
        return [read("::-webkit-scrollbar", "width"), read(null, "--scrollbar-thumb")];
    }, editor);
    assert.deepEqual(style, ["8px", "#91caff"]);
    await app.click("Cancel");
    await app.waitForNoPopup();
});

step("a new entry is a login until another type is chosen", async () => {
    await app.select("Fields");
    await app.menu("Items", "Add item");
    await app.waitForText("Domain");
    await app.type(`${editor} input`, "My card");
    await app.choose("Type", "Payment card");
    await app.wait("the fields of a card", () => appTest.find("[data-field=cardNumber] input"));
    assert.deepEqual(
        (await readFields(editor)).map(([name]) => name),
        ["Cardholder", "Card number", "Expiry date", "Security code (CVC)", "PIN", "Bank or issuer"]
    );
    await app.type(`${editor} [data-field=cardNumber] input`, cardNumber);
    await app.type(`${editor} [data-field=expiryDate] input`, "12/30");
    await save();
    await app.waitForItem("My card");
    const { type, typeFields, password } = await readSaved("My card");
    assert.deepEqual([type, typeFields, password], ["card", { cardNumber, expiryDate: "12/30" }, undefined]);
});

step("a secret is hidden until it is shown, and again when another entry is selected", async () => {
    await app.select("My card");
    await app.waitForText("Payment card");
    const isHidden = async () => (await readFields(view)).find(([name]) => name === "Card number")[2];
    assert.equal(await isHidden(), true);
    await app.clickOn(`${view} [data-field=cardNumber] .PasswordTextBox-button`);
    assert.equal(await isHidden(), false);
    // The other one has the same fields
    await app.select("Other card");
    assert.equal(await isHidden(), true);
    await app.select("My card");
});

step("empty fields can be hidden, and the choice is remembered", async () => {
    assert.equal((await readFields(view)).length, 6);
    await app.clickOn(`${view} .EntryEditor-showEmpty input`);
    const shown = [
        ["Card number", cardNumber, true],
        ["Expiry date", "12/30", false],
    ];
    await app.wait("fewer fields", () => appTest.findAll(".App-PasswordEntryEditor tr[data-field]").length === 2);
    assert.deepEqual(await readFields(view), shown);
    const text = await app.text(view);
    assert.ok(text.includes("Name") && !text.includes("Tags") && !text.includes("Notes"), text);
    await app.reload();
    await app.expand("Fields");
    await app.select("My card");
    assert.deepEqual(await readFields(view), shown);
    // They can still be filled in
    await app.menu("Items", "Edit");
    await app.wait("the editor", () => appTest.find(".Popup-entryEditor [data-field=pin] input"));
    assert.equal((await readFields(editor)).length, 6);
    await app.click("Cancel", ".ant-modal button");
    await app.waitForNoPopup();
    await app.clickOn(`${view} .EntryEditor-showEmpty input`);
    await app.wait("all fields", () => appTest.findAll(".App-PasswordEntryEditor tr[data-field]").length === 6);
});

step("fields can be added to any entry", async () => {
    await app.select("Old login");
    await app.menu("Items", "Edit");
    await app.waitForText("Add field");
    const row = "[data-field=custom]";
    await app.click("Add field");
    await app.type(`${editor} ${row} td:first-child input`, "Plain");
    await app.type(`${editor} ${row} td:last-child input`, "seen");
    await app.click("Add field");
    await app.type(`${editor} ${row} td:first-child input`, "Private", 1);
    await app.clickOn(`${editor} ${row} [aria-label=Secret]`, 1);
    await app.clickOn(`${editor} ${row} [aria-label=Multi-line]`, 1);
    await app.type(`${editor} ${row} textarea`, privateKey);
    await app.click("Add field");
    await app.type(`${editor} ${row} td:first-child input`, "Extra", 2);
    await app.clickOn(`${editor} ${row} [aria-label="Remove field"]`, 2);
    await save();
    await app.wait(
        "the new fields",
        () => appTest.findAll(".App-PasswordEntryEditor [data-field=custom]").length === 2
    );
    assert.deepEqual((await readFields(view)).slice(-2), [
        ["Plain", "seen", false],
        ["Private", "••••••••", true],
    ]);
    const { customFields, type, password } = await readSaved("Old login");
    assert.deepEqual(customFields, [
        { id: 1, name: "Plain", value: "seen" },
        { id: 2, name: "Private", value: privateKey, isSecret: true, isMultiline: true },
    ]);
    assert.deepEqual([type, password], [undefined, "example-pass"]);
    // The hidden text is not in the page at all
    assert.ok(!(await app.run(() => appTest.findAll("textarea").map(({ value }) => value))).includes(privateKey));
    await app.clickOn(`${view} ${row} .PasswordTextBox-button`, 1);
    await app.wait("the text", text => appTest.findAll("textarea").some(({ value }) => value === text), privateKey);
});

step("added fields can be removed", async () => {
    await app.menu("Items", "Edit");
    await app.waitForText("Add field");
    await app.clickOn(`${editor} [data-field=custom] [aria-label="Remove field"]`);
    await save();
    await app.wait("one field", () => appTest.findAll(".App-PasswordEntryEditor [data-field=custom]").length === 1);
    assert.deepEqual(
        (await readSaved("Old login")).customFields.map(({ name }) => name),
        ["Private"]
    );
});

step("changing the type keeps what has been filled in", async () => {
    await app.menu("Items", "Edit");
    await app.waitForText("Add field");
    await app.choose("Type", "SSH key");
    await app.wait("the fields of a key", () => appTest.find("[data-field=privateKey] textarea"));
    await save();
    await app.waitForText("Passphrase");
    const filled = (await readFields(view)).filter(([, value]) => value !== "").map(([name]) => name);
    assert.deepEqual(filled, ["Domain", "Password", "Private"]);
    assert.equal((await readSaved("Old login")).password, "example-pass");
});

step("the search finds the new fields", async () => {
    await app.type("input", cardNumber.slice(0, 4));
    await app.waitForNoItem("Old login");
    await app.waitForItem("My card");
    await app.type("input", "private");
    await app.waitForNoItem("My card");
    await app.waitForItem("Old login");
    // An empty field is not the word "undefined"
    await app.type("input", "undefined");
    await app.waitForNoItem("Old login");
    await app.clickOn(".SearchTextBox-button");
    await app.waitForItem("My card");
});

step("what this version doesn't know is displayed as a secret, and kept", async () => {
    await app.select("Strange");
    await app.waitForText("constructor");
    assert.deepEqual(await readFields(view), [
        ["future", "from the future", true],
        ["Good", "kept", false],
    ]);
    await app.menu("Items", "Edit");
    await app.waitForText("Add field");
    await app.type(`${editor} input`, "Stranger");
    await save();
    await app.waitForItem("Stranger");
    assert.deepEqual(await readSaved("Stranger"), { ...strange, name: "Stranger" });
});

step("a broken entry doesn't break the view", async () => {
    await app.select("Broken");
    await app.wait("a login", () => appTest.find(".EntryEditor-type")?.innerText === "Login");
    assert.equal((await readFields(view)).length, 4);
});

step("nothing has caused errors in the console", () => {
    assert.deepEqual(app.problems, []);
});
