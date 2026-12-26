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
    type JsonObject,
    type ReadDrafts,
    addField,
    createDraft,
    join,
    toList,
    toObject,
    toText,
} from "./Draft.ts";

/** The types of 1Password that this app also has, and the keys of their fields. */
const categories: Record<string, { type?: string; fields: Record<string, string> }> = {
    "002": {
        type: "card",
        fields: {
            cardholder: "cardholder",
            ccnum: "cardNumber",
            cvv: "securityCode",
            expiry: "expiryDate",
            pin: "pin",
            bank: "issuer",
        },
    },
    "004": { type: "address", fields: { company: "organization", defphone: "phone", email: "email" } },
    "112": {
        type: "apiKey",
        fields: { hostname: "domain", username: "keyId", credential: "apiKey", expires: "expiryDate" },
    },
    "114": { type: "sshKey", fields: {} },
};

/** Everything else is a login, also a server or an email account. */
const loginCategory = { fields: { username: "userName", password: "password" } };

const nameFields = ["firstname", "initial", "lastname"];

/** Gets the text of a value and whether to hide it. The key tells the type of the value. */
const readValue = (key: string, value: unknown): { text: string; isSecret?: boolean } => {
    const parts = toObject(value);
    switch (key) {
        case "concealed":
        case "totp":
            return { text: toText(value), isSecret: true };
        case "date":
            // In seconds. The time of the day is only for keeping the date the same everywhere
            return { text: typeof value === "number" ? new Date(value * 1000).toISOString().slice(0, 10) : "" };
        case "monthYear": {
            const [, year, month] = /^(\d{4})(\d{2})$/.exec(toText(value)) ?? [];
            return { text: year ? `${month}/${year}` : toText(value) };
        }
        case "email":
            return { text: toText(parts.email_address) || toText(value) };
        case "address":
            return { text: join([parts.street, join([parts.zip, parts.city], " "), parts.state, parts.country], "\n") };
        default:
            return { text: toText(value) };
    }
};

const readSection = (draft: Draft, fields: Record<string, string>, section: JsonObject) => {
    for (const { id, title, value } of toList(section.fields).map(toObject)) {
        const fieldId = toText(id);
        // The name is joined from these
        if (draft.type === "address" && nameFields.includes(fieldId)) {
            continue;
        }
        for (const [kind, content] of Object.entries(toObject(value))) {
            const parts = toObject(content);
            if (kind === "sshKey") {
                draft.values.privateKey = toText(parts.privateKey);
                draft.values.publicKey = toText(toObject(parts.metadata).publicKey);
            } else if (kind === "address" && draft.type === "address" && !draft.values.street) {
                const { street, city, zip, state, country } = parts;
                const values = { street, city, postalCode: zip, region: state, country };
                for (const [key, part] of Object.entries(values)) {
                    draft.values[key] = toText(part);
                }
            } else if (kind === "totp" && !draft.otp && !draft.type) {
                draft.otp = toText(content);
            } else if (kind === "file" || kind === "reference") {
                // An attached file, or a link to another item
                draft.isIncomplete ||= kind === "file";
            } else {
                const { text, isSecret } = readValue(kind, content);
                const key = fields[fieldId];
                if (key && !draft.values[key]) {
                    draft.values[key] = text;
                } else {
                    addField(draft, toText(title) || toText(section.title), text, isSecret);
                }
            }
        }
    }
};

const readItem = (item: JsonObject, folder: string) => {
    const [details, overview] = [toObject(item.details), toObject(item.overview)];
    const { type, fields } = categories[toText(item.categoryUuid)] ?? { ...loginCategory, type: undefined };
    const urls = toList(overview.urls).map(url => toText(toObject(url).url));
    const draft = createDraft({
        name: toText(overview.title),
        folder,
        type,
        urls: [toText(overview.url), ...urls],
        notes: toText(details.notesPlain),
        tags: toList(overview.tags).map(toText),
        isIncomplete: Boolean(details.documentAttributes),
    });
    for (const { designation, name, id, value, fieldType } of toList(details.loginFields).map(toObject)) {
        if (designation === "username" && !draft.values.userName) {
            draft.values.userName = toText(value);
        } else if (designation === "password" && !draft.values.password) {
            draft.values.password = toText(value);
        } else if (fieldType !== "C" && fieldType !== "B" && fieldType !== "I") {
            // Other than the checkboxes and buttons of the page
            addField(draft, toText(name) || toText(id), value, fieldType === "P" || undefined);
        }
    }
    if (details.password) {
        draft.values.password ||= toText(details.password);
    }
    const sections = toList(details.sections).map(toObject);
    if (type === "address") {
        const names = new Map(
            sections
                .flatMap(section => toList(section.fields).map(toObject))
                .map(({ id, value }) => [id, toText(toObject(value).string)])
        );
        draft.values.fullName = join(
            nameFields.map(name => names.get(name)),
            " "
        );
    }
    for (const section of sections) {
        readSection(draft, fields, section);
    }
    return draft;
};

/**
 * Reads the data of a 1PUX file.
 * @param data The contents of `export.data`.
 * @returns The entries.
 */
const readOnePassword = (data: JsonObject): ReadDrafts => ({
    drafts: toList(data.accounts)
        .flatMap(account => toList(toObject(account).vaults).map(toObject))
        .flatMap(({ attrs, items }) =>
            toList(items)
                .map(toObject)
                // An empty vault can have an item without contents
                .filter(item => item.overview || item.details)
                .map(item => readItem(item, toText(toObject(attrs).name)))
        ),
});

export { readOnePassword };
