---
sidebar_position: 5
---

# Running a server

The admin takes care of the users and groups, but never sees passwords. The admin account can't keep any either, so if you need them, invite yourself with another user name.

## Install the server

You need a computer that is always on, such as a small home server or a rented one. The easiest way is [Docker](https://www.docker.com), which also installs the database.

1. Get the code: `git clone https://github.com/VPKSoft/PasswordKeeper.git`, and go to its `server` folder.
2. Run `./setup.sh --docker` on Linux and macOS, or `./setup.ps1 -Docker` on Windows.
3. To connect from other computers, add one of these to the command:
   - **In your own network:** `--network`, or `-Network` on Windows. The address is the name or the IP address of the computer, such as `https://nas:8443`.
   - **From the internet:** `--domain passwords.example.com`, or `-Domain passwords.example.com` on Windows, with your own address.

The connections are always encrypted. The [installation instructions](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/README.md) also cover installing without Docker.

## Create the admin account

When the server starts for the first time, it writes a setup code to its log. With Docker, see it with `docker compose logs server`. In the sign-in view of the app, select **Set up a new server** and give the code.

The app then asks for the **server code**, which is in the same log. With it the app makes sure that it has connected to your server and not to someone imitating it. A server with an address on the internet doesn't need it.

![Setting up a new server](./img/setup.png)

**Take care of the backups from the beginning,** also of the key of the server. If the key is lost, every user needs a new server code. See [Back up and restore the server](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md).

## Users

![Users](./img/admin_users.png)

- **Invite a user:** click **Invite a user** and give the invitation to the user in a safe way, such as an encrypted message. It works once. If it gets too old, create a new one with **New invitation**.

  ![An invitation](./img/admin_invited.png)

- **Role:** a manager can create shared folders and groups.
- **When someone leaves:** disable the user with the switch in the **Status** column. The server lets them in no more, and the keys of shared folders and groups are changed when someone who manages them next uses the app. Remind the managers to change the passwords the user has seen, as the app can't list them in this case.
- **Delete:** the user's own passwords are lost. A user whose signatures are needed in shared folders or groups can only be disabled.

You can't reset a master password. The user needs the recovery key. If that is lost too, delete or disable the user and invite them again with a new user name.

## Groups

![Groups](./img/admin_groups.png)

You can create groups and add members in the **Groups** tab. They must be approved by a manager of the group, so add at least one user as **Group manager**. The first one takes the group into use.

Removing a member stops their access on the server at once. A group that a shared folder uses can't be deleted.

## Audit log

The **Audit log** tab shows who has done what: sign-ins, changes to users and groups, and changes to who can use shared folders. It shows no names of folders, as the server doesn't know them.

![Audit log](./img/admin_audit.png)

## Give the admin role to someone else

Click **Transfer the admin role** and invite the next admin with a new user name. When the invitation is accepted, your admin account is deleted.
