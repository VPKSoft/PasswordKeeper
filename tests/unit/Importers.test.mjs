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

// Reads files like those that the other password managers export. The values are made up, and the forms of the files are
// from the documents and source code of the programs.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isExportFile, readExport } from "../../src/utilities/importers/ReadExport.ts";

const node = (name, ...children) => ({
    name,
    attributes: {},
    children: children.filter(child => typeof child !== "string"),
    text: children.map(child => (typeof child === "string" ? child : child.text)).join(""),
});

const noXml = () => assert.fail("not XML");
const readFiles = (files, parseXml = noXml) =>
    readExport(
        Object.entries(files).map(([name, text]) => ({ name, text })),
        parseXml
    );

/** Reads one file, and gives the entries with the names of their folders and without identifiers. */
const read = (content, parseXml) => {
    const text = typeof content === "string" ? content : JSON.stringify(content);
    const { format, entries, leftOut } = readFiles({ file: text }, parseXml);
    const folders = new Map(entries.filter(entry => entry.parentId === -1).map(({ id, name }) => [id, name]));
    return {
        format,
        leftOut,
        entries: entries
            .filter(entry => entry.parentId !== -1)
            .map(({ id: _id, parentId, ...entry }) => ({
                ...(folders.has(parentId) && { folder: folders.get(parentId) }),
                ...entry,
            })),
    };
};

const login = { userName: "maria", password: "example-pass" };
const site = { domain: "example.com", sites: [{ address: "example.com" }] };
const notes = text => ({ notes: text, useMarkdown: false });
const fields = (...list) => ({ customFields: list.map((field, i) => ({ id: i + 1, ...field })) });
const secret = (name, value) => ({ name, value, isSecret: true });
const otp = name => ({ otpAuthKey: `otpauth://totp/${name}?secret=JBSWY3DPEHPK3PXP` });
const failsWith = code => error => error.code === code;

test("Chrome, with quoted values and many lines", () => {
    const text =
        "name,url,username,password,note\r\n" +
        'example.com,https://example.com/,maria,"a ""quoted"", pass","First, line\r\nSecond"\r\n' +
        ",android://abc-_==@com.example.app/,maria,example-pass,\r\n";
    const { format, entries } = read(text);
    assert.equal(format, "Chrome / Edge");
    assert.deepEqual(entries, [
        {
            name: "example.com",
            userName: "maria",
            password: 'a "quoted", pass',
            ...site,
            ...notes("First, line\r\nSecond"),
        },
        { name: "com.example.app", ...login, domain: "android://abc-_==@com.example.app/" },
    ]);
});

test("Firefox, without the keys of the browser", () => {
    const text = `"url","username","password","httpRealm","formActionOrigin","guid","timeCreated","timeLastUsed","timePasswordChanged"
"chrome://FirefoxAccounts","id","{""version"":1}","Firefox Accounts credentials",,"{1}","1","1","1"
"https://example.com","maria","example-pass",,"https://example.com","{2}","1","1","1"`;
    const { format, entries } = read(text);
    assert.equal(format, "Firefox");
    assert.deepEqual(entries, [{ name: "example.com", ...login, ...site }]);
});

test("Apple", () => {
    const url = "otpauth://totp/Example:maria?secret=JBSWY3DPEHPK3PXP&issuer=Example";
    const text = `Title,URL,Username,Password,Notes,OTPAuth\nExample,https://example.com/,maria,example-pass,Note,${url}\n`;
    const { format, entries } = read(text);
    assert.equal(format, "Apple");
    assert.deepEqual(entries, [{ name: "Example", ...login, otpAuthKey: url, ...site, ...notes("Note") }]);
});

test("an unencrypted site must be allowed by the user", () => {
    const text = `name,url,username,password
one,http://example.com/login,,x
two,http://example.com:8080/,,x
three,https://example.com:8443/login?next=1,,x
four,My bank,,x`;
    assert.deepEqual(
        read(text).entries.map(({ domain, sites }) => [domain, sites?.map(({ address }) => address)]),
        [
            ["http://example.com/login", ["example.com"]],
            ["http://example.com:8080/", undefined],
            ["https://example.com:8443/login?next=1", ["https://example.com:8443/login?next=1"]],
            ["My bank", undefined],
        ]
    );
});

test("one-time codes", () => {
    const keys = {
        "jbsw y3dp ehpk 3pxp": "otpauth://totp/maria?secret=JBSWY3DPEHPK3PXP",
        "key=JBSWY3DPEHPK3PXP&size=8&step=60&otpHashMode=Sha256":
            "otpauth://totp/maria?secret=JBSWY3DPEHPK3PXP&algorithm=SHA256&digits=8&period=60",
        // These make other codes than the app
        "steam://JBSWY3DPEHPK3PXP": undefined,
        "otpauth://totp/a?secret=JBSWY3DPEHPK3PXP&encoder=steam": undefined,
        "otpauth://hotp/a?secret=JBSWY3DPEHPK3PXP&counter=1": undefined,
    };
    for (const [key, expected] of Object.entries(keys)) {
        const { entries } = read(`Title,URL,Username,Password,OTPAuth\na,,maria,x,${key}`);
        assert.equal(entries[0].otpAuthKey, expected, key);
        assert.deepEqual(entries[0].customFields, expected ? undefined : fields(secret("OTP", key)).customFields, key);
    }
});

test("Bitwarden JSON", () => {
    const key = `MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg${"A".repeat(20)}`;
    const credential = {
        credentialId: "00010203-0405-0607-0809-0a0b0c0d0eff",
        keyValue: key,
        rpId: "example.com",
        userHandle: "dXNlcg",
        userName: "maria",
        counter: "0",
        creationDate: "2026-01-02T03:04:05.000Z",
    };
    const { format, entries, leftOut } = read({
        encrypted: false,
        folders: [{ id: "f1", name: "Work/Mail" }],
        items: [
            {
                type: 1,
                name: "Login",
                folderId: "f1",
                notes: "Note",
                fields: [
                    { name: "Shown", value: "1", type: 0 },
                    { name: "Hidden", value: "2", type: 1 },
                    { name: "Linked", value: null, type: 3, linkedId: 100 },
                ],
                login: {
                    username: "maria",
                    password: "example-pass",
                    totp: "JBSWY3DPEHPK3PXP",
                    uris: [
                        { match: null, uri: "https://example.com" },
                        { match: 5, uri: "https://never.example.com" },
                        { match: 0, uri: "https://other.example.org/" },
                    ],
                    fido2Credentials: [credential],
                },
            },
            { type: 1, name: "Used passkey", login: { fido2Credentials: [{ ...credential, counter: "3" }] } },
            { type: 2, name: "Note", notes: "Only a note", secureNote: { type: 0 } },
            {
                type: 3,
                name: "Card",
                card: {
                    cardholderName: "Maria",
                    brand: "Visa",
                    number: "4111",
                    expMonth: "4",
                    expYear: "2030",
                    code: "123",
                },
            },
            {
                type: 4,
                name: "Me",
                identity: {
                    firstName: "Maria",
                    lastName: "Example",
                    address1: "Street 1",
                    address2: "A 2",
                    ssn: "123",
                },
            },
            { type: 5, name: "Key", sshKey: { privateKey: "a\nb", publicKey: "c", keyFingerprint: "d" } },
            { type: 6, name: "Bank", bankAccount: { bankName: "Example", iban: "FI00" } },
            { type: 2, name: "Deleted", deletedDate: "2026-01-01" },
        ],
    });
    assert.equal(format, "Bitwarden");
    assert.deepEqual(leftOut, ["Used passkey"]);
    assert.deepEqual(entries, [
        {
            folder: "Work/Mail",
            name: "Login",
            ...login,
            domain: "example.com",
            ...otp("maria"),
            ...notes("Note"),
            sites: [{ address: "example.com" }, { address: "other.example.org" }],
            ...fields(
                { name: "URL", value: "https://never.example.com" },
                { name: "Shown", value: "1" },
                secret("Hidden", "2")
            ),
            passkeys: [
                {
                    id: "AAECAwQFBgcICQoLDA0O_w",
                    rpId: "example.com",
                    userId: "dXNlcg",
                    userName: "maria",
                    privateKey: key,
                    createdAt: Date.UTC(2026, 0, 2, 3, 4, 5),
                },
            ],
        },
        { name: "Used passkey" },
        { name: "Note", ...notes("Only a note") },
        {
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111", expiryDate: "04/2030", securityCode: "123" },
            ...fields({ name: "Brand", value: "Visa" }),
        },
        {
            name: "Me",
            type: "address",
            typeFields: { fullName: "Maria Example", street: "Street 1\nA 2" },
            ...fields(secret("Ssn", "123")),
        },
        {
            name: "Key",
            type: "sshKey",
            typeFields: { privateKey: "a\nb", publicKey: "c" },
            ...fields({ name: "Key fingerprint", value: "d" }),
        },
        { name: "Bank", ...fields({ name: "Bank name", value: "Example" }, secret("Iban", "FI00")) },
    ]);
});

test("Bitwarden CSV", () => {
    const text = `folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp
Work,1,login,Login,Note,"One: 1: 2
Two: a
b",0,"https://example.com,https://example.org",maria,example-pass,JBSWY3DPEHPK3PXP`;
    const { format, entries } = read(text);
    assert.equal(format, "Bitwarden");
    assert.deepEqual(entries, [
        {
            folder: "Work",
            name: "Login",
            ...login,
            domain: "example.com",
            ...otp("maria"),
            ...notes("Note"),
            sites: [{ address: "example.com" }, { address: "example.org" }],
            ...fields(secret("One", "1: 2"), { ...secret("Two", "a\nb"), isMultiline: true }),
        },
    ]);
});

test("LastPass", () => {
    const text = `url,username,password,totp,extra,name,grouping,fav
https://example.com/,maria,example-pass,,Note,Login,Work\\Mail,1
http://sn,,,,"NoteType:Credit Card
Language:en-US
Name on Card:Maria
Type:Visa
Number:4111
Security Code:123
Start Date:,
Expiration Date:June,2030
Notes:First
Second: line",Card,(none),0
http://sn,,,,"NoteType:Address
First Name:Maria
Last Name:Example
Address 1:Street 1
City / Town:Helsinki
Phone:{""num"":""5551234"",""ext"":"""",""cc3l"":""FIN""}
Notes:",Home,,0
http://sn,,,,"NoteType:SSH Key
Passphrase:secret
Private Key:-----BEGIN RSA PRIVATE KEY-----
Proc-Type: 4,ENCRYPTED

abc
-----END RSA PRIVATE KEY-----
Hostname:example.com
Notes:",Key,,0
http://sn,,,,"Just: a note",Note,,0`;
    const { format, entries } = read(text);
    assert.equal(format, "LastPass");
    assert.deepEqual(entries, [
        { folder: "Work/Mail", name: "Login", ...login, ...site, ...notes("Note") },
        {
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111", securityCode: "123", expiryDate: "06/2030" },
            ...notes("First\nSecond: line"),
            ...fields({ name: "Type", value: "Visa" }),
        },
        {
            name: "Home",
            type: "address",
            typeFields: { fullName: "Maria Example", street: "Street 1", city: "Helsinki", phone: "5551234" },
        },
        {
            name: "Key",
            type: "sshKey",
            typeFields: {
                passphrase: "secret",
                privateKey:
                    "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\n\nabc\n-----END RSA PRIVATE KEY-----",
                host: "example.com",
            },
        },
        { name: "Note", ...notes("Just: a note") },
    ]);
});

test("1Password 1PUX", () => {
    const field = (id, title, value) => ({ id, title, value });
    const item = (categoryUuid, title, details, overview) => ({
        categoryUuid,
        state: "active",
        details,
        overview: { title, ...overview },
    });
    const data = {
        accounts: [
            {
                vaults: [
                    {
                        attrs: { name: "Personal" },
                        items: [
                            item(
                                "001",
                                "Login",
                                {
                                    loginFields: [
                                        { designation: "username", value: "maria", fieldType: "T" },
                                        { designation: "password", value: "example-pass", fieldType: "P" },
                                        { name: "remember", value: "✓", fieldType: "C" },
                                    ],
                                    notesPlain: "Note",
                                    sections: [
                                        {
                                            title: "Security",
                                            fields: [
                                                field("a", "one-time password", { totp: "JBSWY3DPEHPK3PXP" }),
                                                field("b", "Answer", { concealed: "blue" }),
                                                field("c", "", { string: "text" }),
                                                field("d", "Since", { date: 1614298860 }),
                                                field("e", "Mail", { email: { email_address: "m@example.com" } }),
                                            ],
                                        },
                                    ],
                                },
                                {
                                    url: "https://example.com/",
                                    urls: [{ url: "https://example.com/" }],
                                    tags: ["a", "b|c"],
                                }
                            ),
                            item("002", "Card", {
                                sections: [
                                    {
                                        fields: [
                                            field("cardholder", "cardholder name", { string: "Maria" }),
                                            field("ccnum", "number", { creditCardNumber: "4111" }),
                                            field("expiry", "expiry date", { monthYear: 203004 }),
                                            field("creditLimit", "credit limit", { string: "100" }),
                                        ],
                                    },
                                ],
                            }),
                            item("004", "Me", {
                                sections: [
                                    {
                                        fields: [
                                            field("firstname", "first name", { string: "Maria" }),
                                            field("lastname", "last name", { string: "Example" }),
                                            field("address", "address", {
                                                address: {
                                                    street: "Street 1",
                                                    city: "Helsinki",
                                                    zip: "00100",
                                                    country: "fi",
                                                },
                                            }),
                                        ],
                                    },
                                ],
                            }),
                            item("005", "Password", { password: "example-pass" }),
                            item("006", "File", { documentAttributes: { fileName: "a.pdf" } }),
                            item("114", "Key", {
                                sections: [
                                    {
                                        fields: [
                                            field("private_key", "private key", {
                                                sshKey: { privateKey: "a", metadata: { publicKey: "b" } },
                                            }),
                                        ],
                                    },
                                ],
                            }),
                        ],
                    },
                ],
            },
        ],
    };
    const { format, entries, leftOut } = read(data);
    assert.equal(format, "1Password");
    assert.deepEqual(leftOut, ["File"]);
    const folder = "Personal";
    assert.deepEqual(entries, [
        {
            folder,
            name: "Login",
            ...login,
            ...site,
            ...otp("maria"),
            ...notes("Note"),
            tags: "a|b c",
            ...fields(
                secret("Answer", "blue"),
                { name: "Security", value: "text" },
                { name: "Since", value: "2021-02-26" },
                { name: "Mail", value: "m@example.com" }
            ),
        },
        {
            folder,
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111", expiryDate: "04/2030" },
            ...fields({ name: "credit limit", value: "100" }),
        },
        {
            folder,
            name: "Me",
            type: "address",
            typeFields: {
                fullName: "Maria Example",
                street: "Street 1",
                city: "Helsinki",
                postalCode: "00100",
                country: "fi",
            },
        },
        { folder, name: "Password", password: "example-pass" },
        { folder, name: "File" },
        { folder, name: "Key", type: "sshKey", typeFields: { privateKey: "a", publicKey: "b" } },
    ]);
});

test("1Password CSV", () => {
    const text = `Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes
Login,https://example.com,maria,example-pass,,false,false,a;b,Note`;
    const { format, entries } = read(text);
    assert.equal(format, "1Password");
    assert.deepEqual(entries, [{ name: "Login", ...login, ...site, ...notes("Note"), tags: "a|b" }]);
});

const protonItem = (type, name, content, others) => ({
    state: 1,
    aliasEmail: null,
    ...others,
    data: { metadata: { name, note: "" }, extraFields: [], type, content, ...others?.data },
});

test("Proton Pass JSON", () => {
    const { format, entries, leftOut } = read({
        version: "1.40.0",
        encrypted: false,
        vaults: {
            id: {
                name: "Personal",
                folders: [
                    { folderId: "1", parentFolderId: null, name: "Work" },
                    { folderId: "2", parentFolderId: "1", name: "Mail" },
                ],
                items: [
                    protonItem(
                        "login",
                        "Login",
                        {
                            itemEmail: "m@example.com",
                            itemUsername: "maria",
                            password: "example-pass",
                            autofillUrls: [
                                { url: "https://example.com/", mode: 0 },
                                { url: "https://never.example.com/", mode: 2 },
                            ],
                            totpUri: "",
                            passkeys: [{}],
                        },
                        { folderId: "2" }
                    ),
                    protonItem("login", "Older", {
                        itemEmail: "maria",
                        password: "example-pass",
                        urls: ["https://example.com/"],
                    }),
                    protonItem("creditCard", "Card", {
                        cardholderName: "Maria",
                        cardType: 0,
                        number: "4111",
                        expirationDate: "2030-04",
                    }),
                    protonItem("identity", "Me", {
                        fullName: "Maria Example",
                        streetAddress: "Street 1",
                        passportNumber: "123",
                        extraWorkDetails: [{ fieldName: "Desk", type: "text", data: { content: "5" } }],
                    }),
                    protonItem("alias", "Alias", {}, { aliasEmail: "alias@example.com" }),
                    protonItem("wifi", "Network", {
                        ssid: "Home",
                        password: "example-pass",
                        security: 3,
                        sections: [],
                    }),
                    protonItem("custom", "Custom", {
                        sections: [{ sectionFields: [{ fieldName: "Code", type: "hidden", data: { content: "1" } }] }],
                    }),
                    protonItem("note", "Trash", {}, { state: 2 }),
                ],
            },
        },
    });
    assert.equal(format, "Proton Pass");
    assert.deepEqual(leftOut, ["Login"]);
    const folder = "Personal";
    assert.deepEqual(entries, [
        {
            folder: "Personal/Work/Mail",
            name: "Login",
            ...login,
            ...site,
            ...fields({ name: "Email", value: "m@example.com" }, { name: "URL", value: "https://never.example.com/" }),
        },
        { folder, name: "Older", ...login, ...site },
        {
            folder,
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111", expiryDate: "04/2030" },
        },
        {
            folder,
            name: "Me",
            type: "address",
            typeFields: { fullName: "Maria Example", street: "Street 1" },
            ...fields(secret("Passport number", "123"), { name: "Desk", value: "5" }),
        },
        { folder, name: "Alias", userName: "alias@example.com" },
        {
            folder,
            name: "Network",
            password: "example-pass",
            ...fields({ name: "SSID", value: "Home" }, { name: "Security", value: "WPA3" }),
        },
        { folder, name: "Custom", ...fields(secret("Code", "1")) },
    ]);
});

test("Proton Pass CSV", () => {
    const text = `type,name,url,autofillUrls,email,username,password,note,totp,createTime,modifyTime,vault
login,Login,https://example.com/,"[{""url"":""https://example.com/"",""mode"":0}]",,maria,example-pass,Note,,1,1,Personal
login,Older,"https://example.com/, https://example.org/",,maria,,example-pass,,,1,1,Personal
creditCard,Card,,,,,,"{""cardholderName"":""Maria"",""number"":""4111"",""note"":""Note""}",,1,1,Personal`;
    const { format, entries } = read(text);
    assert.equal(format, "Proton Pass");
    const folder = "Personal";
    assert.deepEqual(entries, [
        { folder, name: "Login", ...login, ...site, ...notes("Note") },
        {
            folder,
            name: "Older",
            ...login,
            domain: "example.com",
            sites: [{ address: "example.com" }, { address: "example.org" }],
        },
        {
            folder,
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111" },
            ...notes("Note"),
        },
    ]);
});

test("Dashlane, with many files", () => {
    const { format, entries, leftOut } = readFiles({
        "credentials.csv": `username,username2,username3,title,password,note,url,category,otpUrl
maria,second,,Login,example-pass,Note,https://example.com,Work,`,
        "payments.csv": `type,account_name,account_holder,cc_number,code,expiration_month,expiration_year,routing_number,account_number,country,issuing_bank,note,name
payment_card,Maria,,4111,123,04,2030,,,FI,,,Card
bank,Savings,Maria,,,,,1,2,FI,Example,,`,
        "ids.csv": `type,number,name,issue_date,expiration_date,place_of_issue,state
passport,123,Maria,2022-1-30,2032-1-30,,`,
        "personalInfo.csv": `type,title,first_name,middle_name,last_name,login,date_of_birth,place_of_birth,email,email_type,item_name,phone_number,address,country,state,city,zip,address_recipient,address_building,address_apartment,address_floor,address_door_code,job_title,url
address,,,,,,,,,,Home,,Street 1,FI,,Helsinki,00100,Maria,,2,,,,`,
        "securenotes.csv": "title,note\nNote,Text",
        "something.csv": "a,b\n1,2",
    });
    assert.equal(format, "Dashlane");
    assert.deepEqual(leftOut, ["something.csv"]);
    const contents = entries.map(({ id: _id, parentId: _parentId, ...entry }) => entry);
    const country = { name: "Country", value: "FI" };
    assert.deepEqual(contents, [
        { name: "Work" },
        { name: "Login", ...login, ...site, ...notes("Note"), ...fields({ name: "Username2", value: "second" }) },
        {
            name: "Card",
            type: "card",
            typeFields: { cardholder: "Maria", cardNumber: "4111", securityCode: "123", expiryDate: "04/2030" },
            ...fields(country),
        },
        {
            name: "Savings",
            ...fields(
                { name: "Account holder", value: "Maria" },
                { name: "Routing number", value: "1" },
                secret("Account number", "2"),
                country,
                { name: "Issuing bank", value: "Example" }
            ),
        },
        {
            name: "Passport, Maria",
            ...fields(
                { name: "Name", value: "Maria" },
                { name: "Issue date", value: "2022-1-30" },
                { name: "Expiration date", value: "2032-1-30" },
                secret("Number", "123")
            ),
        },
        {
            name: "Home",
            type: "address",
            typeFields: { fullName: "Maria", street: "Street 1", postalCode: "00100", city: "Helsinki", country: "FI" },
            ...fields({ name: "Address apartment", value: "2" }),
        },
        { name: "Note", ...notes("Text") },
    ]);
});

test("NordPass", () => {
    const text = `name,url,additional_urls,username,password,note,cardholdername,cardnumber,cvc,pin,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type,custom_fields
Work,,,,,,,,,,,,,,,,,,,,,,
Login,https://example.com,"[""https://example.org""]",maria,example-pass,Note,,,,,,,Work,,,,,,,,,password,"[{""type"":""hidden"",""label"":""Code"",""value"":""1""}]"
Card,,,,,,Maria,4111,123,0000,04/30,00100,,,,,,,,,,credit_card,
Me,,,,,,,,,,,00100,,Maria Example,555,,Street 1,A 2,Helsinki,,,identity,
Text,,,,,Only a note,,,,,,,,,,,,,,,,note,`;
    const { format, entries } = read(text);
    assert.equal(format, "NordPass");
    assert.deepEqual(entries, [
        {
            folder: "Work",
            name: "Login",
            ...login,
            domain: "example.com",
            ...notes("Note"),
            sites: [{ address: "example.com" }, { address: "example.org" }],
            ...fields(secret("Code", "1")),
        },
        {
            name: "Card",
            type: "card",
            typeFields: {
                cardholder: "Maria",
                cardNumber: "4111",
                securityCode: "123",
                pin: "0000",
                expiryDate: "04/30",
            },
            ...fields({ name: "Zipcode", value: "00100" }),
        },
        {
            name: "Me",
            type: "address",
            typeFields: {
                fullName: "Maria Example",
                phone: "555",
                street: "Street 1\nA 2",
                city: "Helsinki",
                postalCode: "00100",
            },
        },
        { name: "Text", ...notes("Only a note") },
    ]);
});

test("KeePassXC CSV", () => {
    const text = `"Group","Title","Username","Password","URL","Notes","TOTP","Icon","Last Modified","Created"
"Root","First","maria","example-pass","https://example.com","","","0","2026-01-01T00:00:00Z","2026-01-01T00:00:00Z"
"Root/Work/Mail","Second","maria","example-pass","","","","0","2026-01-01T00:00:00Z","2026-01-01T00:00:00Z"`;
    const { format, entries } = read(text);
    assert.equal(format, "KeePassXC");
    assert.deepEqual(entries, [
        { name: "First", ...login, ...site },
        { folder: "Work/Mail", name: "Second", ...login },
    ]);
});

test("KeePass XML", () => {
    const string = (key, value, attributes = {}) =>
        node("String", node("Key", key), { ...node("Value", value), attributes });
    const isSecret = { ProtectInMemory: "True" };
    const group = (id, name, ...children) => node("Group", node("UUID", id), node("Name", name), ...children);
    const entry = (title, ...children) => node("Entry", string("Title", title), ...children);
    const passkey = flag => [
        string("KPEX_PASSKEY_CREDENTIAL_ID", "ab-_"),
        string(
            "KPEX_PASSKEY_PRIVATE_KEY_PEM",
            "-----BEGIN PRIVATE KEY-----\nBggqhkjO\nPQMBBw==\n-----END PRIVATE KEY-----"
        ),
        string("KPEX_PASSKEY_RELYING_PARTY", "example.com"),
        string("KPEX_PASSKEY_USER_HANDLE", "dXNlcg"),
        string("KPEX_PASSKEY_USERNAME", "maria"),
        string("KPEX_PASSKEY_FLAG_BE", flag),
    ];
    const file = node(
        "KeePassFile",
        node("Meta", node("RecycleBinEnabled", "True"), node("RecycleBinUUID", "bin")),
        node(
            "Root",
            group(
                "root",
                "Database",
                entry(
                    "First",
                    string("UserName", "maria"),
                    string("Password", "example-pass", isSecret),
                    string("URL", "https://example.com"),
                    string("Notes", "a\nb"),
                    string("KP2A_URL_1", "https://example.org"),
                    string("TimeOtp-Secret-Base32", "JBSWY3DPEHPK3PXP", isSecret),
                    string("TimeOtp-Algorithm", "HMAC-SHA-256"),
                    string("Answer", "blue", isSecret),
                    string("Color", "red"),
                    node("Tags", "one;two"),
                    node("History", entry("Earlier"))
                ),
                group(
                    "work",
                    "Work",
                    group("mail", "Mail", entry("With a file", node("Binary", node("Key", "a.txt")))),
                    entry("Passkey", ...passkey("1")),
                    entry("Older passkey", ...passkey("0"))
                ),
                group("bin", "Recycle Bin", entry("Deleted"))
            )
        )
    );
    const { format, entries, leftOut } = read("<xml>", () => file);
    assert.equal(format, "KeePass");
    assert.deepEqual(leftOut, ["Older passkey", "With a file"]);
    assert.deepEqual(entries[0], {
        name: "First",
        ...login,
        domain: "example.com",
        otpAuthKey: "otpauth://totp/maria?secret=JBSWY3DPEHPK3PXP&algorithm=SHA256",
        ...notes("a\nb"),
        tags: "one|two",
        sites: [{ address: "example.com" }, { address: "example.org" }],
        ...fields(secret("Answer", "blue"), { name: "Color", value: "red" }),
    });
    assert.deepEqual(
        entries.map(({ folder, name }) => [folder, name]),
        [
            [undefined, "First"],
            ["Work", "Passkey"],
            ["Work", "Older passkey"],
            ["Work/Mail", "With a file"],
        ]
    );
    const used = { id: "ab-_", rpId: "example.com", userId: "dXNlcg", userName: "maria", createdAt: 0 };
    assert.deepEqual(entries[1], {
        folder: "Work",
        name: "Passkey",
        passkeys: [{ ...used, privateKey: "BggqhkjOPQMBBw" }],
    });
    // What can't be used is still kept
    assert.equal(entries[2].customFields.length, 6);
});

test("files that can't be imported", () => {
    const files = {
        unknown: ["", "a,b\n1,2", "[1]", "{}", "some text"],
        damaged: ['name,url,username,password\na,b,c,"d', "name,url,username,password\na,b,c,d,e", "{", "<xml>"],
        encrypted: [
            { encrypted: true, passwordProtected: true, data: "2.abc" },
            { encrypted: true, vaults: {} },
        ],
        empty: ["name,url,username,password", { encrypted: false, items: [] }],
    };
    for (const [code, contents] of Object.entries(files)) {
        for (const content of contents) {
            const parseXml = () => {
                throw new SyntaxError("not XML");
            };
            assert.throws(() => read(content, parseXml), failsWith(code), JSON.stringify(content));
        }
    }
    assert.throws(() => readFiles({}), failsWith("unknown"));
});

test("the name tells which files have no password", () => {
    assert.ok(["C:\\a.csv", "/a/export.JSON", "a.1pux", "a.xml", "a.zip"].every(isExportFile));
    assert.ok(!["a.pkd", "csv", "a.csv.pkd"].some(isExportFile));
});
