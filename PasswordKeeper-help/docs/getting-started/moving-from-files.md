---
sidebar_position: 3
---

# Move your passwords from a file

Version 0.9.2 and older kept the passwords in a `.pkd` file. Now they are on the server, and the file is used only for moving them and for [backups](../using/devices.md#save-a-backup-to-a-file).

1. [Create your account](your-account.md) and sign in.
2. Select **File > Import a file**, choose the file and give its password.
3. The app compares the result with the file, and tells you if something is missing.

![The result of importing a file](../img/import.png)

The categories of the file become folders of your own. The file isn't changed. You can import the same file again, and entries that are already there are skipped.

When you have checked that everything is on the server, you can delete the file or keep it as a backup.

## What is different

| Version 0.9.2 | Now |
| --- | --- |
| You open a file with its password | You sign in with your user name and master password |
| **Save** and **Save as** | Each change is saved at once |
| Categories | Folders, which can also be shared |
| You copy the file to other devices | Sign in on each device |
| A deleted item is lost when you save | [Deleted entries](../using/entries.md#restore-an-old-version-or-a-deleted-entry) can be restored for a while |

If you don't want to use a server, you can stay with [version 0.9.2](https://github.com/VPKSoft/PasswordKeeper/releases/tag/app-v0.9.2). Don't accept the update in that case, as the new version can't show the passwords of a file without signing in. The help of that version is on [GitHub](https://github.com/VPKSoft/PasswordKeeper/tree/app-v0.9.2/PasswordKeeper-help/docs).
