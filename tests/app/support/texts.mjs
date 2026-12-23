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
// The texts of the app in its languages.

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { root } from "./paths.mjs";

/** Reads the texts of a language as pairs of a key and a text. */
const readTexts = locale => {
    const folder = join(root, "src", "localization", locale);
    const flatten = (value, key) =>
        typeof value === "string"
            ? [[key, value]]
            : Object.entries(value).flatMap(([name, child]) => flatten(child, `${key}.${name}`));
    return readdirSync(folder).flatMap(name =>
        flatten(JSON.parse(readFileSync(join(folder, name, "localization.json"), "utf8")), name)
    );
};

/**
 * Creates a function that translates the English texts of the app.
 * @param locale The code of the language.
 * @param names Other texts to translate from English, such as the names of the entries that are created.
 * @returns The function. Without values for the placeholders of the text, it returns the longest part between them.
 */
export const createTranslate = (locale, names) => {
    const english = readTexts("en");
    const translated = new Map(readTexts(locale));
    return (text, values) => {
        const found = new Set(english.filter(([, value]) => value === text).map(([key]) => translated.get(key)));
        if (text in names) {
            found.add(locale === "en" ? text : names[text]);
        }
        if (found.size !== 1) {
            throw new Error(`The text "${text}" has ${found.size} translations.`);
        }
        const [result] = found;
        if (values) {
            return result.replaceAll(/{{(.+?)}}/g, (_, name) => values[name]);
        }
        return result
            .split(/{{.+?}}/)
            .reduce((longest, part) => (part.length > longest.length ? part : longest))
            .trim();
    };
};
