# Server migration plan

Status: **phase 1, the encryption library, is implemented** in [`src-tauri/crates/vault-crypto`](../src-tauri/crates/vault-crypto/README.md). The app doesn't use it yet. The choices still open are in [Decisions to confirm](#decisions-to-confirm).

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
docker compose up -d
```

`compose.yaml` contains three services: `db` (PostgreSQL), `flyway` (updates the tables, then exits) and `server` (starts after Flyway succeeds). A setup script creates random database passwords first. The database port is not opened outside the Docker network.

**Without Docker (Windows, development):**

```powershell
winget install PostgreSQL.PostgreSQL.18
./server/setup.ps1
```

`setup.ps1` creates the database and its users, runs Flyway and stores the connection string outside the repository. `setup.sh` does the same on Linux and macOS.

On first start, the server writes a one-time code to its log. The code is used to create the admin account.

## Encryption

There is no single most secure method, so this combines well-reviewed standard ones. All of it uses existing Rust libraries; no algorithm is written from scratch.

| Purpose | Method |
| --- | --- |
| Entries, directories, settings, wrapped keys | AES-256-GCM-SIV, as in the current file format. It stays safe even if a nonce is accidentally repeated |
| Key from the master password | Argon2id, starting from 256 MiB memory, 3 iterations and 4 lanes (now 16 MiB, 8 iterations and 8 lanes). Tune on real devices |
| Deriving separate keys | HKDF-SHA-512 |
| Sharing keys with users and groups | HPKE (RFC 9180) with X-Wing, which combines X25519 and ML-KEM-768. Data captured today stays protected against future quantum computers. X-Wing is still a draft standard, so its final version must be checked before release |
| Proving who wrote something | Ed25519 signatures |
| Connection | TLS 1.3 |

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
- **Sign-in key:** proves the user knows the password. The server stores only an Argon2id hash of it, and it can't be used to decrypt anything.
- **User key:** random. Changing the master password only wraps this key again, so the entries don't need to be encrypted again.
- **Recovery key:** shown once, to be printed or saved. It unlocks the user key if the master password or the account key is lost. A separate sign-in key is derived from it, so recovery works without the password.

The app refuses Argon2id settings below a built-in minimum, so a compromised server can't ask for a weak setting.

### Sharing

1. A user with the `manage` permission adds a user or a group to a shared directory.
2. Their app encrypts the directory key with the recipient's public key and signs it.
3. The recipient's app checks the signature and opens the directory.

A group has its own key pair, and its private key is encrypted separately for each member. Adding a member to a group therefore takes one operation, no matter how many directories the group uses.

**Removing access:** the app creates a new directory key, shares it with those who remain, signs their permissions again and uses it for all later saves. When someone leaves a group, the group also gets a new key pair, and the same is done for every directory the group uses. The remaining entries are encrypted again in the background. This can't undo what the person has already seen, so the app lists the passwords that should be changed.

**Fake public keys:** a compromised server could hand out its own public key instead of the recipient's. The app remembers each key it has seen and warns if one changes. Users can also compare a short fingerprint with each other before sharing.

## Users and permissions

| Role | Can do |
| --- | --- |
| `admin` | Invite and disable users, delete those whose signatures aren't in use, assign roles, create groups, view the audit log. Has no password data of its own |
| `manager` | Create groups and shared directories, in addition to everything a member can do |
| `member` | Keep personal directories and use the directories shared with them |

- There is exactly one admin, enforced by the database. The role can be transferred.
- The admin account can't hold password data or receive shares. An admin who also needs passwords uses a separate member account.
- When the admin adds someone to a group, the membership shows as *waiting* until a group manager's app has shared the group key.

Directory permissions are `read`, `write` and `manage`, for a user or a group. If several apply, the highest one counts. The server checks them on every request, and the app also checks that each entry was signed by someone who may write to the directory.

Each shared directory should have at least two people with `manage`. If the only one leaves, nobody can add new users to it. The app warns about this.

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
| `user_groups`, `group_members`, `group_keys`, `group_key_shares` | Groups and their encrypted keys |
| `vault_directories`, `directory_permissions`, `directory_key_shares` | Directories, permissions and encrypted directory keys |
| `entries`, `entry_revisions`, `user_settings` | Encrypted data |
| `audit_log` | Who did what and when, never password data |

The full draft is in the [appendix](#appendix-draft-of-the-first-migration).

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

- Generated files are committed but never edited by hand. Additions go into separate `partial` class files.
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
| Sign-in | `POST /api/auth/prelogin`, `/login`, `/refresh`, `/logout`; `POST /api/auth/password`, `/recover` |
| Setup | `POST /api/setup/admin`, `POST /api/invitations/accept` |
| Own account | `GET` and `PUT /api/me/keys`, `/api/me/settings`; `GET` and `DELETE /api/me/sessions` |
| Admin | `/api/admin/users`, `/api/admin/groups`, `/api/admin/audit-log` |
| Groups | `/api/groups/{id}/members`, `/api/groups/{id}/keys` |
| Directories | `/api/directories`, `/api/directories/{id}/permissions`, `/api/directories/{id}/keys` |
| Entries | `/api/directories/{id}/entries`, `/api/entries/{id}`, `/api/entries/{id}/revisions` |
| Synchronizing | `GET /api/sync?since=...` returns only what has changed |

- Access tokens last 15 minutes and refresh tokens 30 days. Both are random values, stored only as hashes, and can be revoked at once.
- Sign-in attempts are limited per user and per address, and can also require a 2FA code.
- `prelogin` returns believable settings for unknown user names too, so it doesn't reveal who has an account.
- Logs never contain request bodies, tokens or keys.

## Changes to the app

| Now | After |
| --- | --- |
| `load_file` and `save_file` in `src-tauri/src/lib.rs` handle a whole file | New Rust commands sign in, synchronize and save single entries |
| `encryption.rs` encrypts the file | Kept for importing and exporting `.pkd` files. A new Rust module handles the server encryption |
| `src/utilities/app/Files.ts` loads and saves files | Import and export only |
| The file password is kept in `react-secure-storage` | Removed. Keys stay in Rust memory and are erased when the view is locked |
| `App.tsx` tracks the open file and unsaved changes | Tracks the signed-in user, and each entry is saved on its own |
| `lockView` hides the data | Also erases the keys, so unlocking needs the master password |
| No content security policy (`"csp": null`) | A strict policy, as shared notes can contain HTML written by others |

- **New views:** sign-in, first-time setup, sharing, groups, admin and conflicts. All texts in English and Finnish.
- The account key is stored in the operating system's credential store.
- Only the Rust code talks to the server, so tokens and keys never reach the web view. Decrypted entries do, as they must be shown.
- **Offline use:** the latest synchronized data is kept on the device in encrypted form and can be read without a connection, but not edited.

### Moving existing data

The app imports a `.pkd` file after sign-in, on the user's own computer. The file is not changed.

| In the file | On the server |
| --- | --- |
| Category (`parentId` is `-1`) | Personal directory |
| Entry | Entry in that directory, with a new UUID |
| `#NO_CATEGORY#` (id `-1000`) | Personal directory "General" |
| `tags` | Kept in the encrypted entry. The first tag no longer decides the directory |
| `dataOptions` | Encrypted user settings |

`loadFile` already upgrades older file versions, so the import uses it. Before finishing, the app reads everything back from the server, compares it with the file and shows a summary. Exporting to `.pkd` stays available as a personal backup.

## Repository layout

```text
server/
  compose.yaml
  setup.ps1, setup.sh, scaffold.ps1, scaffold.sh
  database/
    .sqlfluff
    migrations/V1__create_schema.sql
  src/
    PasswordKeeper.Server/     API, sign-in, permissions
    PasswordKeeper.Data/       Scaffolded entities and partial classes
  tests/
    PasswordKeeper.Server.Tests/
src-tauri/
  crates/vault-crypto/         Encryption, with no user interface or network code
```

## Phases

Each phase ends with something that works and is merged on its own. The current file-based version keeps working until phase 6.

1. **Encryption library.** `vault-crypto` with keys, entries, sharing and signatures.
   *Done when* fixed test values pass, and changed, swapped or replayed data is rejected.
2. **Database and server base.** Compose file, setup scripts, Flyway, SQLFluff, scaffolding and CI.
   *Done when* a clean computer has a running server after the installation steps above.
3. **Accounts.** First-time setup, invitations, sign-in, sessions, roles, audit log and the admin view.
   *Done when* the admin can manage users, and tests show that the admin gets no encrypted data from any endpoint.
4. **Personal data.** Directories, entries, revisions, synchronizing, offline reading and `.pkd` import and export.
   *Done when* an imported file matches the original on two devices.
5. **Sharing.** Shared directories, groups, permissions, key changes and fingerprints.
   *Done when* a removed user can't open anything saved after the removal.
6. **Release.** Independent security review, backup and restore guide, help pages and removal of the file mode.
   *Done when* the findings of the review are fixed.

## Testing

- **Server:** xUnit tests against a real PostgreSQL, created with the Flyway migrations.
- **Permissions:** every endpoint is tested with every role and directory permission, including no access.
- **Encryption:** fixed test values, so that a change can't make existing data unreadable unnoticed.
- **Leaks:** a test saves known texts and then searches the database, the logs and the network traffic for them.
- **App:** the existing WebdriverIO tests, extended to sign-in and sharing.

GitHub Actions is currently turned off for this repository. It must be turned on before phase 2, or none of the CI checks above will run.

## Risks

| Risk | Handling |
| --- | --- |
| A mistake in the encryption design | Standard methods only, a separate library and an independent review before release |
| Users losing both their password and recovery key | Setup can't be finished before the recovery key is confirmed |
| The device itself is compromised | Not solvable by the server. Keys are kept in memory only while the view is unlocked |
| A compromised server withholds or returns old data | The app remembers the latest revisions it has seen and warns if they go backwards |
| Losing the database | Scheduled `pg_dump` backups and a tested restore. Backups contain only encrypted password data |

## Decisions to confirm

The plan assumes the first option in each that is still open.

1. **Database:** PostgreSQL, or SQLite for no installation at all but fewer simultaneous users?
2. **Account key:** required in addition to the master password. *Confirmed when phase 1 started.*
3. **Admin account:** management only. *Confirmed when phase 1 started.*
4. **Offline use:** read only, or also editing? Editing needs merging of changes and is much more work.
5. **File mode:** removed in phase 6 and kept only for import and export, or kept as an alternative to the server?
6. **.NET version:** 10 (long-term support), or 11?

## Appendix: draft of the first migration

This draft was run on a PostgreSQL 19 engine (PGlite) and passes the SQLFluff rules above. Scaffolding it with EF Core 10 gives 17 entities that compile. It hasn't been run with Flyway or on PostgreSQL 18 yet. Database users and their permissions will be added in phase 2.

```sql
CREATE SCHEMA IF NOT EXISTS password_keeper;

SET search_path TO password_keeper;

CREATE TABLE roles (
    id SMALLINT PRIMARY KEY,
    role_name TEXT NOT NULL UNIQUE
);

INSERT INTO roles (id, role_name)
VALUES
    (1, 'admin'),
    (2, 'manager'),
    (3, 'member');

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    -- Always lower case, so that names differing only by case can't both exist
    user_name TEXT NOT NULL UNIQUE CHECK (user_name = lower(user_name)),
    display_name TEXT NOT NULL,
    role_id SMALLINT NOT NULL REFERENCES roles (id),
    status TEXT NOT NULL DEFAULT 'invited' CHECK (status IN ('invited', 'active', 'disabled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Allows only one admin
CREATE UNIQUE INDEX ux_users_single_admin ON users (role_id) WHERE role_id = 1;

CREATE TABLE user_credentials (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    kdf_salt BYTEA NOT NULL,
    kdf_memory_kib INTEGER NOT NULL,
    kdf_iterations INTEGER NOT NULL,
    kdf_parallelism INTEGER NOT NULL,
    auth_key_hash TEXT NOT NULL,
    -- The admin has no vault, so no user key either
    wrapped_user_key BYTEA,
    recovery_wrapped_user_key BYTEA,
    recovery_auth_key_hash TEXT,
    totp_secret_protected BYTEA,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE user_keys (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    kem_public_key BYTEA NOT NULL,
    signing_public_key BYTEA NOT NULL,
    wrapped_private_keys BYTEA NOT NULL,
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, key_version)
);

CREATE TABLE user_groups (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    group_name TEXT NOT NULL UNIQUE,
    current_key_version INTEGER NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE group_members (
    group_id UUID NOT NULL REFERENCES user_groups (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    is_manager BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);

CREATE TABLE group_keys (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    group_id UUID NOT NULL REFERENCES user_groups (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    kem_public_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (group_id, key_version)
);

-- The private key of a group, wrapped separately for each member
CREATE TABLE group_key_shares (
    group_key_id UUID NOT NULL REFERENCES group_keys (id) ON DELETE CASCADE,
    user_key_id UUID NOT NULL REFERENCES user_keys (id) ON DELETE CASCADE,
    wrapped_private_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    PRIMARY KEY (group_key_id, user_key_id)
);

CREATE TABLE vault_directories (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    -- Set for a personal directory, NULL for a shared one
    owner_user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    current_key_version INTEGER NOT NULL DEFAULT 1,
    encrypted_properties BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX ix_vault_directories_owner_user_id ON vault_directories (owner_user_id);

CREATE TABLE directory_permissions (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    group_id UUID REFERENCES user_groups (id) ON DELETE CASCADE,
    directory_key_version INTEGER NOT NULL,
    permission TEXT NOT NULL CHECK (permission IN ('read', 'write', 'manage')),
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(user_id, group_id) = 1),
    UNIQUE NULLS NOT DISTINCT (directory_id, user_id, group_id)
);

-- The key of a directory, wrapped separately for each user or group
CREATE TABLE directory_key_shares (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    user_key_id UUID REFERENCES user_keys (id) ON DELETE CASCADE,
    group_key_id UUID REFERENCES group_keys (id) ON DELETE CASCADE,
    wrapped_directory_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    CHECK (num_nonnulls(user_key_id, group_key_id) = 1),
    UNIQUE NULLS NOT DISTINCT (directory_id, key_version, user_key_id, group_key_id)
);

CREATE TABLE entries (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    directory_key_version INTEGER NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    wrapped_entry_key BYTEA NOT NULL,
    encrypted_content BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX ix_entries_directory_id ON entries (directory_id, updated_at);

CREATE TABLE entry_revisions (
    entry_id UUID NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    directory_key_version INTEGER NOT NULL,
    wrapped_entry_key BYTEA NOT NULL,
    encrypted_content BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (entry_id, revision)
);

CREATE TABLE user_settings (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    encrypted_settings BYTEA NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE invitations (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ
);

CREATE TABLE sessions (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    access_token_hash BYTEA NOT NULL UNIQUE,
    refresh_token_hash BYTEA NOT NULL UNIQUE,
    device_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    access_expires_at TIMESTAMPTZ NOT NULL,
    refresh_expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX ix_sessions_user_id ON sessions (user_id);

CREATE TABLE audit_log (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_user_id UUID,
    event_type TEXT NOT NULL,
    target_type TEXT,
    target_id UUID,
    details JSONB NOT NULL DEFAULT '{}'
);
```
