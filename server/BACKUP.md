# Back up and restore the server

Everything the server needs is in one PostgreSQL database, `password_keeper`. Back it up at least once a day, and try restoring it now and then.

- **A backup can't open any passwords.** They are encrypted with keys that only the users have. Users still need their own master password and account key, or the recovery key, after restoring.
- **Keep it private anyway.** It shows the names of the users and groups, who shares with whom, and the audit log.
- **Store copies on another computer,** and delete old ones. Deleted users and entries stay in the backups made before that.
- `secrets/` and the connection string don't need a backup. A new installation creates new ones.

Run the commands in this folder. The server can be running while the backup is made.

## Back up

### With Docker

```sh
docker compose exec -T db pg_dump -U postgres --format=custom --file=/tmp/password-keeper.dump password_keeper
docker compose cp db:/tmp/password-keeper.dump password-keeper.dump
docker compose exec -T db rm /tmp/password-keeper.dump
```

Don't redirect the output of `pg_dump` with `>` in Windows PowerShell, as it breaks the file.

### Without Docker

On Windows, the programs are in `C:\Program Files\PostgreSQL\18\bin`:

```powershell
& "$env:ProgramFiles\PostgreSQL\18\bin\pg_dump.exe" -h localhost -U postgres --format=custom --file=password-keeper.dump password_keeper
```

On Linux:

```sh
sudo -u postgres pg_dump --format=custom password_keeper > password-keeper.dump
```

### Every day

Put the commands in a script that adds the date to the name of the file, and run it with `cron` or the Windows Task Scheduler. The script must stop at the first error and tell you about it. For example, `backup.sh` for Docker:

```sh
#!/bin/sh
set -eu
umask 077
cd /path/to/PasswordKeeper/server
file="/path/to/backups/password-keeper-$(date +%F).dump"
docker compose exec -T db pg_dump -U postgres --format=custom password_keeper > "$file.part"
mv "$file.part" "$file"
find /path/to/backups -name 'password-keeper-*.dump' -mtime +30 -delete
```

Without Docker, the task can't answer when PostgreSQL asks for a password. Put it in the [password file](https://www.postgresql.org/docs/18/libpq-pgpass.html) of the user who runs the task.

## Check a backup

Restore it to a separate database, which doesn't affect the server:

```sh
docker compose cp password-keeper.dump db:/tmp/password-keeper.dump
docker compose exec -T db createdb -U postgres password_keeper_check
docker compose exec -T db pg_restore -U postgres --exit-on-error --dbname=password_keeper_check /tmp/password-keeper.dump
docker compose exec -T db psql -U postgres -d password_keeper_check -c "SELECT count(*), max(updated_at) FROM password_keeper.entries"
docker compose exec -T db dropdb -U postgres password_keeper_check
docker compose exec -T db rm /tmp/password-keeper.dump
```

The backup is good if there are no errors, and the number of entries and the latest change look right.

## Restore

> **This replaces everything on the server.** If the current database still opens, back it up first under another name. It may have changes and audit events that the older backup doesn't.

1. Install the server as described in the [README](README.md), unless it is already there. Its version must be the same as when the backup was made, or newer.
2. Stop the server, so that nobody uses it before you have done [what comes after restoring](#after-restoring).
3. Restore the database.

   With Docker:

   ```sh
   docker compose stop server
   docker compose cp password-keeper.dump db:/tmp/password-keeper.dump
   docker compose exec -T db pg_restore -U postgres --clean --if-exists --create --exit-on-error --dbname=postgres /tmp/password-keeper.dump
   docker compose exec -T db rm /tmp/password-keeper.dump
   ```

   Without Docker on Windows:

   ```powershell
   & "$env:ProgramFiles\PostgreSQL\18\bin\pg_restore.exe" -h localhost -U postgres --clean --if-exists --create --exit-on-error --dbname=postgres password-keeper.dump
   ```

   Without Docker on Linux:

   ```sh
   sudo -u postgres pg_restore --clean --if-exists --create --exit-on-error --dbname=postgres < password-keeper.dump
   ```

   If it says that the database is being used by others, something is still connected to it, such as the server.

4. Run the setup script again, with the same options as when installing. It updates the tables if the server is newer than the backup. With Docker it also starts the server; otherwise start it yourself.
5. Check that `/health/ready` answers `Healthy`.

On a new computer with a `.internal` or `.home.arpa` address, the server also has a new root certificate. Each computer must be set to trust it, as described in the [README](README.md#connections-from-other-computers).

## After restoring

The server is now as it was when the backup was made. Everything after that is gone, also from the audit log.

### Remove access again

**Those who were removed after the backup have their access back**, and can also open what is saved from now on. Do this before anyone saves new passwords:

- **Admin:** disable or delete the same users again, and remove the same members from the groups.
- **Those who manage shared folders or groups:** remove the same users and groups in **Items > Sharing** and **Tools > Groups**.

### Invite new users again

Users who joined after the backup no longer exist. Invite them again.

### Tell the users

Send this to every user, also to those who see no error:

1. Sign in. If you have changed the master password or recovered the account after the backup, use the earlier password and account key.
2. If the app says that the server returned older data, it still shows the newer passwords that were on your device. Save them with **File > Export to a file**.
3. Select **Tools > Server account > Remove the passwords from this device**. Do this on every device.
4. Sign in again. If you exported a file, import it with **File > Import a file**. Entries from shared folders come to personal folders with the same names. Move the ones that are missing to the shared folder, and delete the rest and the file.

The app refuses older data, because it could also mean that someone is tampering with the server. That is why each device must forget what it has seen.
