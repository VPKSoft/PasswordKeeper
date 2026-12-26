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

import type { Passkey } from "../../types/PasswordEntry.ts";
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
    toPasskey,
    toText,
} from "./Draft.ts";

/** The ways of comparing the address of a login with a page, that this app doesn't have. */
const regularExpressionMatch = 4;
const neverMatch = 5;
/** The types of the fields that the user has added. */
const hiddenField = 1;
const linkedField = 3;

/** The parts of an item that are read separately or tell nothing to the user. */
const ownParts = ["login", "card", "identity", "sshKey", "fields", "secureNote"];

/** The identifier is either the bytes of an UUID, or Base64 for addresses. */
const toCredentialId = (text: string) => {
    if (text.startsWith("b64.")) {
        return text.slice("b64.".length);
    }
    const hex = text.replaceAll("-", "");
    if (!/^[\da-f]{32}$/i.test(hex)) {
        return "";
    }
    return btoa(String.fromCharCode(...(hex.match(/../g) ?? []).map(byte => Number.parseInt(byte, 16))));
};

const readPasskey = (credential: JsonObject): Passkey | undefined => {
    // A site can refuse a passkey that has counted its uses, as this app doesn't count them
    if (Number(credential.counter ?? 0) !== 0) {
        return undefined;
    }
    return toPasskey({
        id: toCredentialId(toText(credential.credentialId)),
        rpId: toText(credential.rpId),
        userId: toText(credential.userHandle),
        userName: toText(credential.userName),
        privateKey: toText(credential.keyValue),
        createdAt: Date.parse(toText(credential.creationDate)) || 0,
    });
};

const readLogin = (draft: Draft, login: JsonObject) => {
    draft.values = { userName: toText(login.username), password: toText(login.password) };
    draft.otp = toText(login.totp);
    for (const { uri, match } of toList(login.uris).map(toObject)) {
        if (match === regularExpressionMatch || match === neverMatch) {
            addField(draft, "URL", uri);
        } else {
            draft.urls.push(toText(uri));
        }
    }
    const credentials = toList(login.fido2Credentials).map(toObject);
    draft.passkeys = credentials.flatMap(credential => readPasskey(credential) ?? []);
    draft.isIncomplete = draft.passkeys.length < credentials.length;
};

const readCard = (draft: Draft, card: JsonObject) => {
    draft.type = "card";
    draft.values = {
        cardholder: toText(card.cardholderName),
        cardNumber: toText(card.number),
        expiryDate: join([toText(card.expMonth).padStart(card.expMonth ? 2 : 0, "0"), card.expYear], "/"),
        securityCode: toText(card.code),
    };
    addOthers(draft, card, ["cardholderName", "number", "expMonth", "expYear", "code"]);
};

const readIdentity = (draft: Draft, identity: JsonObject) => {
    const names = ["title", "firstName", "middleName", "lastName"];
    const streets = ["address1", "address2", "address3"];
    draft.type = "address";
    draft.values = {
        fullName: join(
            names.map(key => identity[key]),
            " "
        ),
        organization: toText(identity.company),
        street: join(
            streets.map(key => identity[key]),
            "\n"
        ),
        postalCode: toText(identity.postalCode),
        city: toText(identity.city),
        region: toText(identity.state),
        country: toText(identity.country),
        phone: toText(identity.phone),
        email: toText(identity.email),
    };
    const used = ["company", "postalCode", "city", "state", "country", "phone", "email"];
    addOthers(draft, identity, [...names, ...streets, ...used]);
};

/**
 * Reads the JSON of Bitwarden.
 * @param data The contents.
 * @returns The entries.
 */
const readBitwarden = (data: JsonObject): ReadDrafts => {
    if (data.encrypted === true) {
        throw new ExportError("encrypted");
    }
    // The file of an organization has collections instead of folders
    const folders = new Map(
        [...toList(data.folders), ...toList(data.collections)].map(toObject).map(({ id, name }) => [id, toText(name)])
    );
    const drafts = toList(data.items)
        .map(toObject)
        .filter(({ deletedDate }) => !deletedDate)
        .map(item => {
            const folderId = item.folderId ?? toList(item.collectionIds)[0];
            const draft = createDraft({
                name: toText(item.name),
                folder: folders.get(folderId) ?? "",
                notes: toText(item.notes),
            });
            if (item.login) {
                readLogin(draft, toObject(item.login));
            } else if (item.card) {
                readCard(draft, toObject(item.card));
            } else if (item.identity) {
                readIdentity(draft, toObject(item.identity));
            } else if (item.sshKey) {
                const { privateKey, publicKey, ...others } = toObject(item.sshKey);
                draft.type = "sshKey";
                draft.values = { privateKey: toText(privateKey), publicKey: toText(publicKey) };
                addOthers(draft, others, []);
            }
            // The other types, like a bank account
            for (const [, part] of Object.entries(item).filter(([key]) => !ownParts.includes(key))) {
                addOthers(draft, toObject(part), []);
            }
            for (const { name, value, type } of toList(item.fields).map(toObject)) {
                if (type !== linkedField) {
                    addField(draft, toText(name), value, type === hiddenField);
                }
            }
            return draft;
        });
    return { drafts };
};

export { readBitwarden };
