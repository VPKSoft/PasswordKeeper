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
// Takes the pictures of the help pages from the test copy of the app, which "npm run test-app" builds:
//
//   node tests/app/help-screenshots.mjs [--fi] [folder]
//
// Look at the pictures before copying them to PasswordKeeper-help/docs/img, or those in Finnish (--fi) to
// PasswordKeeper-help/i18n/fi/docusaurus-plugin-content-docs/current/img. Everything in them is made up.

import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
import { hostname, userInfo } from "node:os";
import { join, resolve } from "node:path";
import { createUsers, deleteAppData, startApp } from "./support/app.mjs";
import { outputFile, outputFolder } from "./support/paths.mjs";
import { sleep } from "./support/processes.mjs";
import { password, startServer } from "./support/server.mjs";
import { createTranslate } from "./support/texts.mjs";

const args = process.argv.slice(2);
const locale = args.includes("--fi") ? "fi" : "en";
const folder = resolve(args.find(arg => arg !== "--fi") ?? join(outputFolder, locale === "fi" ? "help-fi" : "help"));
mkdirSync(folder, { recursive: true });
const examplePassword = "example-Pass1";
const exampleAddress = "https://localhost:8443";
const exampleServerCode = "ABCDEF-GHJKMN-PQRSTV-WXYZ01-234567";
const menuArea = { x: 0, y: 0, width: 420, height: 350 };
const toolbarArea = { x: 4, y: 91, width: 296, height: 43 };

// The names in the pictures. The English ones are used as they are
const names = {
    Admin: "Pääkäyttäjä",
    Bank: "Pankki",
    "Bank card": "Pankkikortti",
    "Customer number": "Asiakasnumero",
    Home: "Koti",
    Hotel: "Hotelli",
    Library: "Kirjasto",
    Mail: "Sähköposti",
    Office: "Toimisto",
    "Old forum": "Vanha foorumi",
    "Phone banking code": "Puhelinpankin koodi",
    Printer: "Tulostin",
    Projects: "Projektit",
    Support: "Tuki",
    Trains: "Junat",
    Travel: "Matkat",
    "Web shop": "Verkkokauppa",
    "Wi-Fi": "Wi-Fi",
};
/** Gets a text of the app or a name of the pictures in the language of the pictures. */
const t = createTranslate(locale, names);

deleteAppData();
const server = await startServer();
let app;

/** Takes a picture without the names of this computer and its user, as the pictures are public. */
const shoot = async (name, area) => {
    const replaced = [
        [hostname(), "maria-laptop"],
        [server.host, "localhost:8443"],
        [outputFolder, "C:\\Users\\maria\\Documents"],
    ];
    // The buttons and popups have stopped moving, and the mouse is over nothing
    await sleep(700);
    const text = await app.run(names => {
        const replace = value =>
            names.reduce((result, [from, to]) => {
                const index = result.toLowerCase().indexOf(from.toLowerCase());
                return index < 0 ? result : result.slice(0, index) + to + result.slice(index + from.length);
            }, value);
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        while (walker.nextNode()) {
            const node = walker.currentNode;
            const value = replace(node.data);
            if (value !== node.data) {
                node.data = value;
            }
        }
        const fields = appTest.findAll("input, textarea").map(field => field.value);
        return [document.body.innerText, ...fields].join("\n");
    }, replaced);
    for (const secret of [hostname(), userInfo().username]) {
        assert.ok(!text.toLowerCase().includes(secret.toLowerCase()), `${name} has a name of this computer`);
    }
    await app.screenshot(join(folder, `${name}.png`), area);
    console.log(name);
};

const content = (name, domain, userName, more) =>
    JSON.stringify({ name: t(name), domain, userName, password: examplePassword, notes: "", tags: "", ...more });

const saveEntries = saved => app.call("server_change_entries", { changes: { saved, deleted: [] } });

/** Saves a new version of an entry, like another device would. */
const change = async (name, ...values) => {
    const { entries } = await app.call("server_vault_contents");
    const { id, directoryId, revision } = entries.find(entry => JSON.parse(entry.content).name === t(name));
    await saveEntries([{ id, directoryId, revision, content: content(name, ...values) }]);
};

const openVault = async () => {
    await app.reload();
    await app.expand(t("Home"));
    await app.expand(t("Office"));
};

const closePopup = async () => {
    await app.clickOn(".ant-modal-close", -1);
    await app.waitForNoPopup();
};

const openSharing = async name => {
    await app.select(t(name));
    await app.menu(t("Items"), t("Sharing"));
    await app.waitForText(t("Sharing: {{name}}", { name: t(name) }));
};

const save = async () => {
    await app.click(t("Save"));
    await app.wait("the changes to be saved", text => appTest.find(".ant-modal button", { text })?.disabled, t("Save"));
};

const takePictures = async () => {
    // The page reads the language when it is loaded
    await app.wait("the settings", () => localStorage.getItem("settings"));
    await app.run(value => {
        const settings = JSON.parse(localStorage.getItem("settings"));
        localStorage.setItem("settings", JSON.stringify({ ...settings, locale: value }));
    }, locale);
    await app.reload();

    // Signing in
    await app.waitForText(t("I have an invitation"));
    await shoot("sign_in");
    // The server isn't known yet, so its code is asked for
    await app.fill("server", server.address);
    await app.fill("userName", "maria");
    await app.fill("password", password);
    await app.click(t("Sign in"));
    await app.fill("serverCode", exampleServerCode);
    await app.fill("server", exampleAddress);
    await shoot("server_code");
    await app.click(t("Set up a new server"));
    await app.fill("code", "ABCD-EFGH-JKLM");
    await app.fill("userName", "admin");
    await app.fill("displayName", t("Admin"));
    await app.fill("newPassword", password);
    await app.fill("newPasswordAgain", password);
    // The last ones, so that the view is scrolled to them
    await app.fill("serverCode", exampleServerCode);
    await app.fill("server", exampleAddress);
    await shoot("setup");
    await closePopup();

    const keys = await createUsers(app, server, { bob: "member", carol: "member" });
    await app.signInAs(server, "admin", keys.admin);
    const maria = { userName: "maria", displayName: "Maria", role: "manager" };
    const { text: invitation } = await app.call("server_invite_user", maria);
    await app.call("server_sign_out");
    await app.reload();
    await app.click(t("I have an invitation"));
    await app.fill("invitation", invitation);
    await app.fill("newPassword", password);
    await app.fill("newPasswordAgain", password);
    await shoot("invitation");
    await app.click(t("Continue"));
    await app.waitForText(t("Write these keys down before you continue"));
    await shoot("keys");
    const [recoveryKey, accountKey] = await app.run(() =>
        appTest
            .findAll(".ant-modal .PasswordTextBox-textBox")
            .map(element => (element.querySelector("input") ?? element).value)
    );
    keys.maria = accountKey;
    await app.fill("confirmation", recoveryKey.slice(-8));
    await app.click(t("Create the account"));
    await app.waitForNoPopup();

    // The vault
    const [home] = await app.call("server_create_directory", { properties: JSON.stringify({ name: t("Home") }) });
    const [office] = await app.call("server_create_shared_directory", {
        properties: JSON.stringify({ name: t("Office") }),
    });
    const otpAuthKey = "otpauth://totp/Example:maria?secret=JBSWY3DPEHPK3PXP&issuer=Example";
    const toEntry = (directoryId, ...values) => ({ directoryId, revision: 0, content: content(...values) });
    await saveEntries([
        toEntry(home, "Library", "library.example.com", "maria"),
        toEntry(home, "Mail", "mail.example.com", "maria", { otpAuthKey }),
        toEntry(home, "Web shop", "shop.example.com", "maria"),
        toEntry(home, "Old forum", "forum.example.com", "maria"),
        {
            directoryId: home,
            revision: 0,
            content: JSON.stringify({
                name: t("Bank card"),
                type: "card",
                typeFields: { cardholder: "Maria Example", cardNumber: "4111 1111 1111 1111", expiryDate: "12/30" },
                customFields: [
                    { id: 1, name: t("Customer number"), value: "12345" },
                    { id: 2, name: t("Phone banking code"), value: "example", isSecret: true },
                ],
                notes: "",
                tags: "",
            }),
        },
        toEntry(office, "Printer", "printer.example.com", "admin"),
        toEntry(office, "Wi-Fi", "", ""),
    ]);
    await change("Library", "library.example.com", "maria", { password: "example-Pass2" });
    await change("Library", "library.example.com", "maria.example", { password: "example-Pass3" });
    await openVault();
    await app.select(t("Library"));
    await shoot("vault");
    await shoot("toolbar", toolbarArea);
    for (const menu of ["File", "Items", "Tools"]) {
        await app.openMenu(t(menu));
        await shoot(`menu_${menu.toLowerCase()}`, menuArea);
    }
    await app.select(t("Mail"));
    await app.wait("the code", () => appTest.find(".CountDown"));
    await shoot("otp");
    await app.type("input", locale === "fi" ? "kauppa" : "shop");
    await shoot("search");

    // Types and fields
    await openVault();
    await app.select(t("Bank card"));
    await shoot("card");
    await app.clickOn(".App-PasswordEntryEditor .EntryEditor-showEmpty input");
    await shoot("card_short");
    await app.clickOn(".App-PasswordEntryEditor .EntryEditor-showEmpty input");
    await app.menu(t("Items"), t("Edit"));
    await app.waitForText(t("Add field"));
    await shoot("custom_fields");

    // Changing entries
    await openVault();
    await app.select(t("Home"));
    await app.menu(t("Items"), t("Add item"));
    for (const [index, value] of [t("Bank"), "bank.example.com", "maria"].entries()) {
        await app.type(".Popup-entryEditor input", value, index);
    }
    await shoot("add");
    await openVault();
    await app.select(t("Mail"));
    await app.menu(t("Items"), t("Edit"));
    await app.clickOn(".ant-modal svg[data-icon=qrcode]", -1);
    await app.waitForText(t("Read QR code"));
    await shoot("read_qr");
    await openVault();
    await app.select(t("Web shop"));
    await app.menu(t("Items"), t("Edit"));
    await app.waitForText(t("Modify entry: {{entry.name}}"));
    await change("Web shop", "shop.example.com", "maria", { password: "example-Pass4" });
    await app.type(".Popup-entryEditor input", "maria.example", 2);
    await app.click(t("Ok"));
    await app.waitForText(
        t(
            "The entry has been changed or deleted on another device. Save your version as the latest one? The other version stays among the earlier versions."
        )
    );
    await shoot("conflict");

    // Earlier versions and deleting
    await openVault();
    await app.select(t("Library"));
    await app.menu(t("Items"), t("Earlier versions"));
    await app.clickOn(".ant-modal tbody tr.ant-table-row td", 1);
    await shoot("history");
    await openVault();
    await app.select(t("Old forum"));
    await app.menu(t("Items"), t("Delete"));
    await app.click(t("Yes"));
    await app.waitForNoItem(t("Old forum"));
    await app.menu(t("Items"), t("Deleted entries"));
    await app.clickOn(".ant-modal tbody tr.ant-table-row td");
    await shoot("deleted");
    await openVault();
    await app.select(t("Home"));
    await app.menu(t("Items"), t("Delete"));
    await app.waitForText(
        t("Delete the folder '{{name}}' and everything in it? Number of entries: {{count}}. This can't be undone.")
    );
    await shoot("delete_folder");

    // Settings
    await openVault();
    await app.menu(t("Tools"), t("Settings"));
    await app.waitForText(t("Lock timeout (minutes)"));
    await shoot("settings");
    await openVault();
    await app.menu(t("File"), t("Note preferences"));
    await app.waitForText(t("Use HTML on notes"));
    await shoot("note_preferences");

    // Sharing
    await openVault();
    await app.menu(t("Items"), t("Add folder"));
    await app.fill("name", t("Projects"));
    await app.clickOn(".ant-modal .ant-checkbox-input");
    await shoot("new_folder");
    await openVault();
    await app.select(t("Web shop"));
    await app.menu(t("Items"), t("Edit"));
    await app.waitForText(t("Modify entry: {{entry.name}}"));
    const sharedOffice = t("{{name}} (shared)", { name: t("Office") });
    await app.clickOn(".Popup-directory .ant-select");
    await app.wait("the folders", text => appTest.find(".ant-select-item-option", { text }), sharedOffice);
    await shoot("move_to_shared");
    await openVault();
    await openSharing("Office");
    await app.choose(t("Choose a user or a group"), "Bob (bob)");
    await app.waitForText(t("Compare the numbers with the user before you share:"));
    await shoot("sharing_compare");
    await app.click(t("Add"));
    await save();
    await shoot("sharing");
    await app.click(t("Remove"));
    await save();
    await app.waitForText(
        t("The one who was removed may still know these passwords. Change them where they are used:")
    );
    await shoot("removed");

    // Importing
    await openVault();
    const old = {
        entries: [
            { id: 1, parentId: -1, name: t("Travel") },
            { id: 2, parentId: 1, name: t("Trains"), domain: "trains.example.com", password: examplePassword },
            { id: 3, parentId: 1, name: t("Hotel"), domain: "hotel.example.com", password: examplePassword },
        ],
        metaData: [],
    };
    const fileName = outputFile("passwords.pkd");
    const filePassword = "password of the file";
    assert.ok(await app.call("save_file", { jsonData: JSON.stringify(old), fileName, password: filePassword }));
    await app.chooseFile(t("Import a file"), fileName, filePassword, t("File"));
    await app.waitForText(t("Everything in the file is now on the server"));
    await shoot("import");

    // The admin
    await app.signInAs(server, "admin", keys.admin);
    const users = await app.call("server_users");
    const { id: groupId } = await app.call("server_add_group", { name: t("Support") });
    for (const [userName, isManager] of Object.entries({ maria: true, bob: false, carol: false })) {
        const { id: userId } = users.find(user => user.userName === userName);
        await app.call("server_add_group_member", { groupId, userId, isManager });
    }
    await app.menu(t("Tools"), t("Server account"));
    await app.waitForText(t("Invite a user"));
    await shoot("admin_users");
    await app.click(t("Audit log"));
    await app.waitForText(t("Invitation accepted"));
    await shoot("admin_audit");
    await app.click(t("Groups"));
    await app.waitForText(t("Support"));
    await app.clickOn(".ant-modal .ant-table-row-expand-icon");
    await shoot("admin_groups");
    await app.click(t("Users"));
    await app.click(t("Invite a user"));
    await app.fill("userName", "dave");
    await app.fill("displayName", "Dave");
    await shoot("admin_invite");
    await app.click(t("Create the invitation"));
    await app.waitForText(t("The invitation is ready"));
    await shoot("admin_invited");
    await app.click(t("Transfer the admin role"));
    await app.fill("userName", "erin");
    await app.fill("displayName", "Erin");
    await app.fill("password", password);
    await shoot("admin_transfer");

    // Groups, the account and locking
    await app.signInAs(server, "maria", keys.maria);
    await app.click(t("Show the groups"));
    await app.waitForText(t("Take into use"));
    await shoot("group_approve");
    for (let waiting = 2; waiting > 0; waiting--) {
        await app.click(t("Approve"));
        await app.wait(
            "the member to be approved",
            (text, count) => appTest.findAll(".ant-modal button", text).length < count,
            t("Approve"),
            waiting
        );
    }
    await app.click(t("Take into use"));
    await app.waitForNoText(t("Take into use"));
    await shoot("group");
    await app.click(t("Close"));
    await openSharing("Office");
    await app.choose(t("Choose a user or a group"), t("Support"));
    await app.click(t("Add"));
    await save();
    await shoot("sharing_group");
    await closePopup();

    // How the folder looks to the one it was shared with
    await app.signInAs(server, "bob", keys.bob);
    await app.expand(t("Office"));
    await app.select(t("Printer"));
    await shoot("shared_with_me");
    await app.signInAs(server, "maria", keys.maria);
    await app.menu(t("Tools"), t("Server account"));
    await app.waitForText(t("Key fingerprint"));
    await shoot("account");
    await closePopup();
    await app.clickOn("svg[data-icon=lock]");
    await app.waitForText(t("The program is locked. Click the view to unlock."));
    await app.clickAt(500, 400);
    await app.wait("the password field", () => appTest.find(".ant-modal input[type=password]"));
    await shoot("unlock");

    // Without a connection
    await app.call("server_sign_out");
    await server.stop();
    await app.signInAs(server, "maria", keys.maria);
    await app.waitForText(
        t("The server doesn't answer. You see the passwords as they were {{time}}, and can't change them.")
    );
    await app.expand(t("Home"));
    await app.select(t("Library"));
    await shoot("offline");
};

try {
    app = await startApp();
    await takePictures();
    console.log(`The pictures are in ${folder}`);
} catch (error) {
    await app?.screenshot(join(folder, "failed.png")).catch(() => undefined);
    console.error(error);
    process.exitCode = 1;
} finally {
    await app?.dispose();
    await server.dispose();
    deleteAppData();
}
