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
// The passwords of one user, from the first start of the app to closing it.

import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { createUsers } from "./support/app.mjs";
import { outputFile } from "./support/paths.mjs";
import { sleep, waitFor } from "./support/processes.mjs";
import { scenario } from "./support/scenario.mjs";
import { password } from "./support/server.mjs";

const filePassword = "password of the file";
const startTitle = "Your passwords are on a server";
const adminTitle = "The admin has no passwords";
const generalId = -1000;

let app;
let server;
let invitation;

const lockPassword = ".LockScreen-form input[type=password]";
const unlock = async () => {
    await app.type(lockPassword, password);
    await app.click("Unlock");
    await app.waitForItem("Home");
    await app.waitForNoText("The program is locked");
};

const step = scenario(import.meta.url, async environment => {
    ({ app, server } = environment);
    await createUsers(app, server, {});
    const maria = { userName: "maria", displayName: "Maria", role: "manager" };
    invitation = (await app.call("server_invite_user", maria)).text;
});

const saveFile = async (name, data) => {
    const fileName = outputFile(name);
    assert.ok(await app.call("save_file", { jsonData: JSON.stringify(data), fileName, password: filePassword }));
    return fileName;
};

/** The folders and entries of a file without the identifiers, which aren't the same after importing and exporting. */
const toComparable = entries => {
    const folders = new Map(entries.filter(item => item.parentId === -1).map(({ id, name }) => [id, name]));
    const byText = (a, b) => (JSON.stringify(a) < JSON.stringify(b) ? -1 : 1);
    return {
        folders: [...folders.values()].sort(),
        entries: entries
            .filter(item => item.parentId !== -1)
            .map(({ id: _id, parentId, ...entry }) => ({ folder: folders.get(parentId), ...entry }))
            .sort(byText),
    };
};

const importedFile = {
    version: 1,
    entries: [
        { id: 1, parentId: -1, name: "Home" },
        { id: 2, parentId: -1, name: "Empty folder" },
        { id: generalId, parentId: -1, name: "#NO_CATEGORY#" },
        {
            id: 3,
            parentId: 1,
            name: "Library ä 🔑",
            domain: "library.example.com",
            userName: "maria",
            password: 'example "quoted" \\ pass',
            notes: "# Title\n\nTwo lines",
            tags: "books|city",
            useMarkdown: true,
        },
        {
            id: 4,
            parentId: 1,
            name: "Mail",
            userName: "maria",
            password: "example-pass-2",
            otpAuthKey: "otpauth://totp/Example:maria?secret=JBSWY3DPEHPK3PXP&issuer=Example",
        },
        // Two that are exactly the same are both kept
        { id: 5, parentId: 1, name: "Twin", password: "example-pass-3" },
        { id: 6, parentId: 1, name: "Twin", password: "example-pass-3" },
        { id: 7, parentId: generalId, name: "In no folder", password: "example-pass-4" },
        {
            id: 8,
            parentId: 1,
            name: "Card",
            type: "card",
            typeFields: { cardNumber: "4111 1111 1111 1111", pin: "0000" },
            customFields: [{ id: 1, name: "Limit", value: "100\n200", isSecret: true, isMultiline: true }],
        },
    ],
    metaData: [],
};

step("the admin has no passwords, but needs the password to unlock the app", async () => {
    await app.waitForText(adminTitle);
    await app.menu("Tools", "Server account");
    await app.waitForText("Invite a user");
    app.lockSystem();
    await app.waitForText("The program is locked");
    await app.waitForNoPopup();
    await assert.rejects(app.call("server_users"), /locked/);
    // Reloading or clicking the view doesn't open it
    await app.reload();
    await app.waitForText("The program is locked");
    await app.clickAt(100, 400);
    await app.type(lockPassword, "wrong password");
    await app.click("Unlock");
    await app.waitForText("Invalid password");
    assert.ok((await app.text()).includes("The program is locked"));
    await app.type(lockPassword, password);
    await app.click("Unlock");
    await app.waitForNoText("The program is locked");
    await app.waitForText(adminTitle);
    await app.menu("Tools", "Server account");
    await app.waitForText("Invite a user");
    await app.clickOn(".ant-modal-close");
    await app.waitForNoPopup();
});

step("the first start asks to sign in, and erases a saved file password", async () => {
    await app.call("server_sign_out");
    await app.run(() => {
        localStorage.clear();
        localStorage.setItem("@secure.s.filePassword", "old");
        localStorage.setItem("other", "kept");
    });
    await app.reload();
    await app.waitForText("I have an invitation");
    // There is nothing to lock yet
    app.lockSystem();
    await app.waitForNoPopup();
    assert.ok(!(await app.text()).includes("The program is locked"));
    await app.reload();
    await app.waitForText("I have an invitation");
    assert.deepEqual(
        await app.run(() => Object.keys(localStorage).filter(key => key.startsWith("@secure") || key === "other")),
        ["other"]
    );
    await app.clickOn(".ant-modal-close");
    await app.waitForNoPopup();
    await app.waitForText(startTitle);
});

step("an invitation gives an account, after the keys are written down", async () => {
    await app.click("Sign in");
    await app.click("I have an invitation");
    await app.fill("invitation", invitation);
    await app.fill("newPassword", password);
    await app.fill("newPasswordAgain", password);
    await app.click("Continue");
    await app.waitForText("Write these keys down");
    const [recoveryKey] = await app.run(() =>
        appTest
            .findAll(".ant-modal .PasswordTextBox-textBox")
            .map(element => (element.querySelector("input") ?? element).value)
    );
    await app.fill("confirmation", "WRONG");
    await app.click("Create the account");
    await app.wait("an error about the confirmation", () => appTest.find(".ant-alert-error"));
    await app.fill("confirmation", recoveryKey.slice(-8));
    await app.click("Create the account");
    await app.waitForNoPopup();
    await app.waitForText(`[maria @ ${server.host}]`);
});

step("nothing is sent to an unknown server without its code", async () => {
    await app.call("server_sign_out");
    await app.reload();
    // The app remembers the code only for the other address of the same server
    await app.fill("server", server.address.replace("localhost", "127.0.0.1"));
    await app.fill("userName", "maria");
    await app.fill("password", password);
    await app.click("Sign in", ".ant-modal button");
    await app.waitForText("Nothing proves yet that this is the right server");
    await app.fill("serverCode", server.serverCode.replaceAll(/[0-9A-Z]/g, "0"));
    await app.click("Sign in", ".ant-modal button");
    await app.waitForText("The server code is not right");
    await app.fill("serverCode", server.serverCode.toLowerCase());
    await app.click("Sign in", ".ant-modal button");
    // The account keys are saved by the address, so getting this far shows that the server answered
    await app.waitForText("Give the account key");
    assert.ok(!(await app.text()).includes("Server code"));
});

step("signing in from the start view", async () => {
    await app.reload();
    await app.fill("server", server.address);
    await app.fill("userName", "maria");
    await app.fill("password", "wrong password");
    await app.click("Sign in", ".ant-modal button");
    await app.wait("an error", () => appTest.find(".ant-alert-error"));
    await app.fill("password", password);
    await app.click("Sign in", ".ant-modal button");
    await app.waitForNoPopup();
    await app.waitForText(`[maria @ ${server.host}]`);
    assert.ok(!(await app.text()).includes(startTitle));
});

step("a file isn't imported with a wrong password", async () => {
    const fileName = await saveFile("import.pkd", importedFile);
    await app.chooseFile("Import a file", fileName, "wrong");
    await app.waitForText("File open failed");
    assert.deepEqual(await app.list(), []);
});

step("importing a file, and again without making copies", async () => {
    const fileName = await saveFile("import.pkd", importedFile);
    for (const result of ["Entries saved: 6", "Entries that already were there: 6"]) {
        await app.chooseFile("Import a file", fileName, filePassword);
        await app.waitForText("Everything in the file is now on the server");
        assert.ok((await app.text(".ant-modal")).includes(result), result);
        await app.click("Ok");
        await app.waitForNoPopup();
    }
    assert.deepEqual((await app.list()).sort(), ["Empty folder", "General", "Home"]);
});

step("exporting gives the same data back", async () => {
    const fileName = outputFile("export.pkd");
    await app.chooseFile("Export to a file", fileName, filePassword);
    await app.waitForText("Everything was saved to");
    const { value, error } = await app.call("load_file", { fileName, password: filePassword });
    assert.equal(error, false);
    assert.deepEqual(toComparable(JSON.parse(value).entries), toComparable(importedFile.entries));
});

step("the older file formats can be imported", async () => {
    const folder = (id, name) => ({ id, parentId: -1, name });
    const entry = (id, parentId, name) => ({ id, parentId, name, password: "example", tags: "tag" });
    const files = {
        "array.pkd": [{ type: "tags", values: ["tag"] }, folder(1, "Array folder"), entry(2, 1, "from array")],
        // The same folder was sometimes in the file many times
        "unversioned.pkd": {
            entries: [
                folder(1, "Unversioned folder"),
                folder(5, "Unversioned folder"),
                entry(2, 1, "from unversioned"),
                entry(3, 5, "from the duplicate"),
            ],
            metaData: [],
        },
    };
    for (const [name, data] of Object.entries(files)) {
        await app.chooseFile("Import a file", await saveFile(name, data), filePassword);
        await app.waitForText("Everything in the file is now on the server");
        await app.click("Ok");
        await app.waitForNoPopup();
    }
    await app.expand("Array folder");
    await app.expand("Unversioned folder");
    await app.waitForItem("from the duplicate");
    const list = await app.list();
    const names = ["Array folder", "from array", "Unversioned folder", "from unversioned", "from the duplicate"];
    assert.deepEqual(list.filter(name => names.includes(name)).sort(), names.sort());
    // In these the folder wasn't one of the tags yet
    const { entries } = await app.call("server_vault_contents");
    const { tags } = entries.map(({ content }) => JSON.parse(content)).find(({ name }) => name === "from unversioned");
    assert.equal(tags, "Unversioned folder|tag");
});

step("the files of other password managers can be imported", async () => {
    const string = (key, value) => `<String><Key>${key}</Key><Value>${value}</Value></String>`;
    const files = {
        "chrome.csv": {
            text: 'name,url,username,password,note\r\nFrom Chrome,https://example.com/,maria,"a ""b"", c",\r\n',
            format: "Chrome / Edge",
        },
        "keepass.xml": {
            text: `<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<KeePassFile><Root><Group><Name>Database</Name><Group><Name>From KeePass</Name>
<Entry>${string("Title", "KeePass &amp; entry")}${string("Password", "x &lt;y&gt;")}
<Binary><Key>a.txt</Key><Value Ref="0" /></Binary></Entry></Group></Group></Root></KeePassFile>`,
            format: "KeePass",
            leftOut: "KeePass & entry",
        },
    };
    for (const [name, { text, format, leftOut }] of Object.entries(files)) {
        const fileName = outputFile(name);
        writeFileSync(fileName, text);
        for (const count of ["Entries saved: 1", "Entries that already were there: 1"]) {
            await app.chooseFile("Import a file", fileName);
            await app.waitForText(
                leftOut ? "Some of the file could not be imported" : "Everything in the file is now on the server"
            );
            const result = await app.text(".ant-modal");
            for (const expected of [count, `File format: ${format}`, "The file isn't encrypted", leftOut ?? ""]) {
                assert.ok(result.includes(expected), expected);
            }
            await app.click("Ok");
            await app.waitForNoPopup();
        }
    }
    const { entries } = await app.call("server_vault_contents");
    const contents = entries.map(({ content }) => JSON.parse(content));
    const { password: chromePassword, sites } = contents.find(({ name }) => name === "From Chrome");
    assert.deepEqual([chromePassword, sites], ['a "b", c', [{ address: "example.com" }]]);
    assert.equal(contents.find(({ name }) => name === "KeePass & entry").password, "x <y>");
    assert.ok((await app.list()).includes("From KeePass"));

    const encryptedFile = outputFile("encrypted.json");
    writeFileSync(encryptedFile, JSON.stringify({ encrypted: true, data: "2.abc" }));
    await app.chooseFile("Import a file", encryptedFile);
    await app.waitForText("The file is encrypted");
    await app.waitForNoPopup();
});

step("adding an entry", async () => {
    await app.select("Home");
    await app.clickOn("svg[data-icon=square-plus]");
    await app.type(".Popup-entryEditor input", "New one");
    await app.click("Ok");
    await app.waitForNoPopup();
    await app.waitForItem("New one");
});

step("editing an entry", async () => {
    await app.menu("Items", "Edit");
    await app.type(".Popup-entryEditor input", "New two");
    await app.click("Ok");
    await app.waitForNoPopup();
    await app.waitForItem("New two");
    await app.waitForNoItem("New one");
    // It is saved, not only displayed
    await app.reload();
    await app.expand("Home");
    await app.waitForItem("New two");
});

step("deleting an entry", async () => {
    await app.select("New two");
    await app.menu("Items", "Delete");
    await app.waitForText("Delete entry 'New two'");
    await app.click("Yes");
    await app.waitForNoItem("New two");
    await app.reload();
    await app.expand("Home");
    await app.waitForItem("Mail");
    assert.ok(!(await app.list()).includes("New two"));
});

step("the note preferences are saved to the server", async () => {
    await app.menu("File", "Note preferences");
    await app.waitForText("Use HTML on notes");
    await app.clickOn(".ant-modal .ant-checkbox-input", -1);
    await app.click("Ok");
    await app.waitForNoPopup();
    await waitFor("the settings on the server", async () => {
        const { content } = await app.call("server_settings");
        return JSON.parse(content).fileOptions.useHtmlOnNotes === true;
    });
});

step("locking hides everything, and only the master password opens it", async () => {
    await app.select("Mail");
    const before = await app.list();
    await app.clickOn("svg[data-icon=lock]");
    await app.waitForText("The program is locked");
    await app.wait("an empty list", () => appTest.findAll(".ant-tree-treenode").every(node => !node.innerText.trim()));
    const page = await app.run(() => document.documentElement.outerHTML);
    for (const secret of ["Home", "Mail", "maria@", startTitle]) {
        assert.ok(!page.includes(secret), secret);
    }
    await assert.rejects(app.call("server_vault_contents"), /locked/);

    // The password can be typed at once, and a click opens nothing
    await app.wait("the focus", name => document.activeElement.matches(name), lockPassword);
    await app.clickAt(100, 400);
    assert.ok((await app.text()).includes("The program is locked"));
    await app.type(lockPassword, "wrong password");
    await app.click("Unlock");
    await app.waitForText("Invalid password");
    await unlock();
    assert.deepEqual(await app.list(), before);
});

step("locking the system locks the app, also when it is already locked", async () => {
    await app.select("Mail");
    const before = await app.list();
    app.lockSystem();
    await app.waitForText("The program is locked");
    await assert.rejects(app.call("server_vault_contents"), /locked/);
    // A half-typed password doesn't stay there
    await app.type(lockPassword, "half of the pass");
    app.lockSystem();
    await app.wait("an empty field", name => appTest.find(name)?.value === "", lockPassword);
    await unlock();
    assert.deepEqual(await app.list(), before);
});

step("the app locks itself after a while, but not when that is turned off", async () => {
    const setTimeout = async minutes => {
        await app.run(value => {
            const settings = JSON.parse(localStorage.getItem("settings"));
            localStorage.setItem("settings", JSON.stringify({ ...settings, lock_timeout: value }));
        }, minutes);
        await app.reload();
    };
    const { lock_timeout: usual } = await app.run(() => JSON.parse(localStorage.getItem("settings")));
    await setTimeout(0);
    await app.waitForItem("Home");
    await app.clickAt(600, 600);
    await sleep(1000);
    assert.ok(!(await app.text()).includes("The program is locked"));
    await setTimeout(0.02);
    await app.waitForText("The program is locked");
    await setTimeout(usual);
    await unlock();
});

step("signing out leaves nothing in the view", async () => {
    await app.menu("Tools", "Server account");
    await app.click("Sign out");
    await app.waitForText("I have an invitation");
    await app.clickOn(".ant-modal-close");
    await app.waitForNoPopup();
    await app.waitForText(startTitle);
    assert.deepEqual(await app.list(), []);
});

step("nothing has caused errors in the console", () => {
    assert.deepEqual(app.problems, []);
});

step("the app closes", async () => {
    // The answer to the click may not arrive before the app closes
    await app.menu("File", "Exit").catch(() => undefined);
    await waitFor("the app to close", () => !app.isRunning(), 10_000);
});
