# Server migration plan

Status: **all phases are implemented**, but the server version hasn't been released: the encryption library in [`src-tauri/crates/vault-crypto`](../src-tauri/crates/vault-crypto/README.md), and the database and server base in [`server`](../server/README.md). The app signs in to a server in **Tools > Server account**, through [`src-tauri/crates/server-client`](../src-tauri/crates/server-client/src/lib.rs). It then shows the user's passwords from the server, and can import and export `.pkd` files. The app no longer works without a server. Folders can be shared with users and groups. The [backup and restore guide](../server/BACKUP.md) and the help pages are written, and the four findings of the [security review](security-review.md) are fixed. What to do before the release is in [Before the release](#before-the-release). The choices still open are in [Decisions to confirm](#decisions-to-confirm).

## Goal

PasswordKeeper currently stores everything in one encrypted `.pkd` file per user. This plan moves it to a client and server:

- An ASP.NET Core backend stores the data in PostgreSQL. The Tauri app becomes its client.
- Users have personal directories, and shared directories they can use with other users or user groups.
- One admin manages users and their roles, but can't read any password data.
- Flyway creates the database tables, and EF Core scaffolds the entities from them.
- SQLFluff lints the SQL.

## Main principle: the server never sees password data

All encryption and decryption happens in the desktop app. The server stores encrypted data and never receives a master password, a decryption key or readable password data.

This is what keeps the admin out. Hiding data with permissions alone would not be enough, because an admin with access to the server or the database could go around them.

It has consequences to accept:

- **Nobody can reset a forgotten master password**, not even the admin. Each user gets a recovery key to keep in a safe place. Without both, the user's personal data is lost.
- **The admin can't give anyone access to a shared directory.** Someone who already has access must do it, because only their app has the key.
- The server can't search the contents. The app searches the decrypted data, as it does today.

### What the server and the admin can see

| Visible | Encrypted |
| --- | --- |
| User names, display names, roles, group names | Entry names, domains, addresses, user names, passwords, notes, 2FA keys and tags |
| Who has access to which directory | Directory names and options |
| Number, approximate size and change times of entries | User settings |
| Sign-ins and the audit log | Private keys |

User and group names must stay readable, or the admin couldn't manage them. The app pads encrypted contents to fixed size steps, so sizes reveal less.

## Technology

| Part | Choice | Reason |
| --- | --- | --- |
| Backend | ASP.NET Core on .NET 10 | Long-term support release. .NET 11 is newer, but not a long-term one |
| Database | PostgreSQL 18 | Open source, one command to install, handles many users at once, supported by Flyway and EF Core |
| Migrations | Flyway 13 (Apache 2.0 edition) | Plain SQL files, the only way the schema changes |
| Data access | EF Core 10 with Npgsql | Entities scaffolded from the database |
| SQL lint | SQLFluff 4.6 | See [SQL style](#sql-style) |
| Client | The existing Tauri 2 app | Encryption and server calls go in its Rust code |

**SQLite was the alternative.** It needs no installation at all, but it allows only one writer at a time, has no separate database users, and has so few data types that EF Core scaffolding gives poor entities. PostgreSQL is the better fit for a shared server and is still a one-command install.

## Installation

**With Docker (recommended for servers):** one command starts everything.

```sh
./server/setup.sh --docker
```

On Windows the command is `./server/setup.ps1 -Docker`. It creates random database passwords and starts the three services of `compose.yaml`: `db` (PostgreSQL), `flyway` (updates the tables, then exits) and `server` (starts after Flyway succeeds). The database port is not opened outside the Docker network. The server port is open only to the same computer, or with `--network` to the local network. With `--domain`, a fourth service, Caddy, accepts connections from the internet and gets the certificate by itself. All connections are encrypted, see [Recognizing the server](#recognizing-the-server).

**Without Docker (Windows, development):**

```powershell
winget install --interactive PostgreSQL.PostgreSQL.18
winget install Microsoft.DotNet.SDK.10
./server/setup.ps1
```

`setup.ps1` creates the database and its users, downloads Flyway if it isn't installed, runs it and stores the connection string outside the repository. `setup.sh` does the same on Linux and macOS.

When there is no admin, the server writes a one-time code to its log on each start. The code is used to create the admin account.

## Encryption

There is no single most secure method, so this combines well-reviewed standard ones. All of it uses existing Rust libraries; no algorithm is written from scratch.

| Purpose | Method |
| --- | --- |
| Entries, directories, settings, wrapped keys | AES-256-GCM-SIV, as in the current file format. It stays safe even if a nonce is accidentally repeated |
| Key from the master password | Argon2id, starting from 256 MiB memory, 3 iterations and 4 lanes (now 16 MiB, 8 iterations and 8 lanes). Tune on real devices |
| Deriving separate keys | HKDF-SHA-512 |
| Sharing keys with users and groups | HPKE (RFC 9180) with X-Wing, which combines X25519 and ML-KEM-768. Data captured today stays protected against future quantum computers. X-Wing is still a draft standard, so its final version must be checked before release |
| Proving who wrote something | Ed25519 signatures |
| Connection | TLS 1.3. The app recognizes a server without a certificate from an authority by its [own key](#recognizing-the-server) |

Rules for the encrypted data:

- Each entry has its own random key, and each save creates a new one.
- Every encrypted value starts with a format version, so methods can be changed later.
- The entry ID, directory ID, key version and revision are authenticated with the content. The server therefore can't swap entries or move them to another directory unnoticed.
- AES-GCM-SIV doesn't guarantee that a ciphertext opens with only one key. A key commitment is stored and checked with each value to close that gap.

### Keys

```mermaid
flowchart TD
    MP[Master password] --> A[Argon2id]
    A --> H[HKDF]
    AK[Account key<br/>stored on the device] --> H
    H --> AUTH[Sign-in key<br/>sent to the server]
    H --> KEK[Wrapping key<br/>stays in the app]
    KEK --> UK[User key]
    RK[Recovery key] --> UK
    UK --> PK[User's private keys]
    PK --> GK[Group private key]
    PK --> DK[Directory key]
    GK --> DK
    DK --> EK[Entry key]
    EK --> E[Entry contents]
```

- **Account key:** a random 256-bit key created on the user's first device. It is needed with the master password when signing in on a new device. If the database is stolen, weak master passwords can't be guessed without it.
- **Sign-in key:** proves the user knows the password. The server stores only a SHA-256 hash of it, and it can't be used to decrypt anything. A slow hash would add nothing, because the key can't be guessed without the random account key, and the app has already run Argon2id on the password.
- **User key:** random. Changing the master password only wraps this key again, so the entries don't need to be encrypted again.
- **Recovery key:** shown once, to be printed or saved. It unlocks the user key if the master password or the account key is lost. A separate sign-in key is derived from it, so recovery works without the password.

The app refuses Argon2id settings below a built-in minimum, so a compromised server can't ask for a weak setting.

### Sharing

1. A user with the `manage` permission adds a user or a group to a shared directory.
2. Their app encrypts the directory key with the recipient's public key and signs it.
3. The recipient's app checks the signature and opens the directory.

A group has its own key pair, and its private key is encrypted separately for each member. Adding a member to a group therefore takes one operation, no matter how many directories the group uses.

**Removing access:** the app creates a new directory key, shares it with those who remain, signs their permissions again and uses it for all later saves. When someone leaves a group, the group also gets a new key pair, and the same is done for every directory the group uses. The remaining entries are encrypted again in the background, by the app of someone who manages the directory. The versions from before that aren't kept a second time. This can't undo what the person has already seen, so the app lists the passwords that should be changed.

**When the admin removes someone:** removing a member of a group, or disabling or deleting a user, ends their access on the server at once, but only a manager's app can change the keys. The server marks the directory or group, and the app of the next manager who synchronizes does it without asking. Until then, new entries are still saved with a key the removed person knows, although the server no longer gives them anything.

**Who is trusted:** the server says who has access, but the app accepts only what the signatures prove.

- Everything starts from the user who created the directory or the group. Permissions and memberships count only if they were signed by the creator or by someone the creator, directly or through others, has made a manager.
- Each new version of a key starts again from the one who made it, who must have been a manager of the version before. The permissions of the earlier versions are kept, as they tell who was allowed to save the older entries.
- A permission for a group is for the members its key had at the time, so the server can't add anyone to it later.
- Permissions and memberships are signed for the exact public keys of the recipient, and each shared key is signed with who created every version of it. So the server can't replace a user, a group or a creator, even on a device that hasn't seen them before.
- The app remembers who created each version, and refuses another history. It also refuses new entries that use an earlier key than the directory had when it was last synchronized, and another entry with the same revision. It remembers this also for a directory that has disappeared.
- A device that sees a directory for the first time has nothing to compare with, so the app shows who created it.

**Fake public keys:** a compromised server could hand out its own public key instead of the recipient's. The app remembers the keys of each user it has seen, and shares nothing with a user whose keys have changed, or aren't the ones a permission was signed for. Someone the user shares with for the first time can't be checked like this, so users can compare a short fingerprint with each other before sharing.

### Recognizing the server

Most servers are expected to be in a local network, where a certificate from a certificate authority usually isn't available. The server therefore creates its own key and a self-signed certificate, also in development. HTTP isn't accepted anywhere.

- **The server code** is the first 150 bits of the SHA-256 hash of the server's public key. The app connects only to a server that proves it has that key. The name and the dates of the certificate don't matter, so it can be renewed without anyone noticing.
- **The first connection needs the code.** It is in the invitations, in the log of the server and in the app of a signed-in user. There is no way to continue without it, as a fake server could take the sign-in key, an invitation or the setup code, and give false public keys for sharing.
- **If the key changes,** the app sends nothing before the user gives the new code. An invitation can't replace a known code.
- **A certificate from a certificate authority** works without a code, if the computer trusts it. Once an address has a code, only the code counts.
- The codes are in `known-servers.json` in the local data of the app. They aren't secret.
- Installing a root certificate of the server on each computer was the alternative. Its key could be used for imitating any website to those computers.

**What is left:** whoever steals the server's key can imitate it until the key is replaced and every user has the new code.

## Users and permissions

| Role | Can do |
| --- | --- |
| `admin` | Invite and disable users, delete those whose signatures aren't in use, assign roles, create groups, view the audit log. Has no password data of its own |
| `manager` | Create groups and shared directories, in addition to everything a member can do |
| `member` | Keep personal directories and use the directories shared with them |

- There is exactly one admin, enforced by the database. To transfer the role, the admin invites the next one, whose account replaces the current admin's when the invitation is accepted.
- User names contain only basic letters, numbers and `._@-`, because many other letters look the same and could be used to pose as someone else. Display names can contain anything.
- The admin account can't hold password data or receive shares. An admin who also needs passwords uses a separate member account.
- When the admin adds someone to a group, the membership shows as *waiting* until a manager of the group approves it. This is never automatic, or the admin could get into any group with an extra account. In a group the admin has created, a manager of the group first takes it into use.
- A group that a directory uses can't be deleted. A deleted group is only hidden, as its signatures may still be needed.

Directory permissions are `read`, `write` and `manage`, for a user or a group. If several apply, the highest one counts. The server checks them on every request, and the app also checks that each entry was signed by someone who may write to the directory.

A lower permission needs a new key, just like removing one. The one who changes the access must still be able to manage the directory afterwards, and leaving a directory oneself isn't possible yet.

Each shared directory should have at least two people with `manage`. If the only one leaves, nobody can add new users to it. The same goes for groups. The app warns about this.

## Database

- Flyway runs as `password_keeper_owner`, which owns the tables. The server uses `password_keeper_app`, which can only read and change rows. For `audit_log` it can only add and read rows.
- Primary keys are UUIDv7. They are created in time order, which keeps indexes efficient.
- Each entry has a revision number. If two people edit the same entry, the second save is refused and the app shows both versions.
- Signed rows refer to the exact key that signed them (`signed_by_key_id`), as a user's keys can change. A user whose signatures are still in use can therefore be disabled, but not deleted.
- Earlier versions of an entry are kept in `entry_revisions`, the latest 20 by default.

| Tables | Contents |
| --- | --- |
| `roles`, `users`, `invitations` | Accounts |
| `user_credentials`, `user_keys`, `sessions` | Sign-in data, public keys, encrypted private keys |
| `user_groups`, `group_members`, `group_memberships`, `group_keys`, `group_key_shares` | Groups, who the server lets in, the signed memberships and the encrypted keys |
| `vault_directories`, `directory_key_versions`, `directory_permissions`, `directory_key_shares` | Directories, who created each key, signed permissions and encrypted directory keys |
| `entries`, `entry_revisions`, `user_settings` | Encrypted data |
| `audit_log` | Who did what and when, never password data |
| `server_secrets` | Random values the server creates for itself |

The tables are created in [`V1__create_schema.sql`](../server/database/migrations/V1__create_schema.sql), and the permissions of the server's database user in [`V2__grant_permissions.sql`](../server/database/migrations/V2__grant_permissions.sql).

### Flyway

- Migrations are in `server/database/migrations`, named `V1__create_schema.sql`, `V2__...` and so on.
- A migration that has been released is never edited. Changes go into a new one.
- Flyway keeps its history table in its own `flyway` schema, so it isn't scaffolded.
- EF Core migrations are not used.

### EF Core scaffolding

After a new migration, `server/scaffold.ps1` or `scaffold.sh` runs:

```sh
dotnet ef dbcontext scaffold "Name=ConnectionStrings:PasswordKeeper" Npgsql.EntityFrameworkCore.PostgreSQL --schema password_keeper --context PasswordKeeperContext --context-dir Context --output-dir Entities --no-onconfiguring --force
```

- Generated files are committed but never edited by hand. Additions go into `partial` class files in another folder, as the scripts delete entities whose table no longer exists.
- CI scaffolds again and fails if the result differs from the committed files.
- EF Core can't scaffold indexes on expressions, such as `lower(user_name)`. The schema avoids them.
- Table names must not produce entity names that clash with .NET types. That is why the table is `vault_directories`: `Directory` clashes with `System.IO.Directory`.

### SQL style

Reserved words and data types are upper case, and indentation is four spaces. `server/database/.sqlfluff`:

```ini
[sqlfluff]
dialect = postgres
templater = raw
max_line_length = 120

[sqlfluff:indentation]
indent_unit = space
tab_space_size = 4
indented_joins = False
indented_on_contents = True

[sqlfluff:layout:type:comma]
line_position = trailing

[sqlfluff:rules:capitalisation.keywords]
capitalisation_policy = upper

[sqlfluff:rules:capitalisation.types]
extended_capitalisation_policy = upper

[sqlfluff:rules:capitalisation.literals]
capitalisation_policy = upper

[sqlfluff:rules:capitalisation.functions]
extended_capitalisation_policy = lower

[sqlfluff:rules:capitalisation.identifiers]
extended_capitalisation_policy = lower
```

`sqlfluff fix` corrects most problems. CI runs `sqlfluff lint` on every migration.

## API

HTTPS and JSON, with encrypted values as Base64. The OpenAPI description is generated from the code.

| Area | Endpoints |
| --- | --- |
| Sign-in | `POST /api/auth/prelogin`, `/login`, `/refresh`, `/logout`; `POST /api/auth/password`, `/recover/open`, `/recover` |
| Setup | `GET /api/setup`, `POST /api/setup/admin`, `POST /api/invitations/open`, `/accept` |
| Own account | `GET /api/me`; `GET` and `PUT /api/me/keys`, `/api/me/settings`; `GET` and `DELETE /api/me/sessions` |
| Admin | `/api/admin/users`, `/api/admin/users/{id}/invitation`, `/api/admin/transfer`, `/api/admin/groups`, `/api/admin/groups/{id}/members/{userId}`, `/api/admin/audit-log` |
| Groups | `POST /api/groups`; `PUT /api/groups/{id}/access` changes the members and the key |
| Directories | `POST /api/directories`; `PUT` and `DELETE /api/directories/{id}`; `GET /api/directories/{id}/deleted`; `PUT /api/directories/{id}/access` changes the permissions and the key; `GET /api/recipients` |
| Entries | `POST /api/entries` saves and deletes up to 100 of each, all or none; `GET /api/entries/{id}/revisions` |
| Synchronizing | `POST /api/sync` returns the directories, the entries that have changed, and who has access if that has changed |

- Access tokens last 15 minutes and refresh tokens 30 days. Both are random values, stored only as hashes, and can be revoked at once. Each refresh replaces both, and using an old refresh token again ends the session.
- Sign-in attempts are limited per address, and per user from each address, so that no one can block another user from signing in. The account key already works as a second factor. A 2FA code can be added later; the table has a place for it.
- `prelogin` returns believable settings for unknown user names too, so it doesn't reveal who has an account.
- Logs never contain request bodies, tokens or keys.

### Synchronizing

- Each directory has a change number that grows with every change to its entries, and each entry has the number of its latest change. The app sends the number it has reached in each directory and gets everything after it, about 2 MB at a time.
- Saving first changes the number of the directory, which locks it until the end. Changes therefore become visible in the order of their numbers, and none can be missed.
- The app creates the IDs of directories and entries, as they are encrypted with the contents.
- Moving an entry saves it with a new ID in the other directory and deletes the old one in the same request, as the directory is encrypted with the contents too. Its earlier versions stay with the deleted entry.
- A deleted entry can be restored for 30 days. After that its contents and earlier versions are erased, but the row stays so that all devices learn about the deletion. A deleted directory can't be restored.
- The largest entry is 1 MiB.
- The app refuses data that is older than what it has already received, including deleted entries that come back. It remembers this from the copy kept for offline use, also after a restart. If the server has been restored from a backup, the user must therefore remove the copy from the device (**Remove the passwords from this device**) and sign in again.
- An entry or directory that doesn't open, for example because the server has changed it, is shown as damaged and doesn't prevent using the others.
- A deletion isn't signed, so a compromised server could delete entries or hide them, but not change or invent them. It could also hide permissions, so that someone seems to have no access although they do.

## Changes to the app

| Now | After |
| --- | --- |
| `load_file` and `save_file` in `src-tauri/src/lib.rs` handle a whole file | New Rust commands sign in, synchronize and save single entries |
| `encryption.rs` encrypts the file | Kept for importing and exporting `.pkd` files. A new Rust module handles the server encryption |
| `src/utilities/app/Files.ts` loads and saves files | Import and export only |
| The file password is kept in `react-secure-storage` | Removed, and what an earlier version has left there is erased. Keys stay in Rust memory and are erased when the view is locked |
| `App.tsx` tracks the open file and unsaved changes | Tracks the signed-in user, and each entry is saved on its own |
| `lockView` hides the data | Also erases the keys, so unlocking needs the master password |
| No content security policy (`"csp": null`) | A strict policy, as shared notes can contain HTML written by others |

- **New views:** sign-in, first-time setup, sharing, groups, admin and conflicts. All texts in English and Finnish.
- The account key is stored in the operating system's credential store. If that isn't possible, it is asked for at each sign-in.
- The user types the end of the recovery key before the account is created, to show that it has been written down.
- Recovering an account changes the recovery key and the account key too, as either may have been lost to someone else.
- An invitation is one text with the address of the server and the token: `https://passwords.example.com/#token`, followed by `.` and the server code if the server has one.
- A new master password must have at least 12 characters.
- The session is kept only in memory. Closing the app signs out, and starting it needs the master password.
- Only TLS 1.3 connections are accepted, also to the same computer, and redirects are not followed.
- Only the Rust code talks to the server, so tokens and keys never reach the web view. Decrypted entries do, as they must be shown.
- **Offline use:** the latest synchronized data is kept on the device in encrypted form and can be read without a connection, but not edited.
  - The copy is one file for each user and server, with the same encrypted contents and keys as on the server. Opening it needs the master password and the account key.
  - It is used when the server doesn't answer at sign-in. Without a connection the server can't refuse anything: a removed user or device can still open the copy it has, and a changed master password applies to it only after the next sign-in with a connection.
- **Vault and files:** a signed-in user sees the vault in the same views as a file. If a file has unsaved changes, the vault waits until it is saved or closed.
- **Sharing:** a user with the role `manager` chooses when creating a folder whether it is shared. It can't be changed later, so that nothing personal is shared by accident. Importing a file never uses a shared folder, and shared folders are marked when choosing where to save.
  - **Items > Sharing** shows who has access and their fingerprints, and **Tools > Groups** the groups. Those who can't change them can still see them, also offline.
  - After removing someone the app lists the entries with a password or a 2FA key they have seen. It doesn't do so when the admin removes someone, as the admin's app can't see the entries.
  - A notice tells the managers of a group when someone waits for them.
- **Editing on two devices:** if an entry has changed on another device, the app asks before saving over it. The other version stays in the earlier versions.

### Moving existing data

The app imports a `.pkd` file after sign-in, on the user's own computer. The file is not changed.

| In the file | On the server |
| --- | --- |
| Category (`parentId` is `-1`) | Personal directory |
| Entry | Entry in that directory, with a new UUID |
| `#NO_CATEGORY#` (id `-1000`) | Personal directory "General" |
| `tags` | Kept in the encrypted entry. The first tag no longer decides the directory |
| `dataOptions` | Encrypted user settings |

`loadFile` already upgrades older file versions, so the import uses it. Before finishing, the app reads everything back from the server, compares it with the file and shows a summary. Entries that are already on the server are skipped, so an interrupted import can be run again. Entries larger than 1 MiB are left out and listed. Exporting to `.pkd` stays available as a personal backup.

## Repository layout

```text
server/
  compose.yaml, Caddyfile, Dockerfile
  setup.ps1, setup.sh, scaffold.ps1, scaffold.sh
  database/
    .sqlfluff, flyway.toml, create_database.psql
    migrations/V1__create_schema.sql, V2__..., V3__...
  src/
    PasswordKeeper.Server/     API, sign-in, permissions
    PasswordKeeper.Data/       Scaffolded entities and partial classes
  tests/
    PasswordKeeper.Server.Tests/
src-tauri/
  crates/vault-crypto/         Encryption, with no user interface or network code
```

## Phases

Each phase ends with something that works and is merged on its own. The file-based version kept working until phase 6.

1. **Encryption library.** `vault-crypto` with keys, entries, sharing and signatures.
   *Done when* fixed test values pass, and changed, swapped or replayed data is rejected.
2. **Database and server base.** Compose file, setup scripts, Flyway, SQLFluff, scaffolding and CI.
   *Done when* a clean computer has a running server after the installation steps above.
3. **Accounts.** Encrypted connections (TLS), first-time setup, invitations, sign-in, sessions, roles, audit log and the admin view. Done in two parts: the server, then the app.
   *Done when* the admin can manage users, and tests show that the admin gets no encrypted data from any endpoint.
4. **Personal data.** Directories, entries, revisions, synchronizing, offline reading and `.pkd` import and export. Done in two parts: the server and `server-client`, then the app.
   *Done when* an imported file matches the original on two devices.
5. **Sharing.** Shared directories, groups, permissions, key changes and fingerprints. Done in two parts: the server and `server-client`, then the app.
   *Done when* a removed user can't open anything saved after the removal.
6. **Release.** Independent security review, backup and restore guide, help pages and removal of the file mode.
   *Done when* the findings of the review are fixed.

## Before the release

- The app is tried on macOS and Linux, including the saved account key, the content security policy and links in notes.
- The help pages in `PasswordKeeper-help` describe the server version. With the release, remove the notice about it not being released (`announcementBar` in `docusaurus.config.js`).
- `README.md` describes the server version. With the release, remove the notice about it not being released at the beginning, and the one in **Install**.
- The version is 1.0.0. Release it as told in [Versions](versioning.md#release).
- The release notes tell those who update from 0.9.2 that they need a server, and that they can stay with 0.9.2 if they don't want one. The app updates itself when the user accepts it, and the new version can't show a file without signing in.

## Not part of the release

- A review by a security expert. It is still needed, but the release relies on the [security review](security-review.md) done by AI.

## Testing

- **Server:** xUnit tests against a real PostgreSQL, created with the Flyway migrations.
- **Permissions:** every endpoint is tested with every role and directory permission, including no access.
- **Encryption:** fixed test values, so that a change can't make existing data unreadable unnoticed.
- **Leaks:** a test saves known texts and then searches the database, the logs and the network traffic for them.
- **App:** the [tests of the app](../tests/app/README.md) use the real app like a user does, with a real server: signing in, importing, exporting, editing, locking, one-time codes, hostile notes, and sharing between two copies of the app. They work only on Windows and are run by hand with `npm run test-app` or the workflow below.

The [server workflow](../.github/workflows/server.yml) lints the SQL, compares the entities with the migrations, runs the tests and tries the Docker installation. The [workflow for the tests of the app](../.github/workflows/app_tests.yml) is started by hand from the Actions tab.

## Risks

| Risk | Handling |
| --- | --- |
| A mistake in the encryption design | Standard methods only, a separate library, a review by AI before the release and one by a security expert still to be done |
| Users losing both their password and recovery key | Setup can't be finished before the recovery key is confirmed |
| The device itself is compromised | Not solvable by the server. Keys are kept in memory only while the view is unlocked |
| A compromised server withholds or returns old data | The app remembers the latest revisions it has seen and warns if they go backwards |
| Losing the database | Scheduled `pg_dump` backups and a [tested restore](../server/BACKUP.md). Backups contain only encrypted password data |
| A restored backup gives removed users their access back | The guide tells to remove them again before anything new is saved |

## Decisions to confirm

The plan assumes the first option in each that is still open.

1. **Database:** PostgreSQL, or SQLite for no installation at all but fewer simultaneous users?
2. **Account key:** required in addition to the master password. *Confirmed when phase 1 started.*
3. **Admin account:** management only. *Confirmed when phase 1 started.*
4. **Offline use:** read only, or also editing? Editing needs merging of changes and is much more work.
5. **File mode:** removed, and `.pkd` files are kept only for import and export. *Done in phase 6.*
6. **.NET version:** 10 (long-term support), or 11?
