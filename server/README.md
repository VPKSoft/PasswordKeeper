# PasswordKeeper server

The server for sharing passwords between devices and users: ASP.NET Core on .NET 10 with PostgreSQL 18. It is being built in the phases of the [server migration plan](../docs/server-migration-plan.md). **It has no accounts or password data yet, and the app doesn't use it.**

## Install with Docker

```sh
./setup.sh --docker      # Linux and macOS
./setup.ps1 -Docker      # Windows
```

This creates random passwords in `secrets/` and starts PostgreSQL, Flyway and the server. Run it again after an update. Keep `secrets/`: the database can't be opened without its passwords.

Only the same computer can connect to the server, at `http://localhost:8080`, because the connection isn't encrypted yet. Set `PASSWORD_KEEPER_PORT` to use another port.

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

## Check that it works

| Address | Answers `Healthy` when |
| --- | --- |
| `/health/live` | the server is running |
| `/health/ready` | the server can also use the database |

The API description is at `/openapi/v1.json` in development.

## Development

- **Tests:** run `./setup.ps1 -Test` or `./setup.sh --test` once to create a separate test database, then `dotnet test --solution PasswordKeeper.slnx` in this folder.
- **Changing the tables:** add a new file to `database/migrations`. Never edit a migration that has been released. A new table also needs its permissions for `password_keeper_app`. Then run the setup and scaffold scripts.
- **Entities:** `scaffold.ps1` or `scaffold.sh` generates everything in `src/PasswordKeeper.Data/Context` and `Entities`, and deletes other files in `Entities`. Put additions in `partial` classes in another folder.
- **SQL style:** `sqlfluff lint migrations` and `sqlfluff fix migrations` in `database/`. Install it with `pip install sqlfluff==4.6.1`.

### Database users

| User | Can do |
| --- | --- |
| `password_keeper_owner` | Owns the tables. Used only by Flyway |
| `password_keeper_app` | Used by the server. Reads and changes rows, but can't change the tables, the roles, or existing audit events |
