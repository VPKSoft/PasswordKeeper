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

import type { CustomField, DataEntry, Passkey, Site } from "../types/PasswordEntry";

/** A field that an entry of some type has. */
type FieldDefinition = {
    /** The key of the value. The localized name of the field is `field_<key>`. */
    key: string;
    /** A value indicating whether the value is hidden until the user wants to see it. */
    isSecret?: boolean;
    /** A value indicating whether the value can have many lines. */
    isMultiline?: boolean;
};

/** A type of entries. */
type EntryType = {
    /** The name saved in the entry. The localized name of the type is `type_<type>`. */
    type: string;
    /** The fields in the order they are displayed. All entries also have a name, tags and notes. */
    fields: FieldDefinition[];
};

/** The type of the entries that don't have one, like all of those made with the earlier versions. */
const loginType = "login";

/** The fields that are saved in the entry itself, as all of the versions have done. */
const baseFields = ["domain", "userName", "password", "otpAuthKey"] as const;

type BaseField = (typeof baseFields)[number];

/**
 * The types to choose from. The names and the keys are saved in the entries, so they must not be changed or removed.
 */
const entryTypes: EntryType[] = [
    {
        type: loginType,
        fields: [
            { key: "domain" },
            { key: "userName" },
            { key: "password", isSecret: true },
            { key: "otpAuthKey", isSecret: true },
        ],
    },
    {
        type: "card",
        fields: [
            { key: "cardholder" },
            { key: "cardNumber", isSecret: true },
            { key: "expiryDate" },
            { key: "securityCode", isSecret: true },
            { key: "pin", isSecret: true },
            { key: "issuer" },
        ],
    },
    {
        type: "apiKey",
        fields: [
            { key: "domain" },
            { key: "keyId" },
            { key: "apiKey", isSecret: true },
            { key: "apiSecret", isSecret: true },
            { key: "expiryDate" },
        ],
    },
    {
        type: "sshKey",
        fields: [
            { key: "host" },
            { key: "userName" },
            { key: "privateKey", isSecret: true, isMultiline: true },
            { key: "passphrase", isSecret: true },
            { key: "publicKey", isMultiline: true },
        ],
    },
    {
        type: "address",
        fields: [
            { key: "fullName" },
            { key: "organization" },
            { key: "street", isMultiline: true },
            { key: "postalCode" },
            { key: "city" },
            { key: "region" },
            { key: "country" },
            { key: "phone" },
            { key: "email" },
        ],
    },
];

const isBaseField = (key: string): key is BaseField => baseFields.some(field => field === key);

/** Finds a field of any type. One that only a newer version of the app knows is kept hidden, as it may be a secret. */
const findField = (key: string): FieldDefinition =>
    entryTypes.flatMap(({ fields }) => fields).find(field => field.key === key) ?? { key, isSecret: true };

// Someone else may have written the entry, so the values are not always what they should be.
const toText = (value: unknown) => (typeof value === "string" ? value : "");

const getTypeFields = ({ typeFields }: DataEntry): Record<string, unknown> =>
    typeof typeFields === "object" && typeFields !== null && !Array.isArray(typeFields) ? typeFields : {};

/**
 * Gets the type of an entry.
 * @param entry The entry.
 * @returns The type, which can also be one that this version doesn't know.
 */
const getEntryType = (entry: DataEntry | null | undefined) => toText(entry?.type) || loginType;

/**
 * Gets the value of a field of a type.
 * @param entry The entry.
 * @param key The key of the field.
 * @returns The value, or an empty string if there is none.
 */
const getFieldValue = (entry: DataEntry | null | undefined, key: string) => {
    if (!entry) {
        return "";
    }
    return toText(isBaseField(key) ? entry[key] : getTypeFields(entry)[key]);
};

/**
 * Changes the value of a field of a type.
 * @param entry The entry. It is not changed.
 * @param key The key of the field.
 * @param value The new value.
 * @returns The changed entry.
 */
const setFieldValue = (entry: DataEntry, key: string, value: string): DataEntry =>
    isBaseField(key) ? { ...entry, [key]: value } : { ...entry, typeFields: { ...entry.typeFields, [key]: value } };

/**
 * Gets the fields to display. Those of another type are there too if they have a value, so changing the type hides nothing.
 * @param entry The entry.
 * @param isEditing A value indicating whether the entry is being edited, when a field must not disappear when it is emptied.
 * @returns The fields.
 */
const getFields = (entry: DataEntry | null | undefined, isEditing: boolean): FieldDefinition[] => {
    const own = entryTypes.find(({ type }) => type === getEntryType(entry))?.fields ?? [];
    if (!entry) {
        return own;
    }
    const saved = [...baseFields.filter(key => entry[key] !== undefined), ...Object.keys(getTypeFields(entry))];
    const others = saved
        .filter(key => !own.some(field => field.key === key))
        .filter(key => isEditing || getFieldValue(entry, key) !== "");
    return [...own, ...others.map(findField)];
};

/**
 * Changes the type of an entry. Everything that has been filled in is kept.
 * @param entry The entry. It is not changed.
 * @param type The new type.
 * @returns The changed entry.
 */
const changeType = (entry: DataEntry, type: string): DataEntry => {
    const typeFields = Object.fromEntries(Object.entries(entry.typeFields ?? {}).filter(([, value]) => value !== ""));
    const result: DataEntry = {
        ...entry,
        type: type === loginType ? undefined : type,
        typeFields: Object.keys(typeFields).length > 0 ? typeFields : undefined,
    };
    for (const key of baseFields.filter(field => result[field] === "")) {
        delete result[key];
    }
    return result;
};

/**
 * Gets the fields that the user has added to an entry.
 * @param entry The entry.
 * @returns The fields. Those that can't be displayed are left out.
 */
const getCustomFields = (entry: DataEntry | null | undefined): CustomField[] =>
    Array.isArray(entry?.customFields)
        ? entry.customFields.filter(
              field =>
                  typeof field?.id === "number" && typeof field.name === "string" && typeof field.value === "string"
          )
        : [];

/**
 * Adds an empty field to an entry.
 * @param entry The entry. It is not changed.
 * @returns The changed entry.
 */
const addCustomField = (entry: DataEntry): DataEntry => {
    const fields = Array.isArray(entry.customFields) ? entry.customFields : [];
    const id = Math.max(0, ...getCustomFields(entry).map(field => field.id)) + 1;
    return { ...entry, customFields: [...fields, { id, name: "", value: "" }] };
};

/**
 * Changes a field that the user has added.
 * @param entry The entry. It is not changed.
 * @param id The identifier of the field.
 * @param changes The new values, or `undefined` to remove the field.
 * @returns The changed entry.
 */
const changeCustomField = (entry: DataEntry, id: number, changes: Partial<CustomField> | undefined): DataEntry => {
    const customFields = (entry.customFields ?? []).flatMap(field => {
        if (field?.id !== id) {
            return [field];
        }
        return changes ? [{ ...field, ...changes }] : [];
    });
    return { ...entry, customFields: customFields.length > 0 ? customFields : undefined };
};

/** A site and its place in the entry. */
type IndexedSite = Required<Site> & { index: number };

/**
 * Gets the sites of a login. The backend reads them the same way in `login.rs`.
 * @param entry The entry.
 * @returns The sites. Those that can't be displayed are left out.
 */
const getSites = (entry: DataEntry | null | undefined): IndexedSite[] =>
    Array.isArray(entry?.sites)
        ? entry.sites.flatMap((site, index) =>
              typeof site?.address === "string"
                  ? [{ index, address: site.address, includesSubdomains: site.includesSubdomains === true }]
                  : []
          )
        : [];

/**
 * Adds a site to a login.
 * @param entry The entry. It is not changed.
 * @param address The address of the site.
 * @returns The changed entry.
 */
const addSite = (entry: DataEntry, address: string): DataEntry => ({
    ...entry,
    sites: [...(Array.isArray(entry.sites) ? entry.sites : []), { address }],
});

/**
 * Changes a site of a login.
 * @param entry The entry. It is not changed.
 * @param index The place of the site in the entry.
 * @param changes The new values, or `undefined` to remove the site.
 * @returns The changed entry.
 */
const changeSite = (entry: DataEntry, index: number, changes: Partial<Site> | undefined): DataEntry => ({
    ...entry,
    sites: (entry.sites ?? []).flatMap((site, i) => {
        if (i !== index) {
            return [site];
        }
        return changes ? [{ ...site, ...changes }] : [];
    }),
});

/** A passkey and its place in the entry. */
type IndexedPasskey = Passkey & { index: number };

/**
 * Gets the passkeys of an entry. The backend reads them the same way in `login.rs`.
 * @param entry The entry.
 * @returns The passkeys. Those that can't be used are left out.
 */
const getPasskeys = (entry: DataEntry | null | undefined): IndexedPasskey[] =>
    Array.isArray(entry?.passkeys)
        ? entry.passkeys.flatMap((passkey, index) => {
              const [id, rpId, privateKey] = [passkey?.id, passkey?.rpId, passkey?.privateKey].map(toText);
              if (id === "" || rpId === "" || privateKey === "") {
                  return [];
              }
              const createdAt = Number.isSafeInteger(passkey.createdAt) ? Math.max(passkey.createdAt, 0) : 0;
              const [userId, userName] = [passkey.userId, passkey.userName].map(toText);
              return [{ index, id, rpId, userId, userName, privateKey, createdAt }];
          })
        : [];

/**
 * Adds a passkey to an entry.
 * @param entry The entry. It is not changed.
 * @param passkey The passkey.
 * @returns The changed entry.
 */
const addPasskey = <T extends Partial<DataEntry>>(entry: T, passkey: Passkey): T => ({
    ...entry,
    passkeys: [...(Array.isArray(entry.passkeys) ? entry.passkeys : []), passkey],
});

/**
 * Removes a passkey from an entry.
 * @param entry The entry. It is not changed.
 * @param index The place of the passkey in the entry.
 * @returns The changed entry.
 */
const removePasskey = (entry: DataEntry, index: number): DataEntry => {
    const passkeys = (entry.passkeys ?? []).filter((_, i) => i !== index);
    return { ...entry, passkeys: passkeys.length > 0 ? passkeys : undefined };
};

/**
 * Tells if a text can be used as the address of a site. The backend decides which pages it matches.
 * @param address The text.
 * @returns `true` if the text is an address; otherwise `false`.
 */
const isSiteAddress = (address: string) => {
    const text = address.trim();
    if (text === "" || /[\s\\]/.test(text)) {
        return false;
    }
    try {
        const url = new URL(text.includes("://") ? text : `https://${text}`);
        return ["http:", "https:"].includes(url.protocol) && url.username === "" && url.password === "";
    } catch {
        return false;
    }
};

/**
 * Gets a site to suggest from the domain of a login, which can be any text.
 * @param entry The entry.
 * @returns The address, or `undefined` if there is nothing to suggest.
 */
const getSuggestedSite = (entry: DataEntry | null | undefined) => {
    const domain = getFieldValue(entry, "domain").trim();
    const isKnown = getSites(entry).some(site => site.address.trim() === domain);
    // A single word is more likely a name than an address
    return !isKnown && /[.:]/.test(domain) && isSiteAddress(domain) ? domain : undefined;
};

/**
 * Tells if an entry has something that must be changed when someone who has seen it should no longer know it.
 * @param entry The entry.
 * @returns `true` if a password or another secret has been filled in; otherwise `false`.
 */
const hasSecret = (entry: DataEntry) =>
    getPasskeys(entry).length > 0 ||
    getFields(entry, false).some(({ key, isSecret }) => isSecret && getFieldValue(entry, key) !== "") ||
    getCustomFields(entry).some(({ isSecret, value }) => isSecret && value !== "");

/**
 * Gets everything in an entry that can be searched for.
 * @param entry The entry.
 * @returns The text in lower case.
 */
const getSearchText = (entry: DataEntry) =>
    [
        entry.name,
        entry.address,
        entry.notes,
        entry.tags,
        ...baseFields.map(key => entry[key]),
        ...Object.values(getTypeFields(entry)),
        ...getCustomFields(entry).flatMap(({ name, value }) => [name, value]),
        ...getSites(entry).map(({ address }) => address),
        ...getPasskeys(entry).flatMap(({ rpId, userName }) => [rpId, userName]),
    ]
        .map(toText)
        .filter(Boolean)
        .join(" ")
        .toLowerCase();

export {
    addCustomField,
    addPasskey,
    addSite,
    changeCustomField,
    changeSite,
    changeType,
    entryTypes,
    getCustomFields,
    getEntryType,
    getFields,
    getFieldValue,
    getPasskeys,
    getSearchText,
    getSites,
    getSuggestedSite,
    hasSecret,
    isSiteAddress,
    loginType,
    removePasskey,
    setFieldValue,
};
export type { EntryType, FieldDefinition, IndexedPasskey, IndexedSite };
