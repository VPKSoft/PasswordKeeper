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

import { type Draft, addField, join, toObject, toText } from "./Draft.ts";

const months = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/** Splits the lines of a note like `Number:1234` to names and values. The values can have many lines. */
const splitLines = (text: string) => {
    const values: [string, string][] = [];
    const lines = text.split(/\r?\n/);
    for (const [i, line] of lines.entries()) {
        const last = values.at(-1);
        const isKeyOpen = last?.[1].includes("-----BEGIN") && !last[1].includes("-----END");
        const [, name, value] = /^([^:]{1,60}):(.*)$/.exec(line) ?? [];
        if (name === "Notes" && !isKeyOpen) {
            // The rest is what the user has written
            values.push([name, [value, ...lines.slice(i + 1)].join("\n")]);
            break;
        }
        if (name !== undefined && !isKeyOpen) {
            values.push([name, value]);
        } else if (last) {
            last[1] += `\n${line}`;
        }
    }
    return values;
};

/** Changes a date like `June,2020` to `06/2020`. */
const toExpiryDate = (text: string) => {
    const [month, year] = text.split(",");
    const number = months.indexOf(month) + 1;
    return number > 0 && year ? `${String(number).padStart(2, "0")}/${year}` : text;
};

/** The phone numbers are written like `{"num":"5551234","ext":"","cc3l":"USA"}`. */
const toPhone = (text: string) => {
    try {
        const { num, ext } = toObject(JSON.parse(text));
        return join([num, ext], " ") || text;
    } catch {
        return text;
    }
};

/** The fields of the types that this app also has, by their names in LastPass. */
const typeFields: Record<string, { type: string; fields: Record<string, string> }> = {
    "Credit Card": {
        type: "card",
        fields: {
            "Name on Card": "cardholder",
            Number: "cardNumber",
            "Security Code": "securityCode",
            "Expiration Date": "expiryDate",
        },
    },
    Address: {
        type: "address",
        fields: {
            Company: "organization",
            "City / Town": "city",
            State: "region",
            "Zip / Postal Code": "postalCode",
            Country: "country",
            "Email Address": "email",
            Phone: "phone",
        },
    },
    "SSH Key": {
        type: "sshKey",
        fields: {
            Hostname: "host",
            Passphrase: "passphrase",
            "Private Key": "privateKey",
            "Public Key": "publicKey",
        },
    },
};

const nameFields = ["First Name", "Middle Name", "Last Name"];
const streetFields = ["Address 1", "Address 2", "Address 3"];

/**
 * Finds the fields in a secure note of LastPass. Other items than logins are also written as notes.
 * @param draft The draft to change.
 */
const readLastPassNote = (draft: Draft) => {
    if (!draft.notes.startsWith("NoteType:")) {
        return;
    }
    const lines = splitLines(draft.notes);
    const values = new Map(lines);
    const known = typeFields[values.get("NoteType")?.trim() ?? ""];
    draft.type = known?.type;
    draft.notes = (values.get("Notes") ?? "").trimEnd();
    const isAddress = draft.type === "address";
    if (isAddress) {
        const get = (names: string[], separator: string) =>
            join(
                names.map(name => values.get(name)),
                separator
            );
        draft.values = { fullName: get(nameFields, " "), street: get(streetFields, "\n") };
    }
    for (const [name, text] of lines) {
        const value = text.trimEnd();
        const key = known?.fields[name];
        const isJoined = isAddress && [...nameFields, ...streetFields].includes(name);
        // An empty date is only commas
        if (["NoteType", "Language", "Notes"].includes(name) || isJoined || value.replaceAll(",", "").trim() === "") {
            continue;
        }
        if (key && !draft.values[key]) {
            const isPhone = key === "phone";
            draft.values[key] = key === "expiryDate" ? toExpiryDate(value) : isPhone ? toPhone(value) : value;
        } else {
            addField(draft, name, toText(value.startsWith("{") ? toPhone(value) : value));
        }
    }
};

export { readLastPassNote };
