---
sidebar_position: 4
---

import NotReleased from "./_not-released.mdx";

# Sharing

<NotReleased />

You can share passwords by keeping them in a shared folder. Folders of your own are never shared.

## Create a shared folder

You need the role **Manager**. Select **Items > Add folder** and **Shared folder**. This can't be changed later. To share something from a folder of your own, edit the entry and choose the shared folder for it.

![A new shared folder](../img/server_new_folder.png)

## Choose who can use it

Select the folder and then **Items > Sharing**. Choose a user or a group and a permission, click **Add** and then **Save**.

![Sharing a folder](../img/server_sharing.png)

| Permission | Can do |
| --- | --- |
| Read | See the entries and copy the passwords |
| Change entries | Also add, change and delete entries |
| Manage | Also rename and delete the folder, and choose who can use it |

If a user has access both directly and through a group, the highest permission counts.

Let at least two users manage each folder. If the only one loses their account, nobody can change the access, not even the admin.

## Compare fingerprints

The number under each name is the fingerprint of the user's keys. If the server had been broken into, someone could try to give you their own keys instead of the user's. To be sure, call the user and compare the number with the one they see in **Tools > Server account**. Once is enough, as the app remembers the keys.

If the keys of a user change later, the app doesn't share anything with them. Contact the user and the admin.

## Remove someone

Click **Remove** and then **Save**. The folder gets a new key, and the user can't open anything that is saved after that.

They may still remember or have copied what they have already seen. The app lists those passwords. Change them in the services where they are used.

![The passwords to change](../img/server_removed.png)

## Groups

With a group you share a folder with several users at once. You can see your groups in **Tools > Groups**.

- **Create a group:** you need the role **Manager**. Give the name, click **Create the group** and add the members.
- **Group managers** choose the members. Have at least two of them.
- **Remove a member:** they lose access to all the folders the group uses.

### Approve members

The admin can also create groups and add members, but a group manager must approve them. This way the admin can't let anyone in secretly. The app tells you when someone is waiting. Approve only those you know.

![Members waiting for approval](../img/server_group_approve.png)

## A folder is waiting for access

You have access to the folder, but don't have its key yet. You get it when someone who manages the folder next uses the app.
