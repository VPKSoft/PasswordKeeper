---
sidebar_position: 3
---

import NotReleased from "./_not-released.mdx";

# Your passwords

<NotReleased />

The app starts with signing in, and then shows your passwords on the server.

![The passwords on the server](../img/server_vault.png)

Each change is saved to the server at once, so there is no **Save**. Changes made on other devices appear in about a minute. Select **File > Get the latest changes** to see them sooner.

## Folders

Entries are in folders instead of categories. Create one with **Items > Add folder**, and choose the folder of an entry when you edit the entry. Tags don't affect the folder.

Deleting a folder also deletes everything in it, and can't be undone.

## One-time codes

If an entry has an OTP / 2FA authentication URL, its current code is shown when you select the entry. The ring shows how many seconds the code is still valid for, and the button next to the code copies it.

![A one-time code](../img/server_otp.png)

To add one, edit the entry and read the QR code with the button next to **OTP / 2FA authentication URL**.

## Move your passwords from a file

Select **File > Import a file**, and give the password of the file. Its categories become folders of your own. The app then compares the result with the file and tells you if something is missing.

![The result of importing a file](../img/server_import.png)

The file isn't changed. You can import the same file again, and entries that are already there are skipped.

## Save a backup to a file

Select **File > Export to a file**. The file has everything you can see, also from shared folders. It opens with the password you give it, not with the master password.

## Restore an old version or a deleted entry

**Items > Earlier versions** shows how the selected entry was before. The server usually keeps the latest 20 versions. Choose a version and click **Restore**.

![Earlier versions of an entry](../img/server_history.png)

**Items > Deleted entries** shows the entries that can still be restored, usually for 30 days.

![Deleted entries](../img/server_deleted.png)

## If two devices change the same entry

The app asks whether to save your version as the latest one. The other version stays in **Earlier versions**. If you answer **No**, you can continue editing, and nothing is saved.

![An entry changed on another device](../img/server_conflict.png)

## Without a connection

The app keeps an encrypted copy on the device. If the server doesn't answer when you sign in, you can read your passwords but not change them. The copy opens with the same master password.

![Reading without a connection](../img/server_offline.png)

If others use the device, remove the copy with **Tools > Server account > Remove the passwords from this device**. The passwords stay on the server.

## If the app says that the server returned older data

Ask the admin if the server has been restored from a backup. If it hasn't, don't save anything: someone may be tampering with the server. If it has:

1. Export your passwords with **File > Export to a file**. The app still shows those that were on your device, which can be newer than those on the server.
2. Select **Tools > Server account > Remove the passwords from this device** and sign in again. If you have changed the master password after the backup, use the earlier one. If you have recovered the account after it, you also need the earlier account key.
3. Import the file you exported. Entries from shared folders come to folders of your own. Move the ones that are missing to the shared folder, and delete the rest.
4. Delete the exported file.
