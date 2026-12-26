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
import { type Draft, ExportError, type ReadDrafts, addField, createDraft, toPasskey } from "./Draft.ts";

/** An element of an XML file. */
type XmlNode = {
    name: string;
    attributes: Record<string, string>;
    children: XmlNode[];
    /** All of the text inside the element. */
    text: string;
};

const childrenOf = (node: XmlNode | undefined, name: string) =>
    node?.children.filter(child => child.name === name) ?? [];

const childOf = (node: XmlNode | undefined, ...path: string[]) =>
    path.reduce<XmlNode | undefined>((parent, name) => childrenOf(parent, name)[0], node);

const textOf = (node: XmlNode | undefined, ...path: string[]) => childOf(node, ...path)?.text ?? "";

const isTrue = (text: string | undefined) => /^(true|1)$/i.test(text ?? "");

/** A value of an entry. */
type Value = { text: string; isSecret: boolean };

/** Takes the passkey that KeePassXC has saved in the values. */
const takePasskey = (values: Map<string, Value>): { passkeys: Passkey[]; isIncomplete: boolean } => {
    const prefix = "KPEX_PASSKEY_";
    const get = (name: string) => values.get(prefix + name)?.text ?? "";
    const pem = get("PRIVATE_KEY_PEM");
    // The site remembers if the passkey can be copied to other devices, and those of this app always can
    const passkey = isTrue(get("FLAG_BE"))
        ? toPasskey({
              id: get("CREDENTIAL_ID") || get("GENERATED_USER_ID"),
              rpId: get("RELYING_PARTY"),
              userId: get("USER_HANDLE"),
              userName: get("USERNAME"),
              privateKey: pem.replace(/-----[^-]+-----/g, ""),
              createdAt: 0,
          })
        : undefined;
    if (passkey) {
        for (const name of [...values.keys()].filter(key => key.startsWith(prefix))) {
            values.delete(name);
        }
    }
    return { passkeys: passkey ? [passkey] : [], isIncomplete: pem !== "" && !passkey };
};

/** Takes the secret of the one-time codes, which the versions and plugins have saved in different ways. */
const takeOtp = (values: Map<string, Value>) => {
    const take = (name: string) => {
        const text = values.get(name)?.text ?? "";
        values.delete(name);
        return text;
    };
    if (values.has("otp")) {
        return take("otp");
    }
    const parameters = new URLSearchParams();
    const add = (name: string, value: string | undefined) => value && parameters.set(name, value);
    if (values.has("TimeOtp-Secret-Base32")) {
        add("key", take("TimeOtp-Secret-Base32"));
        add("size", take("TimeOtp-Length"));
        add("step", take("TimeOtp-Period"));
        add("otpHashMode", take("TimeOtp-Algorithm").replace(/^HMAC-SHA-/, "SHA"));
    } else if (/^(\d+;\d+)?$/.test(values.get("TOTP Settings")?.text ?? "") && values.has("TOTP Seed")) {
        const [step, size] = take("TOTP Settings").split(";");
        add("key", take("TOTP Seed"));
        add("size", size);
        add("step", step);
    }
    return parameters.toString();
};

const readEntry = (entry: XmlNode, folder: string): Draft => {
    const values = new Map(
        childrenOf(entry, "String").map(item => {
            const value = childOf(item, "Value");
            if (isTrue(value?.attributes.Protected)) {
                throw new ExportError("encrypted");
            }
            return [
                textOf(item, "Key"),
                { text: value?.text ?? "", isSecret: isTrue(value?.attributes.ProtectInMemory) },
            ];
        })
    );
    const take = (name: string) => {
        const text = values.get(name)?.text ?? "";
        values.delete(name);
        return text;
    };
    const { passkeys, isIncomplete } = takePasskey(values);
    const draft = createDraft({
        name: take("Title"),
        folder,
        values: { userName: take("UserName"), password: take("Password") },
        urls: [take("URL")],
        otp: takeOtp(values),
        notes: take("Notes"),
        tags: textOf(entry, "Tags").split(/[;,]/),
        passkeys,
        isIncomplete: isIncomplete || childrenOf(entry, "Binary").length > 0,
    });
    for (const [name, { text, isSecret }] of values) {
        // The other addresses of KeePassXC
        if (/^KP2A_URL(_\d+)?$/.test(name)) {
            draft.urls.push(text);
        } else {
            addField(draft, name, text, isSecret || undefined);
        }
    }
    return draft;
};

/**
 * Reads the XML file of KeePass 2 or KeePassXC.
 * @param root The root element of the file.
 * @returns The entries, or `undefined` if the file is something else.
 */
const readKeePass = (root: XmlNode): ReadDrafts | undefined => {
    if (root.name !== "KeePassFile") {
        return undefined;
    }
    const recycleBin = isTrue(textOf(root, "Meta", "RecycleBinEnabled")) ? textOf(root, "Meta", "RecycleBinUUID") : "";
    const readGroup = (group: XmlNode, path: string[]): Draft[] => {
        if (recycleBin !== "" && textOf(group, "UUID") === recycleBin) {
            return [];
        }
        return [
            ...childrenOf(group, "Entry").map(entry => readEntry(entry, path.join("/"))),
            ...childrenOf(group, "Group").flatMap(child => readGroup(child, [...path, textOf(child, "Name")])),
        ];
    };
    // Everything is in the same first group
    return { drafts: childrenOf(childOf(root, "Root"), "Group").flatMap(group => readGroup(group, [])) };
};

export { readKeePass };
export type { XmlNode };
