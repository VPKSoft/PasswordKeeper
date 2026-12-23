---
sidebar_position: 3
---

# Backups and updates

Run the commands in the `server` folder of the server computer.

## Backups

**Without backups, all passwords can be lost if the computer breaks.** Back up the database every day, and keep copies on another computer. A backup can't open any passwords, but keep it private, as it shows the names of the users and who shares with whom.

```sh
docker compose exec -T db pg_dump -U postgres --format=custom --file=/tmp/password-keeper.dump password_keeper
docker compose cp db:/tmp/password-keeper.dump password-keeper.dump
docker compose exec -T db rm /tmp/password-keeper.dump
```

[Back up and restore the server](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md) has a script for doing it every day, and tells how to check and restore a backup. Read also what the users must do after restoring.

The key of the server needs [a backup of its own](install-server.md#5-take-a-backup-of-the-key), once.

## Update the server

The app and the server have the same version, and those with the same first number work together. Update the server first, and then the apps.

1. Take a backup.
2. Read the [release notes](https://github.com/VPKSoft/PasswordKeeper/releases) of the new version.
3. Get the new version and start it. Replace `X.Y.Z` with its number:

   ```sh
   git fetch --tags
   git checkout app-vX.Y.Z
   ./setup.sh --docker
   ```

   On Windows, the last command is `powershell -ExecutionPolicy Bypass -File setup.ps1 -Docker`.

The passwords, the users and the option for connections stay.

## Check that the server works

Open the address of the server with `/health/ready` at the end, such as `https://nas:8443/health/ready`. It shows `Healthy` when the server and the database work. The browser warns about the certificate if the server has no address on the internet. The app doesn't need the browser to trust it, as it uses the server code.

## Stop and start

```sh
docker compose stop
docker compose start
```

The users can read their passwords while the server is stopped, but not change them. See [Without a connection](../using/devices.md#without-a-connection).

Don't use `docker compose down --volumes`. It deletes the database and the key of the server.

## Change who can connect

Run the setup script again with another option of [Choose who can connect](install-server.md#1-choose-who-can-connect). To allow only the same computer again, delete the file `.env` first.

If the address changes, every user must give the new one when signing in. The app then also asks for the server code and the account key, as it knows the server by its address.

## Move the server to another computer

1. Stop the server with `docker compose stop server`, and then take a new backup of the database. The database must still be running.
2. Install the server on the new computer.
3. Restore the database and the key as told in [Restore](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md#restore).

If the address stays the same, the users notice nothing.
