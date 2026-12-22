---
sidebar_position: 2
---

import NotReleased from "./_not-released.mdx";

# Your account

<NotReleased />

Everything about your account is in **Tools > Server account**.

![Sign in](../img/server_sign_in.png)

## Create the account

1. Ask the admin of the server for an invitation. It is one line of text.
2. Select **Tools > Server account > I have an invitation** and paste it.
3. Choose a master password with at least 12 characters. Several random words are a good choice.

   ![Creating an account with an invitation](../img/server_invitation.png)

4. Write down the two keys the app shows, and type the end of the recovery key to show that you have it.

   ![The recovery key and the account key](../img/server_keys.png)

## Your keys

| | What it is for | Where to keep it |
| --- | --- | --- |
| **Master password** | Needed each time you sign in or unlock the view | In your memory |
| **Account key** | Needed with the master password when you sign in on a new device. The app remembers it on the device | You can see it on a device where you are signed in, with **Show the account key** |
| **Recovery key** | Opens the account if you lose the master password or the account key | On paper in a safe place. It is not shown again |

**If you lose both the master password and the recovery key, your passwords are lost.**

## Sign in on another device

Select **Tools > Server account**, and give the address of the server, your user name and the master password. The first time, the app also asks for the account key.

The app signs out when you close it. When the view is locked, the keys are erased from the memory, and you need the master password to continue. Click the locked view to give it.

![Unlocking the view](../img/server_unlock.png)

## If you lose a password, a key or a device

- **The master password or the account key:** select **I lost my password or account key** when signing in. You need the recovery key. You get a new master password, account key and recovery key, and your other devices are signed out. Write the new keys down, as the old ones no longer work.
- **A device:** sign out the device in the list at the end of **Tools > Server account**, and change the master password. Without the master password, the copy on the device can't be opened.

## Your account view

![Server account](../img/server_account.png)

The **key fingerprint** is a number that others can use to check that they share with you and not with someone else. See [Compare fingerprints](sharing.md#compare-fingerprints).
