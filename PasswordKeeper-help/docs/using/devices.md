---
sidebar_position: 5
---

# Several devices and backups

Sign in with the same account on each device. See [Sign in on another device](../getting-started/your-account.md#sign-in-on-another-device).

Changes made on other devices appear in about a minute. Select **File > Get the latest changes** to see them sooner.

## If two devices change the same entry

The app asks whether to save your version as the latest one. The other version stays in **Earlier versions**. If you answer **No**, you can continue editing, and nothing is saved.

![An entry changed on another device](../img/conflict.png)

## Without a connection

The app keeps an encrypted copy on the device. If the server doesn't answer when you sign in, you can read your passwords but not change them. The copy opens with the same master password.

![Reading without a connection](../img/offline.png)

If others use the device, remove the copy with **Tools > Server account > Remove the passwords from this device**. The passwords stay on the server.

## Save a backup to a file

The admin takes care of the backups of the server. You can also save your own: select **File > Export to a file**. The file has everything you can see, also from shared folders. It opens with the password you give it, not with the master password.

To get the passwords back, select **File > Import a file**.

## If the app says that the server returned older data

Ask the admin if the server has been restored from a backup. If it hasn't, don't save anything: someone may be tampering with the server. If it has:

1. Export your passwords with **File > Export to a file**. The app still shows those that were on your device, which can be newer than those on the server.
2. Select **Tools > Server account > Remove the passwords from this device** and sign in again. If you have changed the master password after the backup, use the earlier one. If you have recovered the account after it, you also need the earlier account key.
3. Import the file you exported. Entries from shared folders come to folders of your own. Move the ones that are missing to the shared folder, and delete the rest.
4. Delete the exported file.
