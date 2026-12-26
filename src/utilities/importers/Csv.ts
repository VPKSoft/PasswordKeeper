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

/** A line of a CSV file, by the names of the columns in lower case. */
type CsvRecord = Record<string, string>;

/** The contents of a CSV file that has the names of the columns on its first line. */
type CsvTable = {
    /** The names of the columns as they are in the file. */
    columns: string[];
    records: CsvRecord[];
};

/**
 * Splits the text of a CSV file as described in RFC 4180.
 * @param text The text.
 * @returns The lines with their values. Empty lines are left out.
 */
const parseCsv = (text: string): string[][] => {
    const rows: string[][] = [];
    let row: string[] = [];
    let value = "";
    let isQuoted = false;
    const endRow = () => {
        row.push(value);
        value = "";
        if (row.length > 1 || row[0] !== "") {
            rows.push(row);
        }
        row = [];
    };
    for (let i = 0; i < text.length; i++) {
        const char = text[i];
        if (isQuoted) {
            if (char !== '"') {
                value += char;
            } else if (text[i + 1] === '"') {
                value += '"';
                i++;
            } else {
                isQuoted = false;
            }
        } else if (char === '"' && value === "") {
            isQuoted = true;
        } else if (char === ",") {
            row.push(value);
            value = "";
        } else if (char === "\n" || (char === "\r" && text[i + 1] === "\n")) {
            i += char === "\r" ? 1 : 0;
            endRow();
        } else {
            value += char;
        }
    }
    if (isQuoted) {
        // The end of the file is missing
        throw new SyntaxError("Unclosed quotation mark");
    }
    endRow();
    return rows;
};

/**
 * Reads a CSV file that has the names of the columns on its first line.
 * @param text The text.
 * @returns The contents.
 */
const readTable = (text: string): CsvTable => {
    const [header = [], ...rows] = parseCsv(text);
    const columns = header.map(name => name.trim());
    const records = rows.map(row => {
        if (row.slice(columns.length).some(value => value !== "")) {
            throw new SyntaxError("Too many values on a line");
        }
        return Object.fromEntries(columns.map((name, i) => [name.toLowerCase(), row[i] ?? ""]));
    });
    return { columns, records };
};

export { parseCsv, readTable };
export type { CsvRecord, CsvTable };
