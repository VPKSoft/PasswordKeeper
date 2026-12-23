# PasswordKeeper server

The server for sharing passwords between devices and users: ASP.NET Core on .NET 10 with PostgreSQL 18. It has the accounts of the users, stores their encrypted passwords and lets them share those. The design is in the [server migration plan](../docs/server-migration-plan.md).

This page has the technical details. The [help](https://vpksoft.github.io/PasswordKeeper/docs/admin/install-server) has instructions for the admin, step by step and with pictures.

## Install with Docker

```sh
./setup.sh --docker      # Linux and macOS
./setup.ps1 -Docker      # Windows
```

This creates random passwords in `secrets/` and starts PostgreSQL, Flyway and the server. Run it again after an update. Keep `secrets/`: the database can't be opened without its passwords.

Only the same computer can connect to the server, at `https://localhost:8443`. Set `PASSWORD_KEEPER_PORT` to use another port.

### Connections from other computers

All connections use HTTPS with TLS 1.3. The choice is remembered in the file `.env` for the next time; delete the file to allow only the same computer again.

**In a local network:**

```sh
./setup.sh --docker --network      # Linux and macOS
./setup.ps1 -Docker -Network       # Windows
```

The address is the name or the IP address of the computer with the port, such as `https://nas:8443`. No certificate has to be bought or installed, as the app recognizes the server by its [server code](#the-server-code).

**From the internet,** give the address to the script:

```sh
./setup.sh --docker --domain passwords.example.com      # Linux and macOS
./setup.ps1 -Docker -Domain passwords.example.com       # Windows
```

This adds [Caddy](https://caddyserver.com), which gets a certificate from a certificate authority by itself. The address must lead to this computer, and ports 80 and 443 must be open from the internet. The app needs no server code for this address.

## The server code

The server creates its own key and a self-signed certificate at the first start. Such a certificate alone proves nothing, so the app asks for the server code when it connects for the first time. The code is calculated from the server's key.

- **Where it is:** in the log at each start, in the invitations, and in the app in **Tools > Server account**. It isn't secret, but it must come from someone you trust. That is what keeps others from imitating the server.
- **If the app says that the server is not the same as before,** the key has changed, or someone is imitating the server. The app sends nothing before the user gives a new code.
- **The key needs a backup,** as described in [Back up and restore the server](BACKUP.md#the-key-of-the-server). If it is lost, every user needs the new code.
- **If someone else may have got the key,** stop the server, delete `server.key`, start the server and give the new code to every user. Until then the one with the key could imitate the server.

Without Docker, the key is in `%LOCALAPPDATA%\PasswordKeeperServer` on Windows and usually in `~/.local/share/PasswordKeeperServer` on Linux. Change the folder with the setting `ServerKey:Folder`, or the environment variable `ServerKey__Folder`.

## Create the admin account

When there is no admin, the server writes a setup code to its log each time it starts. With Docker, see it with `docker compose logs server`. The code is used once, for creating the admin account. In the app, select **Tools > Server account > Set up a new server**. The app also asks for the [server code](#the-server-code), which is in the same log.

## Install without Docker

On Windows, choose the password of the PostgreSQL superuser when the installer asks for it, and open a new terminal after the installations:

```powershell
winget install --interactive PostgreSQL.PostgreSQL.18
winget install Microsoft.DotNet.SDK.10
./setup.ps1
dotnet run --project src/PasswordKeeper.Server
```

If Windows refuses to run the script, use `powershell -ExecutionPolicy Bypass -File setup.ps1`.

On Linux and macOS, install PostgreSQL 18 and the .NET 10 SDK, and use `./setup.sh`.

The script creates the database and its users, updates the tables and stores the connection string in the .NET user secrets. It downloads Flyway to `.tools/` if it isn't installed. Run it again after getting new migrations, and then restart the server, as the database passwords change every time.

The server is at `https://localhost:8443`. For connections from other computers, start it with `--urls https://*:8443`. To use a certificate from a certificate authority, give it with the [Kestrel settings](https://learn.microsoft.com/aspnet/core/fundamentals/servers/kestrel/endpoints) in `Kestrel:Certificates:Default`, or put an HTTPS proxy in front of the server and set `BehindProxy=true`. With that setting the server trusts the client address it is told, so only the proxy may be able to connect to it. Without encryption, the API answers to nobody, not even to the same computer.

## Backups

Back up the database every day, and before installing a new version: [Back up and restore the server](BACKUP.md).

## Old versions and deleted entries

The server keeps the latest 20 earlier versions of each entry, and the contents of a deleted entry for 30 days. Change these with the settings `VaultHistory:Revisions` and `VaultHistory:DeletedDays` in `appsettings.json`, or with the environment variables `VaultHistory__Revisions` and `VaultHistory__DeletedDays`.

## Check that it works

| Address | Answers `Healthy` when |
| --- | --- |
| `/health/live` | the server is running |
| `/health/ready` | the server can also use the database |

The API description is at `/openapi/v1.json` in development.

## Development

- **Tests:** run `./setup.ps1 -Test` or `./setup.sh --test` once to create a separate test database, then `dotnet test --solution PasswordKeeper.slnx` in this folder. Two of the tests run the Rust client of the app against the server, and are skipped if Rust isn't installed.
- **New endpoints:** need signing in unless they say otherwise. Add each one to the list in `AccessTests.cs` with who may use it; the tests then try it with every role.
- **Changing the tables:** add a new file to `database/migrations`. Never edit a migration that has been released. A new table also needs its permissions for `password_keeper_app`. Then run the setup and scaffold scripts before using the new tables in code, as scaffolding needs a server that builds.
- **Entities:** `scaffold.ps1` or `scaffold.sh` generates everything in `src/PasswordKeeper.Data/Context` and `Entities`, and deletes other files in `Entities`. Put additions in `partial` classes in another folder.
- **SQL style:** `sqlfluff lint migrations` and `sqlfluff fix migrations` in `database/`. Install it with `pip install sqlfluff==4.6.1`.

### Database users

| User | Can do |
| --- | --- |
| `password_keeper_owner` | Owns the tables. Used only by Flyway |
| `password_keeper_app` | Used by the server. Reads and changes rows, but can't change the tables, the roles, or existing audit events |
