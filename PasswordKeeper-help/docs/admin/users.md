---
sidebar_position: 2
---

# Add and manage users

Sign in as the admin, and select **Tools > Server account**. The users are in the **Users** tab.

![Users](../img/admin_users.png)

## Invite a user

1. Click **Invite a user**.
2. Give a user name and a display name. The user name can have the letters a–z, numbers and `.` `_` `@` `-`. The others see the display name when they share something.
3. Choose the role. You can change it later.

   | Role | Can do |
   | --- | --- |
   | **Member** | Keep passwords, and use the folders shared with them |
   | **Manager** | Also create shared folders and groups |

   ![Inviting a user](../img/admin_invite.png)

4. Click **Create the invitation**. It is one line of text, which has the address of the server, a secret code and the server code.

   ![An invitation](../img/admin_invited.png)

5. Copy the invitation and give it to the user in a safe way, such as an encrypted message or in person. Whoever has it first can create the account. It is not shown again.
6. Ask the user to [install the app](../getting-started/installation.md) and [create the account](../getting-started/your-account.md#create-the-account). The user chooses the master password, and you never see it.

When the user has created the account, the **Status** changes from *Invited* to *Active*.

The invitation works once and for 7 days. If it gets too old or lost, click **New invitation**. The earlier one then stops working.

:::tip

The invitation has the same address you used when signing in. If it is `https://localhost:8443`, it works only on the server computer. Sign out, and sign in with the address the users can reach.

:::

## Give the user access to passwords

You can't do this, as the admin has no passwords. Someone who manages the shared folder must [share it](../sharing.md#share-the-folder) with the user or with a group. You can prepare it by adding the user to a [group](#groups).

## Change a user

- **Name:** click the pencil next to the display name. The user name can't be changed.
- **Role:** choose another one from the list. A manager who becomes a member keeps the access to the shared folders, but can't create new ones.

## When someone leaves

1. Turn off the switch in the **Status** column. The server lets the user in no more, on any device.
2. The keys of the shared folders and groups are changed when someone who manages them next uses the app. Ask them to do it soon.
3. Remind them also to change the passwords the user has seen in the services where they are used, as the app can't list them in this case.

You can turn the switch on again if the user comes back.

**Delete** removes the account for good, and **the user's own passwords are lost**. A user whose signatures are needed in shared folders or groups can only be disabled.

## If a user can't sign in

| What happened | What to do |
| --- | --- |
| Lost the master password or the account key | The user selects **I lost my password or account key** when signing in, and needs the recovery key |
| Lost also the recovery key | Nobody can open the user's own passwords. Disable or delete the user, and invite them again with a new user name |
| Lost a device | The user signs it out in **Tools > Server account** on another device, and changes the master password. If there is no other device, disable the user until they have a new one |
| The app asks for the server code | Take it from **Tools > Server account**, or from the log of the server |

You can't reset a master password.

## Groups

With a group, a folder can be shared with several users at once. Managers can [create groups](../sharing.md#groups) themselves, but you can also do it for them in the **Groups** tab.

![Groups](../img/admin_groups.png)

1. Give the name of the group and click **Create the group**.
2. Open the group with the button in front of its name.
3. Choose a user, select **Group manager** and click **Add**. The first one must be a group manager. Two are better than one.
4. Add the other members.
5. Ask the group manager to open **Tools > Groups**, approve the members and take the group into use. Until then the group can't be used, as you can't let anyone in to the passwords by yourself.

**Remove** stops the member's access on the server at once. A group that a shared folder uses can't be deleted.

## Audit log

The **Audit log** tab shows who has done what: sign-ins, changes to users and groups, and changes to who can use shared folders. It shows no names of folders, as the server doesn't know them.

![Audit log](../img/admin_audit.png)

## Give the admin role to someone else

There is only one admin.

1. Click **Transfer the admin role**.
2. Give a new user name for the next admin, and your own master password.
3. Give the invitation to the next admin in a safe way. When they accept it, **your admin account is deleted**.

![Transferring the admin role](../img/admin_transfer.png)
