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
// Sharing between users, with two copies of the app.

import assert from "node:assert/strict";
import { createUsers } from "./support/app.mjs";
import { waitFor } from "./support/processes.mjs";
import { scenario } from "./support/scenario.mjs";

const folder = "Team ä";
const sharingTitle = `Sharing: ${folder}`;

let server;
let keys;
/** The app of Maria, who manages the shared folder. */
let maria;
/** The app of the others: first Bob, then Carol, and in the end the admin. */
let other;

const step = scenario(
    import.meta.url,
    async environment => {
        ({
            server,
            apps: [maria, other],
        } = environment);
        keys = await createUsers(maria, server, { bob: "member", carol: "member", maria: "manager" });
        await other.call("server_trust", { server: server.address, code: server.serverCode });
        await other.signInAs(server, "bob", keys.bob);
        await maria.waitForText("[maria @");
        await other.waitForText("[bob @");
    },
    2
);

/** Waits until a popup has nothing to save and isn't loading. */
const waitForSaved = (app, button = "Save") =>
    app.wait(
        "the changes to be saved",
        text =>
            appTest.find(".ant-modal button", { text })?.disabled &&
            !document.querySelector(".ant-modal .ant-spin-spinning"),
        button
    );

const save = async app => {
    await app.click("Save");
    await waitForSaved(app);
};

const close = async app => {
    assert.deepEqual(await app.errors(), []);
    await app.click("Close");
    await app.waitForNoPopup();
};

const synchronize = app => app.menu("File", "Get the latest changes");

const openSharing = async app => {
    await app.select(folder);
    await app.menu("Items", "Sharing");
    await app.waitForText(sharingTitle);
};

const getFolder = async app => {
    const { directories } = await app.call("server_vault_contents");
    return directories.find(({ isShared }) => isShared);
};

/** Finds the row of a table by its text, without the rows of the tables inside it. */
const findRow = async (app, text) => {
    const find = value =>
        appTest
            .findAll(".ant-modal .ant-table-row")
            .filter(row => !row.closest(".ant-table-expanded-row"))
            .findIndex(row => row.innerText.includes(value));
    await app.wait(`the row ${text}`, `value => (${find})(value) >= 0`, text);
    return await app.run(find, text);
};

const expandGroup = async (app, name) => {
    await app.clickOn(".ant-modal .ant-table-row-expand-icon", await findRow(app, name));
    await app.wait("the members", () => appTest.find(".ant-table-expanded-row"));
};

step("creating a shared folder opens its sharing", async () => {
    await maria.menu("Items", "Add folder");
    await maria.fill("name", folder);
    await maria.clickOn(".ant-modal .ant-checkbox-input");
    await maria.click("Ok");
    await maria.waitForText(sharingTitle);
    await maria.choose("Choose a user or a group", "Bob (bob)");
    await maria.waitForText("Compare the numbers");
    await maria.click("Add");
    await save(maria);
    await close(maria);
});

step("an entry added to the shared folder comes to the other user", async () => {
    await maria.select(folder);
    await maria.menu("Items", "Add item");
    await maria.type(".Popup-entryEditor input", "router");
    // The fourth field is the password
    await maria.type(".Popup-entryEditor input", "example-pass-1", 3);
    await maria.click("Ok");
    await maria.waitForItem("router");
    await synchronize(other);
    await other.expand(folder);
    await other.select("router");
    const { entries } = await other.call("server_vault_contents");
    assert.deepEqual(
        entries.map(({ content }) => JSON.parse(content).password),
        ["example-pass-1"]
    );
});

step("one who can only read isn't offered changes", async () => {
    const items = await other.enabledItems("Items");
    for (const item of ["Edit", "Delete"]) {
        assert.ok(!items.includes(item), item);
    }
    await openSharing(other);
    const buttons = await other.run(() =>
        appTest.findAll(".ant-modal button:not(.ant-modal-close)").map(button => button.innerText.trim())
    );
    assert.deepEqual(buttons, ["Close"]);
    await close(other);
});

step("with the permission to change entries the changes come back", async () => {
    await openSharing(maria);
    await maria.clickOn(".ant-table .Sharing-permission");
    await maria.click("Change entries", ".ant-select-item-option");
    await save(maria);
    await close(maria);

    await synchronize(other);
    await other.select("router");
    await waitFor("editing to be allowed", async () => (await other.enabledItems("Items")).includes("Edit"));
    await other.menu("Items", "Edit");
    await other.type(".Popup-entryEditor input", "router 2");
    await other.click("Ok");
    await other.waitForItem("router 2");
    await synchronize(maria);
    await maria.expand(folder);
    await maria.waitForItem("router 2");
    // The folder itself still belongs to its managers
    await other.select(folder);
    assert.ok(!(await other.enabledItems("Items")).includes("Delete"));
});

step("access changed by someone else meanwhile isn't overwritten", async () => {
    await openSharing(maria);
    await maria.choose("Choose a user or a group", "Carol (carol)");
    await maria.click("Add");
    // The same user on another device
    const { id, access } = await getFolder(maria);
    const grants = access.grants.map(grant =>
        grant.permission === "write" ? { ...grant, permission: "read" } : grant
    );
    await maria.call("server_set_directory_access", { id, revision: access.revision, grants });
    await maria.click("Save");
    await maria.waitForText("Get the latest version and try again");
    await waitForSaved(maria);
    assert.ok(!(await maria.text(".ant-modal .ant-table")).includes("carol"));
    const { access: latest } = await getFolder(maria);
    assert.deepEqual(latest.grants.map(({ permission }) => permission).sort(), ["manage", "read"]);
});

step("removing a user lists the passwords they know, and takes the folder away", async () => {
    // Other secrets than passwords must be listed too, but not what isn't secret
    const { id: directoryId } = await getFolder(maria);
    const contents = [
        { name: "office card", type: "card", typeFields: { pin: "0000" } },
        { name: "door", customFields: [{ id: 1, name: "Code", value: "1234", isSecret: true }] },
        { name: "office address", type: "address", typeFields: { city: "Helsinki" } },
    ];
    const saved = contents.map(content => ({ directoryId, revision: 0, content: JSON.stringify(content) }));
    await maria.call("server_change_entries", { changes: { saved, deleted: [] } });
    await maria.reload();
    await maria.expand(folder);
    await openSharing(maria);
    await openSharing(other);
    await maria.click("Remove");
    await save(maria);
    await maria.waitForText("may still know these passwords");
    const known = await maria.text(".ant-modal");
    for (const name of ["router 2", "office card", "door"]) {
        assert.ok(known.includes(name), name);
    }
    assert.ok(!known.includes("office address"));
    await maria.click("Close");
    await maria.waitForNoPopup();
    // Coming back to the window gets the changes. The open popup must close too
    await other.run(() => window.dispatchEvent(new Event("focus")));
    await other.waitForNoItem(folder);
    await other.waitForNoPopup();
    assert.deepEqual((await other.call("server_vault_contents")).entries, []);
});

step("a manager creates a group and shares the folder with it", async () => {
    await maria.menu("Tools", "Groups");
    await maria.waitForText("You are not in any group");
    await maria.type('.ant-modal input[aria-label="Name of the new group"]', "Operations");
    await maria.click("Create the group");
    await maria.waitForText("The group has only one manager");
    await maria.choose("Choose a user", "Carol (carol)");
    await maria.click("Add");
    await save(maria);
    await close(maria);
    await openSharing(maria);
    await maria.choose("Choose a user or a group", "Operations");
    await maria.click("Add");
    await save(maria);
    await close(maria);
});

step("a member gets the folder through the group", async () => {
    await other.signInAs(server, "carol", keys.carol);
    await other.expand(folder);
    await other.waitForItem("router 2");
    await other.menu("Tools", "Groups");
    await other.waitForText("Operations");
    assert.ok(!(await other.text(".ant-modal")).includes("Save"));
    await close(other);
});

step("the admin creates a group for others", async () => {
    await other.signInAs(server, "admin", keys.admin);
    await other.menu("Tools", "Server account");
    await other.click("Groups");
    await other.type('.ant-modal input[aria-label="Name of the new group"]', "Head office");
    await other.click("Create the group");
    await other.waitForText("Waiting for a manager");
    await expandGroup(other, "Head office");
    for (const name of ["Maria (maria)", "Bob (bob)"]) {
        await other.choose("Choose a user", name);
        await other.click("Add");
        await other.wait(
            `${name} in the group`,
            text => appTest.find(".ant-table-expanded-row .ant-table-tbody")?.innerText.includes(text),
            name
        );
    }
});

step("a manager approves the members and takes the group into use", async () => {
    await synchronize(maria);
    await maria.waitForText("These groups are waiting for you: Head office");
    await maria.click("Show the groups");
    await maria.waitForText("The admin has created this group");
    await maria.click("Approve");
    await maria.click("Take into use");
    await maria.waitForNoText("The admin has created this group");
    await waitForSaved(maria);
    await close(maria);
    await maria.waitForNoText("These groups are waiting");
    const { groups } = await maria.call("server_vault_contents");
    assert.equal(groups.find(({ name }) => name === "Head office").members.length, 2);
});

step("the key of the folder changes after the admin removes a member", async () => {
    const before = await getFolder(maria);
    await other.run(() => appTest.find(".ant-table-row-expand-icon-expanded").click());
    await other.wait("the group to close", () => !appTest.find(".ant-table-expanded-row"));
    await expandGroup(other, "Operations");
    await other.run(() =>
        appTest
            .findAll(".ant-table-expanded-row .ant-table-row")
            .find(row => row.innerText.includes("carol"))
            .querySelector("button")
            .click()
    );
    await other.waitForText("Remove the user from the group?");
    await other.click("Remove", ".ant-popconfirm button");
    await other.wait(
        "the member to be removed",
        () => !appTest.find(".ant-table-expanded-row").innerText.includes("carol")
    );
    // The app of a manager does it by itself. The server changes the revision of the access already before that, but only
    // a new key changes the revision of the folder, as its name is encrypted again
    await synchronize(maria);
    await waitFor("a new key", async () => (await getFolder(maria)).revision > before.revision);
    const { groups } = await maria.call("server_vault_contents");
    assert.equal(groups.find(({ name }) => name === "Operations").members.length, 1);
    await maria.waitForItem("router 2");
});

step("a group that is in use can't be deleted", async () => {
    await other.run(() =>
        appTest
            .findAll(".ant-modal .ant-table-row")
            .find(row => row.innerText.includes("Operations"))
            .querySelector("button.ant-btn-dangerous")
            .click()
    );
    await other.waitForText("Delete the group Operations?");
    await other.click("Delete", ".ant-popconfirm button");
    await other.waitForText("The group still has access to a shared folder");
});

step("the audit log tells what has been done", async () => {
    await other.click("Audit log");
    await other.waitForText("Shared folder created");
});

step("locking closes the popups with names in them", async () => {
    await maria.menu("Tools", "Groups");
    await maria.waitForText("Head office");
    // The timer locks the app the same way when a popup is open
    await maria.run(() => document.querySelector("svg[data-icon=lock]").closest("button").click());
    await maria.waitForText("The program is locked");
    await maria.waitForNoPopup();
    const text = await maria.text();
    for (const name of ["Head office", "Operations", folder, "Carol", "Bob"]) {
        assert.ok(!text.includes(name), name);
    }
});

step("without a connection the sharing can be seen but not changed", async () => {
    await maria.call("server_sign_out");
    await server.stop();
    await maria.signInAs(server, "maria", keys.maria);
    await maria.waitForText("The server doesn't answer. You see");
    await openSharing(maria);
    await maria.waitForText("Operations");
    const buttons = await maria.run(() => appTest.findAll(".ant-modal button").map(button => button.innerText.trim()));
    assert.ok(!buttons.includes("Save") && !buttons.includes("Remove"));
    await close(maria);
    await maria.menu("Tools", "Groups");
    await maria.waitForText("Head office");
    await close(maria);
});

step("nothing has caused errors in the console", () => {
    assert.deepEqual([...maria.problems, ...other.problems], []);
});
