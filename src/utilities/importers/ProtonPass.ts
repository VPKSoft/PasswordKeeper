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

import {
    type Draft,
    ExportError,
    type JsonObject,
    type ReadDrafts,
    addField,
    addOthers,
    createDraft,
    join,
    toList,
    toObject,
    toText,
} from "./Draft.ts";

/** An item of Proton Pass, from either of its file formats. */
type ProtonItem = {
    type: string;
    name: string;
    note: string;
    folder: string;
    aliasEmail: string;
    content: JsonObject;
};

/** In these states the item isn't in use. */
const trashedState = 2;
/** The modes of an address that tell never to fill in on the page, or have a pattern instead of an address. */
const neverMode = 2;
const patternModes = [4, 5];

const securityNames = ["", "WPA", "WPA2", "WPA3", "WEP"];

/** Adds the fields that the user has added. */
const addExtraFields = (draft: Draft, fields: unknown) => {
    for (const { fieldName, type, data } of toList(fields).map(toObject)) {
        const { content, totpUri, timestamp } = toObject(data);
        const isTotp = type === "totp";
        if (isTotp && !draft.otp && !draft.type) {
            draft.otp = toText(totpUri);
        } else {
            addField(draft, toText(fieldName), totpUri ?? content ?? timestamp, isTotp || type === "hidden");
        }
    }
};

const readLogin = (draft: Draft, content: JsonObject) => {
    const { itemEmail, itemUsername, password, totpUri, urls, autofillUrls, passkeys } = content;
    draft.values = { userName: toText(itemUsername) || toText(itemEmail), password: toText(password) };
    draft.otp = toText(totpUri);
    if (itemUsername && itemEmail !== itemUsername) {
        addField(draft, "Email", itemEmail);
    }
    const addresses = toList(autofillUrls).map(toObject);
    for (const { url, mode } of addresses) {
        if (mode === neverMode || patternModes.includes(Number(mode))) {
            addField(draft, "URL", url);
        } else {
            draft.urls.push(toText(url));
        }
    }
    if (addresses.length === 0) {
        draft.urls = toList(urls).map(toText);
    }
    // They are in a format that only Proton Pass uses
    draft.isIncomplete = toList(passkeys).length > 0;
};

const readCard = (draft: Draft, content: JsonObject) => {
    const [, year, month] = /^(\d{4})-(\d{2})/.exec(toText(content.expirationDate)) ?? [];
    draft.type = "card";
    draft.values = {
        cardholder: toText(content.cardholderName),
        cardNumber: toText(content.number),
        securityCode: toText(content.verificationNumber),
        expiryDate: year ? `${month}/${year}` : toText(content.expirationDate),
        pin: toText(content.pin),
    };
    const used = ["cardholderName", "number", "verificationNumber", "expirationDate", "pin", "cardType"];
    addOthers(draft, content, used);
};

const readIdentity = (draft: Draft, content: JsonObject) => {
    const names = ["firstName", "middleName", "lastName"];
    const fields: Record<string, string> = {
        fullName: "fullName",
        organization: "organization",
        streetAddress: "street",
        zipOrPostalCode: "postalCode",
        city: "city",
        stateOrProvince: "region",
        countryOrRegion: "country",
        phoneNumber: "phone",
        email: "email",
    };
    draft.type = "address";
    draft.values = Object.fromEntries(Object.entries(fields).map(([from, to]) => [to, toText(content[from])]));
    draft.values.fullName ||= join(
        names.map(name => content[name]),
        " "
    );
    addOthers(draft, content, [...Object.keys(fields), ...(content.fullName ? [] : names)]);
};

const readSshKey = (draft: Draft, content: JsonObject) => {
    draft.type = "sshKey";
    draft.values = { privateKey: toText(content.privateKey), publicKey: toText(content.publicKey) };
    addOthers(draft, content, ["privateKey", "publicKey"]);
};

const readWifi = (draft: Draft, content: JsonObject) => {
    draft.values = { password: toText(content.password) };
    addField(draft, "SSID", content.ssid);
    addField(draft, "Security", securityNames[Number(content.security)] ?? content.security);
    addOthers(draft, content, ["password", "ssid", "security"]);
};

/**
 * Converts an item of Proton Pass.
 * @param item The item.
 * @returns The draft.
 */
const createProtonDraft = ({ type, name, note, folder, aliasEmail, content }: ProtonItem): Draft => {
    const draft = createDraft({ name, folder, notes: note });
    if (type === "login") {
        readLogin(draft, content);
    } else if (type === "creditCard") {
        readCard(draft, content);
    } else if (type === "identity") {
        readIdentity(draft, content);
    } else if (type === "sshKey") {
        readSshKey(draft, content);
    } else if (type === "wifi") {
        readWifi(draft, content);
    } else if (type === "alias") {
        draft.values = { userName: aliasEmail };
    } else {
        addOthers(draft, content, []);
    }
    // Lists like extraWorkDetails, and the sections of the newer types
    for (const [key, value] of Object.entries(content)) {
        if (/^extra.*Details$/.test(key)) {
            addExtraFields(draft, value);
        } else if (key === "sections" || key === "extraSections") {
            for (const section of toList(value).map(toObject)) {
                addExtraFields(draft, section.sectionFields);
            }
        }
    }
    return draft;
};

/** Gets the names of the folders of a vault, with the folders they are in. */
const getFolderPaths = (vault: JsonObject) => {
    const folders = new Map(
        toList(vault.folders)
            .map(toObject)
            .map(folder => [folder.folderId, folder])
    );
    return (folderId: unknown) => {
        const path: string[] = [];
        // A damaged file could have a folder inside itself
        for (let folder = folders.get(folderId); folder && path.length < folders.size; ) {
            path.unshift(toText(folder.name));
            folder = folders.get(folder.parentFolderId);
        }
        return join([vault.name, ...path], "/");
    };
};

/**
 * Reads the JSON of Proton Pass.
 * @param data The contents.
 * @returns The entries.
 */
const readProtonPass = (data: JsonObject): ReadDrafts => {
    if (data.encrypted === true) {
        throw new ExportError("encrypted");
    }
    const drafts = Object.values(toObject(data.vaults))
        .map(toObject)
        .flatMap(vault => {
            const getPath = getFolderPaths(vault);
            return toList(vault.items)
                .map(toObject)
                .filter(({ state }) => state !== trashedState)
                .map(item => {
                    const { metadata, type, content, extraFields } = toObject(item.data);
                    const { name, note } = toObject(metadata);
                    const draft = createProtonDraft({
                        type: toText(type),
                        name: toText(name),
                        note: toText(note),
                        folder: getPath(item.folderId),
                        aliasEmail: toText(item.aliasEmail),
                        content: toObject(content),
                    });
                    addExtraFields(draft, extraFields);
                    draft.isIncomplete ||= toList(item.files).length > 0;
                    return draft;
                });
        });
    return { drafts };
};

export { createProtonDraft, readProtonPass };
