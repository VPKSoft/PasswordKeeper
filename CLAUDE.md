# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

PasswordKeeper is a cross-platform desktop password manager: a Tauri 2 app with a Rust backend (`src-tauri/`) and a React 19 / TypeScript / Ant Design frontend (`src/`), built with Vite. The passwords are on a server (`server/`, ASP.NET Core and PostgreSQL), encrypted by the app. Encrypted `.pkd` files are only imported and exported, and the files of other password managers only imported. The released versions up to 0.9.2 work only with files.

## Commands

Run from the repository root unless noted. The package manager is npm.

- First-time setup: `./init.ps1` (Windows) or `./init.sh` (Linux/macOS)
- Run the app in development: `npm run tauri dev`. This starts Vite on fixed port 1420. `npm run dev` alone serves only the frontend, which needs the Tauri runtime to work.
- Type-check and build the frontend: `npm run build`
- Lint and format check (Biome, only `src/**/*.{ts,tsx}` and `tests/app/**/*.mjs`): `npm run lint`; auto-fix: `npm run lint-fix`
- Check only the Rust code: `cargo check --manifest-path src-tauri/Cargo.toml`
- Release binary without installers: `npm run test-release`; with installers: `npm run release` (updater artifacts need `TAURI_SIGNING_PRIVATE_KEY`)
- Test the Rust code: `cargo test --manifest-path src-tauri/Cargo.toml --workspace`. Needs `dist/`, so run `npm run build` first on a fresh clone. The test of `server-client` with a real server is run by `ClientTests.cs` of the server

Server, run from `server/` (details in `server/README.md`):

- Create or update the databases: `./setup.ps1 -Test` or `./setup.sh --test`; needs PostgreSQL 18. It changes the database passwords, so restart a running server
- Generate the entities after a new migration: `./scaffold.ps1` or `./scaffold.sh`
- Build and test: `dotnet test --solution PasswordKeeper.slnx`
- Format: `dotnet format PasswordKeeper.slnx --exclude src/PasswordKeeper.Data/Context src/PasswordKeeper.Data/Entities`
- Lint the SQL: `sqlfluff lint migrations` in `server/database`

Tests of the whole app with a real server, only on Windows, except that the test of the browser extension also works on Linux (details in `tests/app/README.md`):

- Everything, including building the server and the test copy of the app: `npm run test-app`. Needs the test database of the server (`./setup.ps1 -Test`), and can't run at the same time as the tests of the server, as both empty it
- One scenario without building again: `npm run test-app -- --no-build sharing`

- What the frontend and the Rust code must read alike, and reading the files of other password managers: `npm run test-unit`

Browser extension, in `extension/` with its own `package.json` (details in `extension/README.md`): `npm run build` type-checks and builds it.

Apart from those, only the file encryption, the one-time codes and the libraries in `src-tauri/crates` have unit tests. The tests of the app find things by their English texts and CSS classes, so changing those can break them. When you change what the user can do, change or add a step in `tests/app`, and see it fail without your change.

`PasswordKeeper-help/` is a separate Docusaurus site with its own `package.json` (`npm start`, `npm run build`). Pushes to `develop` that touch it deploy to GitHub Pages at once, so say what isn't released. The Finnish pages and pictures are in `i18n/fi/docusaurus-plugin-content-docs/current`: change them together with the English ones in `docs`. Their headings have the ids of the English ones (`{#id}`), so that links work in both.

## Architecture

**Rust/TypeScript boundary.** All Tauri commands are in `src-tauri/src/lib.rs` and delegate to `encryption.rs`, `config.rs`, `auth2fa.rs` and `fonts.rs`. A new command must be added to `generate_handler!`; a new Tauri plugin needs both a `.plugin(...)` registration in `run()` and permissions in `src-tauri/capabilities/`. Commands generally report failure in their return value (a `bool`, or a struct with an `error`/`success` flag) rather than by rejecting. Result types are mirrored by hand in TypeScript, e.g. `AppConfig` in `config.rs` and `Settings` in `src/utilities/app/Settings.ts`, which both use snake_case fields.

**Encrypted file.** The backend treats file contents as an opaque JSON string; the data model lives entirely in the frontend. The layout on disk is salt (32 bytes), nonce (12), little-endian u64 length, then AES-256-GCM-SIV ciphertext, with the key derived by Argon2id. The format has no version header, so changing the layout or `argon2_config()` makes existing files unreadable. `test_data/current_format.pkd` must keep opening. Saving replaces the file only after everything has been written.

**Server encryption.** `src-tauri/crates/vault-crypto` is phase 1 of `docs/server-migration-plan.md`; its README describes the formats and what callers must check. Its fixed values in `tests/vectors.json` must keep opening: for a format change, add a new version instead of regenerating them.

**Server.** `docs/server-migration-plan.md` has the design and phases. It must never receive passwords, keys or readable password data.
- The schema changes only through Flyway migrations in `server/database/migrations`; there are no EF Core migrations. Never edit a released migration. A new table needs its own `GRANT` to `password_keeper_app`.
- `Context/` and `Entities/` in `PasswordKeeper.Data` are generated, and CI fails if they differ from the migrations. Put additions in `partial` classes in another folder.
- Accounts: tokens and sign-in keys are random 256-bit values, stored only as SHA-256 hashes; the slow Argon2id runs in the app. The admin has no vault, so its key fields are always null. Add an audit event to each change to an account, with no keys, tokens or typed text in it.
- Vault: every query for directories or entries starts from `VaultData.GetDirectories`, which limits them to those where the user has the given permission. A change to entries must first raise `change_number` of the directory, which also locks it; synchronizing depends on that order.
- Sharing: changing access locks the directory or group by raising `access_revision`, so saving entries and changing the key can't overlap. Anything that takes someone's access away must set `needs_new_key` (`RequireNewKeys...`). The server can't check signatures, so it must keep the old permissions and memberships for the apps to check.
- Every endpoint needs signing in by default and must be listed with its audience in `AccessTests.cs`.
- Tests use the real test database as the server's own limited database user, and delete all its users. Tests that use it belong to the `DatabaseCollection`, which runs them one at a time.
- Flyway's version is in both `flyway-downloads.txt` and `compose.yaml`; `dotnet-ef` must match the EF Core packages.

**Sharing in the client.** `server-client/src/access.rs` decides what to trust, and `sharing.rs` makes the changes. Never use a permission, membership or public key from the server without going through `Trust`, and never give a key to someone automatically unless a manager has already approved them with the same public keys. `Trust` stops trusting those whose keys aren't the signed ones (`drop_unverified`). `src/sharing/tests.rs` has a server that lies; a new rule needs a test there that fails without it.

**Server account in the app.** `src-tauri/crates/server-client` does the work, `src-tauri/src/server.rs` has the commands, `src/utilities/app/Server.ts` mirrors the types, and `ServerPopup` shows the views in `src/components/software/server`.
- Tokens and opened keys stay in Rust. Never return them to the frontend. Only the new keys, the account key and invitations are, to be written down or copied.
- These commands reject with `{ code, message }`. Each code, also from the server's `ApiProblem.cs`, needs an `error_<code>` text in the `server` localization, and each audit event an `event_<type>`. Call them through `useServerAction`.
- `lockView` calls `server_lock` through `useVault`, which erases the keys. `lock_count` in the client makes a sign-in that was going on end up locked too.
- `known_servers.rs` recognizes a server by the code of its key (`ServerKey.cs`), and `connect` must be used for every connection. Never add a way to continue without the code or to accept any certificate, and never use HTTP, not even in development.
- Signing in needs the development server at `https://localhost:8443`, started with `dotnet run`. Its server code is in its log. To try the app without touching the user's own settings, use `npm run tauri dev -- --config '{"identifier":"PasswordKeeperTest"}'`. Saved account keys are in the system's credential store regardless of it.

**Vault in the app.** `App.tsx` shows the vault of the signed-in user (`isOpen`), or `StartView` when nobody has signed in or the user is the admin. `src/hooks/UseVault.ts` has the state and saves each change at once, and `src/utilities/app/Vault.ts` converts between the server's items and `DataEntry`, and imports and exports `.pkd` files.
- The folder of an entry is chosen separately and `tags` doesn't affect it.
- The server's commands tell each change only once, so all of them go through the queue (`run`) of `useVault`. Results that arrive after locking or signing out must be dropped.
- Nothing of the vault may stay in the view or its state after locking or signing out.
- Each item has the user's permission in `vault`: check `canWrite` and `canModify` before offering a change. A new way to save entries must not pick a shared folder by itself, as importing and **Add item** don't.
- `SharingPopup` and `GroupsPopup` read the vault from `useVault` and keep only unsaved changes, with the revision they are based on. Neither reads names or access from anywhere but `server-client`, which has checked them.
- `server-client/src/offline.rs` keeps the encrypted copy for reading without a connection in the `vaults` folder of the app's local data. It must never contain readable data. The copy also remembers what has been received, so that older data from the server is refused.

**Browser extension.** `docs/browser-extension-plan.md` has the design and what isn't done. The extension asks the app for logins through a host program (`crates/browser-host`), which only passes messages. All the rules are in `src-tauri/src/browser/link.rs`, and `crates/site-match` compares the addresses.
- `STORE_IDS` in `browser/install.rs` has the IDs given by the stores. A released app accepts only those, and the Firefox ID.
- Only logins are given, only for their `sites`, and one at a time. `browser/login.rs` and `EntryTypes.ts` must read entries alike: add a case to `test_data/browser_entries.json`, which both test.
- The app and the extension are updated at different times, so keep the messages working. An error code needs an `error_<code>` text in `extension/public/_locales`.
- Passkeys: the private key never leaves the app, `Page::passkey_site` decides which site a page may use, and a page gets a new passkey only after the entry has been saved. The functions in `PasskeyPage.ts` that run in a page can't use anything outside of themselves.
- Read entries for it with `read_entries`, never with `server_vault_contents`, which tells each change only once.
- `build.rs` builds the host program into the app, which writes it to its data folder when the user turns the feature on.

**Importing from other password managers.** `src-tauri/src/export_file.rs` reads the text of the file, also from a ZIP, and `src/utilities/importers` turns it into entries, which `useVault` imports like those of a `.pkd` file. `ReadExport.ts` finds the format by the contents, never by the name.
- The importers run also in Node for `tests/unit/Importers.test.mjs`, so they import values with the `.ts` extension and use nothing of Tauri or the DOM.
- Nothing may be lost silently: what has no field of its own becomes a custom field, and an entry with something that can't be imported is marked with `isIncomplete`.
- The same file must always give the same entries, as importing again skips those that are equal.

**Data model** (`src/types/PasswordEntry.ts`, `src/misc/DataUtils.ts`, `src/utilities/app/Files.ts`):
- Entries and categories are both `DataEntry` items in one flat array. Categories have `parentId === -1`; entries point at their category's `id`.
- `src/misc/EntryTypes.ts` has the types of the entries and their fields. The names of the types and the keys of the fields are saved in the entries, so never rename or remove one. Each needs a `type_<type>` or `field_<key>` text in the `entries` localization. An entry without a `type` is a login, whose fields are in the entry itself; those of the other types are in `typeFields`, and those added by the user in `customFields`.
- Read the fields only with the functions of `EntryTypes.ts`. Someone else, or a newer version of the app, may have written the entry, so what isn't known must be kept when saving, and an unknown field is displayed as a secret.
- `tags` is a `|`-separated string, and in a file made with an earlier version the first tag is the category of the entry.
- In a file the uncategorized entries belong to the special category with id `generalId` (-1000) and name `#NO_CATEGORY#`. In the vault they are in the folder marked with `isGeneral`.
- `loadFile` migrates older data: a bare array, then an unversioned `FileData`, then `version: 1`. Keep these paths working when changing the model.

**App state.** `src/App.tsx` owns nearly all state (selection, lock state, popup visibility) and passes it down as props, except the vault, which is in `useVault`. The only context is `AntdThemeContext`.

**Security behavior** that changes should preserve:
- `lockView` clears the selected entry, search and popups after the inactivity timeout. A new popup that shows sensitive data must be closed there too.
- `system_lock` in Rust erases the keys when the system is locked or goes to sleep, and tells the view with the event `system-locked`. Only the signals of Windows are tested, in `vault.test.mjs`. `LockScreen` covers the view while the account is locked, also that of the admin.
- Copied values are cleared from the clipboard after 15 seconds, if the clipboard still holds them. Copies made from code (not a user copy event) must call `clipboardNotifyOther()` to trigger this.
- No password is stored, not even that of an imported or exported file. Versions up to 0.9.2 kept the file password in the local storage (`@secure.` keys), and `App.tsx` erases it at start, so keep that. UI that closes the window should just call `appWindow.close()`.
- Notes may be written by someone else. Show them only through `NoteView`, and give them to an editor only after `cleanNoteHtml`. The content security policy is in `tauri.conf.json` and doesn't apply in `npm run tauri dev`, so try anything that loads something in a built app. `stay_in_app` in `lib.rs` keeps the window from leaving the app.
- In a built app on Windows the page has no network (`block_network` in `lib.rs`), as the policy doesn't cover opening pages, downloads and WebRTC. Anything that needs the network must be done in Rust.

**Settings** are stored in `config.json` in the app config directory, but `loadSettings` prefers the copy cached in `localStorage`. Hand edits to `config.json` are therefore ignored until that cache is cleared.

**Components.** `src/components/reusable` holds generic components, `software` holds PasswordKeeper-specific ones, and `app` holds the window title, menu and toolbar.

**Localization.** Use `useLocalize("<namespace>")` from `src/I18n.ts` for UI strings. They live in `src/localization/<en|fi>/<namespace>/localization.json`; a new namespace or locale must also be registered in `I18n.ts`. Translations are managed in Crowdin.

## Conventions

- TypeScript file names must be PascalCase, including hooks (`UseTimeout.ts`); Biome enforces this.
- Import React as `import * as React from "react"`. The `jsx: "react"` setting requires `React` in scope.
- Components are typically wrapped in styled-components, take `CommonProps`, set `className={classNames(Component.name, className)}`, and export the styled version.
- Source files start with the MIT license header, and types, props and functions have doc comments. Templates are in `.vscode/passwordKeeper.code-snippets`.
- Biome requires LF line endings.

## Releases

The app and the server have the same semantic version. `docs/versioning.md` tells which number to raise. Change it only with `npm run set-version -- major|minor|patch|X.Y.Z`, which updates every file that has it; CI runs `npm run check-version`. Pushing to a `release/**` branch publishes the version, with the notes in `docs/release-notes`. The main development branch is `develop`.
