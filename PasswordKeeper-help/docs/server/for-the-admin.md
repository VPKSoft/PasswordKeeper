---
sidebar_position: 5
---

import NotReleased from "./_not-released.mdx";

# For the admin

<NotReleased />

The admin takes care of the users and groups, but never sees passwords. The admin account can't keep any either, so if you need them, invite yourself with another user name.

## Install the server

See the [installation instructions](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/README.md). When the server starts for the first time, it writes a setup code to its log. In the app, select **Tools > Server account > Set up a new server** and give the code.

![Setting up a new server](../img/server_setup.png)

Take care of the backups from the beginning: [Back up and restore the server](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md).

## Users

![Users](../img/server_admin_users.png)

- **Invite a user:** click **Invite a user** and give the invitation to the user in a safe way, such as an encrypted message. It works once. If it gets too old, create a new one with **New invitation**.

  ![An invitation](../img/server_admin_invited.png)

- **Role:** a manager can create shared folders and groups.
- **When someone leaves:** disable the user with the switch in the **Status** column. The server lets them in no more, and the keys of shared folders and groups are changed when someone who manages them next uses the app. Remind the managers to change the passwords the user has seen, as the app can't list them in this case.
- **Delete:** the user's own passwords are lost. A user whose signatures are needed in shared folders or groups can only be disabled.

You can't reset a master password. The user needs the recovery key. If that is lost too, delete or disable the user and invite them again with a new user name.

## Groups

![Groups](../img/server_admin_groups.png)

You can create groups and add members in the **Groups** tab. They must be approved by a manager of the group, so add at least one user as **Group manager**. The first one takes the group into use.

Removing a member stops their access on the server at once. A group that a shared folder uses can't be deleted.

## Audit log

The **Audit log** tab shows who has done what: sign-ins, changes to users and groups, and changes to who can use shared folders. It shows no names of folders, as the server doesn't know them.

![Audit log](../img/server_admin_audit.png)

## Give the admin role to someone else

Click **Transfer the admin role** and invite the next admin with a new user name. When the invitation is accepted, your admin account is deleted.
