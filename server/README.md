# PasswordKeeper server

The server for sharing passwords between devices and users: ASP.NET Core on .NET 10 with PostgreSQL 18. It is being built in the phases of the [server migration plan](../docs/server-migration-plan.md). **It has accounts, stores the encrypted passwords of each user and can share them.** Sign in to it from the app in **Tools > Server account**.

## Install with Docker

```sh
./setup.sh --docker      # Linux and macOS
./setup.ps1 -Docker      # Windows
```

This creates random passwords in `secrets/` and starts PostgreSQL, Flyway and the server. Run it again after an update. Keep `secrets/`: the database can't be opened without its passwords.

Only the same computer can connect to the server, at `http://localhost:8080`. Set `PASSWORD_KEEPER_PORT` to use another port.

### Connections from other computers

Give the address of the server to the script. It is remembered for the next time.

```sh
./setup.sh --docker --domain passwords.example.com      # Linux and macOS
./setup.ps1 -Docker -Domain passwords.example.com       # Windows
```

This adds [Caddy](https://caddyserver.com), which accepts only TLS 1.3 connections and gets the certificate by itself. The address must lead to this computer, and ports 80 and 443 must be open from the internet.

In a local network, use a name that ends with `.internal` or `.home.arpa`. Caddy then creates its own certificate, and each computer must be set to trust its root certificate:

```sh
docker compose cp https:/data/caddy/pki/authorities/local/root.crt .
```

## Create the admin account

When there is no admin, the server writes a setup code to its log each time it starts. With Docker, see it with `docker compose logs server`. The code is used once, for creating the admin account. In the app, select **Tools > Server account > Set up a new server**.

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

For connections from other computers, give a certificate to the server with the [Kestrel settings](https://learn.microsoft.com/aspnet/core/fundamentals/servers/kestrel/endpoints), or put an HTTPS proxy in front of it and set `BehindProxy=true`. With that setting the server trusts the client address it is told, so only the proxy may be able to connect to it. Without encryption, the API answers only to `localhost`.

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
