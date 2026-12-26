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

import { generalId } from "../../misc/DataUtils.ts";
import { isSiteAddress, setFieldValue } from "../../misc/EntryTypes.ts";
import type { CustomField, DataEntry, Passkey } from "../../types/PasswordEntry.ts";

/** The longest name of a folder that the app accepts. */
const maxFolderLength = 200;

/** An entry of another password manager on its way to an entry of this app. */
type Draft = {
    name: string;
    /** The name of the folder, or an empty text if the entry is in no folder. */
    folder: string;
    /** The type of the entry in `EntryTypes.ts`, or `undefined` for a login. */
    type?: string;
    /** The values of the fields that the type has, by their keys. */
    values: Record<string, string>;
    /** The web addresses of a login. */
    urls: string[];
    /** The secret or the address for making one-time codes. */
    otp: string;
    notes: string;
    tags: string[];
    /** Everything that has no field of its own. */
    fields: Omit<CustomField, "id">[];
    passkeys: Passkey[];
    /** A value indicating whether the entry had something that can't be imported, like an attached file. */
    isIncomplete: boolean;
};

/** The entries of the file of another password manager. */
type ReadDrafts = {
    drafts: Draft[];
};

/** Why a file can't be imported. Each has an `export_<code>` text in the `vault` localization. */
type ExportErrorCode = "damaged" | "empty" | "encrypted" | "unknown";

/** An error in the file of another password manager. */
class ExportError extends Error {
    code: ExportErrorCode;

    constructor(code: ExportErrorCode) {
        super(code);
        this.code = code;
    }
}

const createDraft = (values: Partial<Draft>): Draft => ({
    name: "",
    folder: "",
    values: {},
    urls: [],
    otp: "",
    notes: "",
    tags: [],
    fields: [],
    passkeys: [],
    isIncomplete: false,
    ...values,
});

type JsonObject = Record<string, unknown>;

// The files can contain anything, so the values are not always what they should be.
const toText = (value: unknown) => {
    if (typeof value === "number" || typeof value === "boolean") {
        return String(value);
    }
    return typeof value === "string" ? value : "";
};

const toObject = (value: unknown): JsonObject =>
    typeof value === "object" && value !== null && !Array.isArray(value) ? (value as JsonObject) : {};

const toList = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

/** Joins the parts that aren't empty. */
const join = (parts: unknown[], separator: string) =>
    parts
        .map(part => toText(part).trim())
        .filter(Boolean)
        .join(separator);

/**
 * Makes a name to display from the name of a property, e.g. "Routing number" from `routingNumber` or `routing_number`.
 * @param key The name of the property.
 * @returns The name.
 */
const toLabel = (key: string) => {
    const words = key
        .replace(/([a-z\d])([A-Z])/g, "$1 $2")
        .replaceAll("_", " ")
        .trim()
        .toLowerCase();
    return words.charAt(0).toUpperCase() + words.slice(1);
};

const secretPattern =
    /passw|passphrase|\bpin\b|secret|\bcv[cv]\b|\bssn\b|social security|\b(account|passport|licen[cs]e|identification) (number|no)\b|\biban\b|\btoken\b|private|recovery|backup code|\botp\b|\btotp\b/i;

/**
 * Adds a field, if it has a value.
 * @param draft The draft to change.
 * @param name The name of the field.
 * @param value The value.
 * @param isSecret A value indicating whether to hide the value, or `undefined` to decide by the name.
 */
const addField = (draft: Draft, name: string, value: unknown, isSecret?: boolean) => {
    const text = toText(value);
    if (text.trim() !== "") {
        draft.fields.push({
            name: name.trim(),
            value: text,
            ...((isSecret ?? secretPattern.test(name)) && { isSecret: true }),
            ...(/[\r\n]/.test(text) && { isMultiline: true }),
        });
    }
};

/** Adds the values of an object as fields, except those that have been used already. */
const addOthers = (draft: Draft, values: JsonObject, used: string[]) => {
    for (const [key, value] of Object.entries(values)) {
        if (!used.includes(key)) {
            addField(draft, toLabel(key), value);
        }
    }
};

/**
 * Makes an address for one-time codes from a secret.
 * @param otp The secret or the address.
 * @param name The name to display for the code.
 * @returns The address, or `undefined` if the text isn't a secret for the usual codes.
 */
const toOtpAuthKey = (otp: string, name: string) => {
    const text = otp.trim();
    if (/^otpauth:\/\/totp\//i.test(text)) {
        // The codes of Steam are made in another way
        return /[?&]encoder=/i.test(text) ? undefined : text;
    }
    // KeeOtp, which KeePassXC also uses
    const isKeeOtp = /^key=/i.test(text);
    const parameters = new URLSearchParams(isKeeOtp ? text : "");
    const secret = (isKeeOtp ? (parameters.get("key") ?? "") : text).replace(/[\s=-]/g, "").toUpperCase();
    if (!/^[A-Z2-7]{8,}$/.test(secret)) {
        return undefined;
    }
    const options = [
        ["algorithm", parameters.get("otpHashMode")?.replace(/^HMAC-?/i, "")],
        ["digits", parameters.get("size")],
        ["period", parameters.get("step")],
    ].flatMap(([key, value]) => (value ? [`&${key}=${encodeURIComponent(value.toUpperCase())}`] : []));
    // A colon would separate the issuer
    const label = encodeURIComponent(name.replaceAll(":", " ").trim() || "-");
    return `otpauth://totp/${label}?secret=${secret}${options.join("")}`;
};

/** An address without what every site has, so that it is as easy to read as one typed by the user. */
const shortenUrl = (text: string) => text.replace(/^https:\/\/([^/?#]+)\/?$/i, "$1");

/**
 * Gets the site where a browser can fill in the login.
 * @param url The address.
 * @returns The address of the site, or `undefined` if there is none.
 */
const toSite = (url: string) => {
    // A single word is more likely a name than an address
    if (!/[.:]/.test(url) || !isSiteAddress(url)) {
        return undefined;
    }
    if (!/^http:/i.test(url)) {
        return url;
    }
    // The user must allow filling in on an unencrypted page. The same site is most likely encrypted nowadays
    const { hostname, port } = new URL(url);
    return port === "" ? hostname : undefined;
};

/** The object identifier of the curve P-256, the only one that the passkeys of the app use. */
const p256Identifier = "\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07";

/**
 * Checks a passkey.
 * @param passkey The passkey. The binary values can be in any form of Base64.
 * @returns The passkey, or `undefined` if the app can't use it.
 */
const toPasskey = (passkey: Passkey): Passkey | undefined => {
    const [id, userId, privateKey] = [passkey.id, passkey.userId, passkey.privateKey].map(text =>
        text.replace(/[\s=]/g, "").replaceAll("+", "-").replaceAll("/", "_")
    );
    try {
        const key = atob(privateKey.replaceAll("-", "+").replaceAll("_", "/"));
        const isUsable = id !== "" && passkey.rpId !== "" && key.includes(p256Identifier);
        return isUsable ? { ...passkey, id, userId, privateKey } : undefined;
    } catch {
        return undefined;
    }
};

/** Makes the entry of a draft. */
const toEntry = (draft: Draft, id: number, parentId: number): DataEntry => {
    const urls = [...new Set(draft.urls.map(url => shortenUrl(url.trim())))].filter(
        // An empty address in some files
        url => url !== "" && !/^https?:\/*$/i.test(url)
    );
    // Only a login is filled in
    const sites = draft.type ? [] : [...new Set(urls.flatMap(url => toSite(url) ?? []))];
    const url = draft.values.domain ? "" : (urls[0] ?? "");
    // An app of Android has the name after a key
    const name = draft.name.trim() || (urls[0] ?? "").replace(/^\w+:\/\/([^@/]*@)?/, "").replace(/[/?#].*$/s, "");
    const values: Record<string, string> = { ...draft.values, ...(url && { domain: url }) };

    const others = createDraft({ fields: [...draft.fields] });
    for (const other of urls.filter(item => item !== url && !sites.includes(item))) {
        addField(others, "URL", other);
    }
    if (draft.otp.trim() !== "") {
        const otpAuthKey = toOtpAuthKey(draft.otp, values.userName || name);
        if (otpAuthKey) {
            values.otpAuthKey = otpAuthKey;
        } else {
            addField(others, "OTP", draft.otp, true);
        }
    }

    const tags = [...new Set(draft.tags.map(tag => tag.replaceAll("|", " ").trim()).filter(Boolean))];
    let entry: DataEntry = { id, parentId, name: name || values.userName || "-" };
    if (draft.type) {
        entry.type = draft.type;
    }
    for (const [key, value] of Object.entries(values)) {
        if (value.trim() !== "") {
            entry = setFieldValue(entry, key, value);
        }
    }
    return {
        ...entry,
        // The other password managers mostly display the notes as they are
        ...(draft.notes.trim() !== "" && { notes: draft.notes, useMarkdown: false }),
        ...(tags.length > 0 && { tags: tags.join("|") }),
        ...(sites.length > 0 && { sites: sites.map(address => ({ address })) }),
        ...(others.fields.length > 0 && { customFields: others.fields.map((field, i) => ({ id: i + 1, ...field })) }),
        ...(draft.passkeys.length > 0 && { passkeys: draft.passkeys }),
    };
};

/**
 * Makes the folders and entries in the same form as in a file of this app.
 * @param drafts The drafts.
 * @returns The folders and entries.
 */
const toEntries = (drafts: Draft[]): DataEntry[] => {
    const folderIds = new Map<string, number>();
    let nextId = 1;
    const entries = drafts.map(draft => {
        const folder = draft.folder.trim().slice(0, maxFolderLength);
        if (folder !== "" && !folderIds.has(folder)) {
            folderIds.set(folder, nextId++);
        }
        return toEntry(draft, nextId++, folderIds.get(folder) ?? generalId);
    });
    return [...[...folderIds].map(([name, id]) => ({ id, parentId: -1, name })), ...entries];
};

export { addField, addOthers, createDraft, ExportError, join, toEntries, toLabel, toList, toObject, toPasskey, toText };
export type { Draft, ExportErrorCode, JsonObject, ReadDrafts };
