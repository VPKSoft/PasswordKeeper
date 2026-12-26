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

import { type CsvRecord, type CsvTable, parseCsv } from "./Csv.ts";
import { type Draft, type ReadDrafts, addField, createDraft, join, toLabel, toList, toObject } from "./Draft.ts";
import { readLastPassNote } from "./LastPassNote.ts";
import { createProtonDraft } from "./ProtonPass.ts";

/** The columns that mean the same in most of the files. */
type Columns = Partial<Record<"name" | "folder" | "userName" | "password" | "url" | "notes" | "otp", string>>;

/** A CSV file of a password manager. */
type CsvFormat = {
    /** The name to display. */
    name: string;
    /** The columns that together tell the format. */
    required: string[];
    /** Reads a line. Gives nothing if the line isn't an entry. */
    read: (record: CsvRecord, labels: Record<string, string>) => Draft | undefined;
};

/** Reads the common columns, and adds the others as fields except the ignored ones. */
const readColumns = (record: CsvRecord, labels: Record<string, string>, columns: Columns, ignored: string[] = []) => {
    const get = (column?: string) => (column ? (record[column] ?? "") : "");
    const draft = createDraft({
        name: get(columns.name),
        folder: get(columns.folder),
        values: { userName: get(columns.userName), password: get(columns.password) },
        urls: [get(columns.url)],
        otp: get(columns.otp),
        notes: get(columns.notes),
    });
    const used = [...Object.values(columns), ...ignored];
    for (const [column, value] of Object.entries(record)) {
        if (!used.includes(column)) {
            addField(draft, labels[column], value);
        }
    }
    return draft;
};

const parseJson = (text: string): unknown => {
    try {
        return JSON.parse(text);
    } catch {
        return undefined;
    }
};

const splitTags = (text = "") => text.split(/[,;]/);

const readBitwarden: CsvFormat["read"] = (record, labels) => {
    const columns = {
        name: "name",
        folder: record.folder ? "folder" : "collections",
        userName: "login_username",
        password: "login_password",
        notes: "notes",
        otp: "login_totp",
    };
    const ignored = ["folder", "collections", "type", "favorite", "reprompt", "archiveddate", "fields", "login_uri"];
    const draft = readColumns(record, labels, columns, ignored);
    draft.urls = parseCsv(record.login_uri).flat();
    // The file doesn't tell which of the fields are hidden, nor where the lines of a value end
    const fields: [string, string][] = [];
    for (const line of (record.fields ?? "").split(/\r?\n/)) {
        const end = line.indexOf(": ");
        const last = fields.at(-1);
        if (end >= 0) {
            fields.push([line.slice(0, end), line.slice(end + 2)]);
        } else if (last) {
            last[1] += `\n${line}`;
        } else {
            fields.push(["", line]);
        }
    }
    for (const [name, value] of fields) {
        addField(draft, name, value.trimEnd(), true);
    }
    return draft;
};

const readLastPass: CsvFormat["read"] = (record, labels) => {
    const columns = {
        name: "name",
        folder: "grouping",
        userName: "username",
        password: "password",
        url: "url",
        notes: "extra",
        otp: "totp",
    };
    const draft = readColumns(record, labels, columns, ["fav"]);
    draft.folder = draft.folder === "(none)" ? "" : draft.folder.replaceAll("\\", "/");
    if (record.url === "http://sn") {
        draft.urls = [];
        readLastPassNote(draft);
    }
    return draft;
};

const readNordPass: CsvFormat["read"] = (record, labels) => {
    const { cardnumber, expirydate, full_name: fullName, type } = record;
    const others = Object.entries(record).filter(([column]) => column !== "name");
    if (others.every(([, value]) => value === "")) {
        // A folder is also on a line of its own
        return undefined;
    }
    const isCard = type === "credit_card" || (!type && cardnumber !== "");
    const isAddress = type === "identity" || (!type && !isCard && Boolean(fullName));
    const columns: Columns = { name: "name", folder: "folder", notes: "note" };
    const ignored = ["type", "additional_urls", "custom_fields"];
    let draft: Draft;
    if (isCard) {
        ignored.push("cardholdername", "cardnumber", "cvc", "pin", "expirydate");
        draft = readColumns(record, labels, columns, ignored);
        draft.type = "card";
        draft.values = {
            cardholder: record.cardholdername,
            cardNumber: cardnumber,
            securityCode: record.cvc,
            pin: record.pin ?? "",
            expiryDate: expirydate,
        };
    } else if (isAddress) {
        const own = [
            "full_name",
            "phone_number",
            "email",
            "address1",
            "address2",
            "city",
            "country",
            "state",
            "zipcode",
        ];
        draft = readColumns(record, labels, columns, [...ignored, ...own]);
        draft.type = "address";
        draft.values = {
            fullName,
            phone: record.phone_number,
            email: record.email,
            street: join([record.address1, record.address2], "\n"),
            city: record.city,
            country: record.country,
            region: record.state,
            postalCode: record.zipcode,
        };
    } else {
        const login = { ...columns, userName: "username", password: "password", url: "url" };
        draft = readColumns(record, labels, login, ignored);
        draft.urls.push(...toList(parseJson(record.additional_urls ?? "")).map(String));
    }
    const fields = parseJson(record.custom_fields ?? "");
    if (Array.isArray(fields)) {
        for (const field of fields.map(toObject)) {
            addField(draft, String(field.label ?? field.name ?? ""), field.value, field.type === "hidden" || undefined);
        }
    } else {
        addField(draft, "Custom fields", record.custom_fields, true);
    }
    return draft;
};

const readDashlanePayment: CsvFormat["read"] = (record, labels) => {
    const { type, account_name: accountName, account_holder: holder, cc_number: cardNumber } = record;
    if (type === "bank" || !cardNumber) {
        return readColumns(record, labels, { name: record.name ? "name" : "account_name", notes: "note" }, ["type"]);
    }
    const used = ["type", "account_name", "account_holder", "cc_number", "code", "issuing_bank", "country"];
    const columns = { name: "name", notes: "note" };
    const draft = readColumns(record, labels, columns, [...used, "expiration_month", "expiration_year"]);
    draft.name ||= accountName || record.issuing_bank;
    draft.type = "card";
    draft.values = {
        // The name of the cardholder can be in either of these
        cardholder: holder || accountName,
        cardNumber,
        securityCode: record.code,
        expiryDate: join([record.expiration_month, record.expiration_year], "/"),
        issuer: record.issuing_bank,
    };
    addField(draft, labels.country, record.country);
    return draft;
};

const readDashlanePersonalInfo: CsvFormat["read"] = (record, labels) => {
    const draft = readColumns(record, labels, { name: "item_name" }, ["type"]);
    draft.name ||= join([record.first_name, record.middle_name, record.last_name], " ") || toLabel(record.type);
    if (record.type === "address") {
        const own = ["address", "zip", "city", "state", "country", "address_recipient", "phone_number", "email"];
        draft.type = "address";
        draft.fields = readColumns(record, labels, { name: "item_name" }, ["type", ...own]).fields;
        draft.values = {
            fullName: record.address_recipient,
            street: record.address,
            postalCode: record.zip,
            city: record.city,
            region: record.state,
            country: record.country,
            phone: record.phone_number,
            email: record.email,
        };
    }
    return draft;
};

const readProton: CsvFormat["read"] = record => {
    const { type, note, email, url } = record;
    const urls = toList(parseJson(record.autofillurls ?? ""));
    // The contents of these are JSON in the column of the note
    const inNote = ["creditCard", "identity"].includes(type) ? toObject(parseJson(note)) : {};
    const { note: ownNote, ...inside } = inNote;
    const hasInside = Object.keys(inNote).length > 0;
    const content = hasInside
        ? inside
        : {
              itemEmail: email,
              itemUsername: record.username,
              password: record.password,
              totpUri: record.totp,
              ...(urls.length > 0 ? { autofillUrls: urls } : { urls: url.split(", ") }),
          };
    return createProtonDraft({
        type,
        name: record.name,
        note: hasInside ? String(ownNote ?? "") : note,
        folder: record.vault,
        aliasEmail: email,
        content,
    });
};

/** The formats. The first one that has all of its columns in the file is used, so the most specific ones are first. */
const csvFormats: CsvFormat[] = [
    { name: "Bitwarden", required: ["name", "login_uri", "login_username", "login_password"], read: readBitwarden },
    { name: "LastPass", required: ["url", "username", "password", "extra", "name", "grouping"], read: readLastPass },
    { name: "NordPass", required: ["name", "url", "cardholdername", "cardnumber", "cvc", "note"], read: readNordPass },
    { name: "Proton Pass", required: ["type", "name", "url", "note", "totp", "createtime", "vault"], read: readProton },
    {
        name: "Dashlane",
        required: ["username", "username2", "username3", "title", "password", "note", "url"],
        read: (record, labels) => {
            const columns = {
                name: "title",
                folder: "category",
                userName: "username",
                password: "password",
                url: "url",
                notes: "note",
                otp: record.otpurl ? "otpurl" : "otpsecret",
            };
            return readColumns(record, labels, columns);
        },
    },
    { name: "Dashlane", required: ["type", "account_name", "account_holder", "cc_number"], read: readDashlanePayment },
    {
        name: "Dashlane",
        required: ["type", "number", "name", "issue_date", "expiration_date"],
        read: (record, labels) => {
            const draft = readColumns(record, labels, {}, ["type", "number"]);
            draft.name = join([toLabel(record.type), record.name], ", ");
            addField(draft, labels.number, record.number, true);
            return draft;
        },
    },
    { name: "Dashlane", required: ["type", "first_name", "last_name", "item_name"], read: readDashlanePersonalInfo },
    {
        name: "Firefox",
        required: ["url", "username", "password", "httprealm", "formactionorigin"],
        read: (record, labels) => {
            if (record.url.startsWith("chrome://")) {
                // The keys of the browser itself for synchronizing
                return undefined;
            }
            const ignored = ["formactionorigin", "guid", "timecreated", "timelastused", "timepasswordchanged"];
            const columns = { userName: "username", password: "password", url: "url" };
            return readColumns(record, labels, columns, ignored);
        },
    },
    {
        name: "KeePassXC",
        required: ["group", "title", "username", "password", "url", "notes"],
        read: (record, labels) => {
            const columns = {
                name: "title",
                folder: "group",
                userName: "username",
                password: "password",
                url: "url",
                notes: "notes",
                otp: "totp",
            };
            const draft = readColumns(record, labels, columns, ["icon", "last modified", "created"]);
            // Everything is in the same first group
            draft.folder = draft.folder.split("/").slice(1).join("/");
            return draft;
        },
    },
    {
        name: "1Password",
        required: ["title", "url", "username", "password", "favorite", "archived", "notes"],
        read: (record, labels) => {
            const columns = {
                name: "title",
                userName: "username",
                password: "password",
                url: "url",
                notes: "notes",
                otp: "otpauth",
            };
            const draft = readColumns(record, labels, columns, ["favorite", "archived", "tags"]);
            draft.tags = splitTags(record.tags);
            return draft;
        },
    },
    {
        name: "Apple",
        required: ["title", "url", "username", "password", "otpauth"],
        read: (record, labels) => {
            const columns = { name: "title", userName: "username", password: "password", url: "url", notes: "notes" };
            return readColumns(record, labels, { ...columns, otp: "otpauth" });
        },
    },
    {
        name: "Chrome / Edge",
        required: ["name", "url", "username", "password"],
        read: (record, labels) => {
            const columns = { name: "name", userName: "username", password: "password", url: "url", notes: "note" };
            return readColumns(record, labels, columns);
        },
    },
];

/** The secure notes of Dashlane have so usual columns that there must be nothing else. */
const isDashlaneNotes = ({ columns }: CsvTable) => columns.join().toLowerCase() === "title,note";

/**
 * Reads the CSV file of a password manager.
 * @param table The contents of the file.
 * @returns The name of the password manager and its entries, or `undefined` if the file isn't known.
 */
const readCsvFormat = (table: CsvTable): (ReadDrafts & { format: string }) | undefined => {
    const names = table.columns.map(name => name.toLowerCase());
    const labels = Object.fromEntries(table.columns.map(name => [name.toLowerCase(), toLabel(name)]));
    if (isDashlaneNotes(table)) {
        const drafts = table.records.map(({ title, note }) => createDraft({ name: title, notes: note }));
        return { format: "Dashlane", drafts };
    }
    const format = csvFormats.find(({ required }) => required.every(name => names.includes(name)));
    return (
        format && { format: format.name, drafts: table.records.flatMap(record => format.read(record, labels) ?? []) }
    );
};

export { readCsvFormat };
