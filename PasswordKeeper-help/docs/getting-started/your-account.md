---
sidebar_position: 2
---

# Your account

You create the account once, and then use it on all of your devices. The app starts with signing in. Later you find everything about your account in **Tools > Server account**.

![Sign in](../img/sign_in.png)

## Create the account

1. Ask the admin of the server for an invitation. It is one line of text, which works once and for 7 days. Paste it as it is, without line breaks.
2. In the sign-in view, select **I have an invitation** and paste it.
3. Choose a master password with at least 12 characters. Several random words are a good choice. Don't use a password you have somewhere else. Click **Continue**.

   ![Creating an account with an invitation](../img/invitation.png)

4. The app shows two keys. Write them down on paper, or print them. Then type the last 8 characters of the recovery key, to show that you have it, and click **Create the account**.

   ![The recovery key and the account key](../img/keys.png)

You are now signed in. Continue by [adding passwords](../using/entries.md) or [importing them from another password manager](other-password-managers.md) or [a file of an earlier version](moving-from-files.md).

If the app says that the invitation is wrong, used or too old, ask the admin for a new one.

## Your keys

| | What it is for | Where to keep it |
| --- | --- | --- |
| **Master password** | Needed each time you sign in or unlock the view | In your memory |
| **Account key** | Needed with the master password when you sign in on a new device. The app remembers it on the device | You can see it on a device where you are signed in, with **Show the account key** |
| **Recovery key** | Opens the account if you lose the master password or the account key | On paper in a safe place. It is not shown again |

**If you lose both the master password and the recovery key, your passwords are lost.**

## Sign in on another device

1. On a device where you are signed in, open **Tools > Server account**. You see the address of the server and the **server code** there. Click **Show the account key** to see the key.
2. [Install the app](installation.md) on the new device, and select **Sign in**.
3. Give the address of the server, your user name and the master password.
4. The app usually asks for the server code, which shows that the server is the right one. Give it, and click **Sign in** again.

   ![The app asks for the server code](../img/server_code.png)

5. Give the account key when the app asks for it.

The app remembers both, so later you need only the master password. If you have no other device, ask the admin for the server code, and take the account key from your paper.

If the app says later that the server is not the same as before, don't continue before the admin has told you that the server has a new code.

The app signs out when you close it. When the view is locked, the keys are erased from the memory, and you need the master password to continue. In version 1.0.0, click the locked view to give it.

![Unlocking the view](../img/unlock.png)

## If you lose a password, a key or a device

- **The master password or the account key:** select **I lost my password or account key** when signing in. You need the recovery key. You get a new master password, account key and recovery key, and your other devices are signed out. Write the new keys down, as the old ones no longer work.
- **A device:** sign out the device in the list at the end of **Tools > Server account**, and change the master password. Without the master password, the copy on the device can't be opened.

## Your account view

![Server account](../img/account.png)

The **key fingerprint** is a number that others can use to check that they share with you and not with someone else. See [Compare fingerprints](../sharing.md#compare-fingerprints).
