# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

PasswordKeeper is a cross-platform desktop password manager: a Tauri 2 app with a Rust backend (`src-tauri/`) and a React 19 / TypeScript / Ant Design frontend (`src/`), built with Vite. Data is stored in a single encrypted `.pkd` file. A server version is being built in `server/` (ASP.NET Core and PostgreSQL).

## Commands

Run from the repository root unless noted. The package manager is npm.

- First-time setup: `./init.ps1` (Windows) or `./init.sh` (Linux/macOS)
- Run the app in development: `npm run tauri dev`. This starts Vite on fixed port 1420. `npm run dev` alone serves only the frontend, which needs the Tauri runtime to work.
- Type-check and build the frontend: `npm run build`
- Lint and format check (Biome, `src/**/*.{ts,tsx}` only): `npm run lint`; auto-fix: `npm run lint-fix`
- Check only the Rust code: `cargo check --manifest-path src-tauri/Cargo.toml`
- Release binary without installers: `npm run test-release`; with installers: `npm run release` (updater artifacts need `TAURI_SIGNING_PRIVATE_KEY`)
- Test the Rust code: `cargo test --manifest-path src-tauri/Cargo.toml --workspace`. Needs `dist/`, so run `npm run build` first on a fresh clone. The test of `server-client` with a real server is run by `ClientTests.cs` of the server

Server, run from `server/` (details in `server/README.md`):

- Create or update the databases: `./setup.ps1 -Test` or `./setup.sh --test`; needs PostgreSQL 18. It changes the database passwords, so restart a running server
- Generate the entities after a new migration: `./scaffold.ps1` or `./scaffold.sh`
- Build and test: `dotnet test --solution PasswordKeeper.slnx`
- Format: `dotnet format PasswordKeeper.slnx --exclude src/PasswordKeeper.Data/Context src/PasswordKeeper.Data/Entities`
- Lint the SQL: `sqlfluff lint migrations` in `server/database`

Only the file encryption and the libraries in `src-tauri/crates` have unit tests. The user interface has only WebdriverIO E2E tests in `webdriver/webdriverio`, which run against the release binary:

- Everything, including installing `tauri-driver` and building the release binary: `npm i`, then `./run_e2e.ps1` or `./run_e2e.sh` from `webdriver/webdriverio`. Windows needs Microsoft Edge WebDriver on the path, Linux needs `webkit2gtk-driver`, and macOS is not supported.
- One spec, with the binary already built: `npx wdio run wdio.conf.ts --spec test/specs/main_initial.e2e.ts`

`PasswordKeeper-help/` is a separate Docusaurus site with its own `package.json` (`npm start`, `npm run build`). Pushes to `develop` that touch it deploy to GitHub Pages.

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
- Signing in needs the test server at `http://localhost:8080`. To try the app without touching the user's own settings, use `npm run tauri dev -- --config '{"identifier":"PasswordKeeperTest"}'`. Saved account keys are in the system's credential store regardless of it.

**Vault in the app.** `App.tsx` shows either a file or the vault of the signed-in user (`isVault`) in the same views. `src/hooks/UseVault.ts` has the state and saves each change at once, and `src/utilities/app/Vault.ts` converts between the server's items and `DataEntry`, and imports and exports `.pkd` files.
- In the vault the folder is chosen separately and `tags` doesn't affect it. Don't use `updateDataSource` or `deleteEntryOrCategory` there.
- The server's commands tell each change only once, so all of them go through the queue (`run`) of `useVault`. Results that arrive after locking or signing out must be dropped.
- Nothing of the vault may stay in the view or its state after locking or signing out.
- Each item has the user's permission in `vault`: check `canWrite` and `canModify` before offering a change. A new way to save entries must not pick a shared folder by itself, as importing and **Add item** don't.
- `SharingPopup` and `GroupsPopup` read the vault from `useVault` and keep only unsaved changes, with the revision they are based on. Neither reads names or access from anywhere but `server-client`, which has checked them.
- `server-client/src/offline.rs` keeps the encrypted copy for reading without a connection in the `vaults` folder of the app's local data. It must never contain readable data. The copy also remembers what has been received, so that older data from the server is refused.

**Data model** (`src/types/PasswordEntry.ts`, `src/misc/DataUtils.ts`, `src/utilities/app/Files.ts`):
- Entries and categories are both `DataEntry` items in one flat array. Categories have `parentId === -1`; entries point at their category's `id`.
- `tags` is a `|`-separated string, and in a file the first tag determines an entry's category. `updateDataSource` and `deleteEntryOrCategory` keep `parentId` in sync and create missing categories, so change data through them.
- Uncategorized entries belong to the special category with id `generalId` (-1000) and name `#NO_CATEGORY#`, which cannot be deleted.
- `loadFile` migrates older data: a bare array, then an unversioned `FileData`, then `version: 1`. Keep these paths working when changing the model.

**App state.** `src/App.tsx` owns nearly all state (data source, tags, current file, dirty flag, lock state, popup visibility) and passes it down as props; the only context is `AntdThemeContext`. Closing a file resets state by reloading the window.

**Security behavior** that changes should preserve:
- `lockView` clears the selected entry, search and popups after the inactivity timeout. A new popup that shows sensitive data must be closed there too.
- Copied values are cleared from the clipboard after 15 seconds, if the clipboard still holds them. Copies made from code (not a user copy event) must call `clipboardNotifyOther()` to trigger this.
- The file password is kept in `react-secure-storage` so the file can be saved without asking again. Finish every file-close path through `reloadAsClosed` in `App.tsx`, which clears it, and exit the app through `exitApp`, not `exit(0)` directly. Window closing is handled only in the `onCloseRequested` listener in `App.tsx`, which asks about unsaved changes and then clears the password; UI that closes the window should just call `appWindow.close()`.
- Notes may be written by someone else. Show them only through `NoteView`, and give them to an editor only after `cleanNoteHtml`. The content security policy is in `tauri.conf.json` and doesn't apply in `npm run tauri dev`, so try anything that loads something in a built app. `stay_in_app` in `lib.rs` keeps the window from leaving the app.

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

Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` together. Pushing to a `release/**` branch runs the release publishing workflow. The main development branch is `develop`.
