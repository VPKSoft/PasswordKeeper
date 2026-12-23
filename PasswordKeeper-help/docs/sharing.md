---
sidebar_position: 4
---

# Sharing

You share passwords by keeping them in a **shared folder**. Everyone who can use the folder sees what is in it, and changes come to all of them. The folders of your own are never shared.

To share something for the first time:

1. [Create a shared folder](#create-a-shared-folder).
2. [Choose who can use it](#share-the-folder).
3. [Put the passwords in it](#put-passwords-in-the-folder).

The other user needs an account on the same server. If they don't have one, ask the admin to [invite them](admin/users.md#invite-a-user).

## Create a shared folder

You need the role **Manager**. You see your role in **Tools > Server account**, and the admin can change it. The role isn't needed for using folders others have shared with you.

1. Select **Items > Add folder** and give a name.
2. Select **Shared folder**. This can't be changed later.
3. Click **Ok**. The app then asks who can use the folder.

![A new shared folder](./img/new_folder.png)

## Share the folder

1. Select the folder and then **Items > Sharing**, unless the view is already open.
2. Choose a user or a group.
3. If it is a user you haven't shared with before, [compare the fingerprint](#compare-fingerprints).

   ![Comparing the fingerprint](./img/sharing_compare.png)

4. Choose the permission, and click **Add**.

   | Permission | Can do |
   | --- | --- |
   | **Read** | See the entries and copy the passwords |
   | **Change entries** | Also add, change and delete entries |
   | **Manage** | Also rename and delete the folder, and choose who can use it |

5. Click **Save**. Nothing is shared before that.

![Sharing a folder](./img/sharing.png)

The folder appears in the other user's app in about a minute.

You can change a permission later in the same view. If a user has access both directly and through a group, the highest permission counts.

**Let at least two users manage each folder.** If the only one loses their account, nobody can change the access, not even the admin.

## Put passwords in the folder

- **A new entry:** select the shared folder, and then **Items > Add item**.
- **An entry you already have:** select it, and then **Items > Edit**. Choose the shared folder in **Folder**, and click **Ok**. The entry moves there, so it is no longer in your own folder.

![Moving an entry to a shared folder](./img/move_to_shared.png)

Shared folders have *(shared)* after the name in the list, so that you don't share anything by accident. To stop sharing one entry, move it back to a folder of your own, and change its password.

You can't share only one entry of a folder. Create a separate shared folder for those who should see only some of the passwords.

## Use a folder shared with you

A folder with the picture of people is shared. It appears by itself when someone shares it with you, and you use its entries like your own. If you can only read, the app doesn't let you edit or delete them.

![A folder shared by someone else](./img/shared_with_me.png)

**Items > Sharing** shows who else can use the folder. If the folder says *(waiting for access)*, you don't have its key yet. You get it when someone who manages the folder next uses the app.

## Compare fingerprints

The number under each name is the fingerprint of the user's keys. If the server had been broken into, someone could try to give you their own keys instead of the user's. To be sure, call the user and compare the number with the one they see in **Tools > Server account**. Once is enough, as the app remembers the keys.

If the keys of a user change later, the app doesn't share anything with them. Contact the user and the admin.

## Remove someone

1. Select the folder and then **Items > Sharing**.
2. Click **Remove** next to the user or the group, and then **Save**. The folder gets a new key, and they can't open anything that is saved after that.
3. They may still remember or have copied what they have already seen. The app lists those passwords. Change them in the services where they are used.

![The passwords to change](./img/removed.png)

## Groups

With a group you share a folder with several users at once. When someone joins or leaves the group, their access to all of its folders changes. You see your groups in **Tools > Groups**.

![The members of a group](./img/group.png)

### Create a group

You need the role **Manager**.

1. Select **Tools > Groups**, give the name and click **Create the group**.
2. Choose a user and click **Add**. Repeat this for each member.
3. Select **Group manager** for at least one other user. The group managers choose the members.
4. Click **Save**.

Then share folders with the group like with a user.

![A folder shared with a group](./img/sharing_group.png)

### Approve members

The admin can also create groups and add members, but a group manager must approve them. This way the admin can't let anyone in secretly. The app tells you when someone is waiting.

1. Click **Show the groups**, or select **Tools > Groups**.
2. Click **Approve** for those you know. Compare the fingerprints as when sharing.
3. Click **Take into use** if the group is new, or **Save**.

![Members waiting for approval](./img/group_approve.png)

### Remove a member

Click **Remove** and then **Save**. The member loses access to all the folders the group uses, and the app lists the passwords to change.

## Delete a shared folder

Select the folder and then **Items > Delete**. **It is deleted from everyone, with everything in it, and can't be restored.** To keep the passwords, first move the entries to another folder.
