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
// The test database. The tests of the server use the same one, so the two can't run at the same time.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { serverTests } from "./paths.mjs";
import { waitFor } from "./processes.mjs";

const databaseName = "password_keeper_test";
const setupHint = 'Run "setup.ps1 -Test" in the server folder.';

const readConnectionString = () => {
    const fromEnvironment = process.env.ConnectionStrings__PasswordKeeperTest;
    if (fromEnvironment) {
        return fromEnvironment;
    }
    const secrets = execFileSync("dotnet", ["user-secrets", "list", "--project", serverTests], { encoding: "utf8" });
    const found = secrets.match(/^ConnectionStrings:PasswordKeeperTest = (.+)$/m);
    if (!found) {
        throw new Error(`The test database is missing. ${setupHint}`);
    }
    return found[1].trim();
};

const findPsql = () => {
    // The PostgreSQL installer doesn't add psql to the path
    const folder = join(process.env.ProgramFiles ?? "", "PostgreSQL");
    const versions = existsSync(folder) ? readdirSync(folder).sort((a, b) => Number(b) - Number(a)) : [];
    return versions.map(version => join(folder, version, "bin", "psql.exe")).find(existsSync) ?? "psql";
};

/** The connection string of the test database, for the limited user of the server. */
export const connectionString = readConnectionString();

const settings = Object.fromEntries(
    connectionString
        .split(";")
        .filter(Boolean)
        .map(part => [part.slice(0, part.indexOf("=")).trim().toLowerCase(), part.slice(part.indexOf("=") + 1).trim()])
);
// Everything in the database is deleted, so no other name will do
if (settings.database !== databaseName) {
    throw new Error(`The tests use only the database ${databaseName}, not ${settings.database}.`);
}

const query = sql =>
    execFileSync(
        findPsql(),
        // biome-ignore format: a parameter and its value on the same line
        [
            "-X", "-q", "-t", "-A",
            "-v", "ON_ERROR_STOP=1",
            "-h", settings.host,
            "-p", settings.port ?? "5432",
            "-U", settings.username,
            "-d", databaseName,
            "-c", sql,
        ],
        { encoding: "utf8", env: { ...process.env, PGPASSWORD: settings.password } }
    ).trim();

/** Deletes all users and what they have, after checking that nothing else is using the database. */
export const emptyDatabase = async () => {
    const others = `SELECT count(*) FROM pg_stat_activity WHERE datname = '${databaseName}' AND pid <> pg_backend_pid()`;
    // The connections of the previous test file may still be closing
    await waitFor(
        `others to stop using ${databaseName}. Are the tests of the server running?`,
        () => query(others) === "0"
    );
    query(
        ["user_groups", "vault_directories", "users"].map(table => `DELETE FROM password_keeper.${table};`).join(" ")
    );
};
