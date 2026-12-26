---
sidebar_position: 4
---

# Import from another password manager

Importing from other password managers needs version 1.3.0 or later of the app. It was made from the descriptions of the file formats, and hasn't been tried with files exported from the real programs yet. Please [tell us](https://github.com/VPKSoft/PasswordKeeper/issues) if something doesn't come right, but never send your exported file or anything secret from it.

1. Export your passwords from the other password manager to a file. See the table below for the format to choose.
2. Sign in to PasswordKeeper and select **File > Import a file**.
3. Choose the file. The app recognizes by itself which password manager it is from. The file has no password.
4. The app compares the result with the file, and tells you if something could not be imported.
5. Check that everything is there, and delete the file.

:::warning

These files aren't encrypted. Anyone who gets the file can read all of your passwords. Don't send it by email or keep it in a cloud service, and delete it also from the recycle bin.

:::

## Which format to export {#formats}

| Password manager | File |
| --- | --- |
| Bitwarden | `.json`, or `.csv`. Not the encrypted or password-protected `.json` |
| 1Password | `.1pux`, or `.csv` that has only logins and passwords |
| LastPass | `.csv` |
| KeePass 2 | KeePass XML (2.x) |
| KeePassXC | XML, or `.csv` that doesn't have the fields you have added |
| Dashlane | `.zip`, or the `.csv` files in it |
| NordPass | `.csv` |
| Proton Pass | `.zip` without encryption, or `.csv` that doesn't have the fields you have added |
| Chrome, Edge and other browsers based on Chromium | `.csv` |
| Firefox | `.csv` |
| Apple Passwords and Safari | `.csv` |

When there are two formats, the first one has more of your data.

## What is imported {#what-is-imported}

- Logins, one-time codes, notes, payment cards, SSH keys and addresses. What has no field of its own in PasswordKeeper becomes a field that you can [change or remove](../using/entries.md).
- Folders, vaults and categories become folders of your own. A folder inside another one becomes a folder with a name like `Work/Mail`. Entries without a folder come to the folder **General**.
- The browser extension can fill in the logins on their sites. If the address begins with `http://`, the login is filled in only on the encrypted `https://` pages of the site, unless you add the address yourself.
- Passkeys come only in the `.json` file of Bitwarden and the XML file of KeePassXC. Some of them can't be used in PasswordKeeper, and the app tells which entries had one. Create a new passkey on those sites before you stop using the other password manager.

These are left out: attached files, earlier passwords, favorites, and items in the trash.

You can import the same file again, and entries that are already there are skipped. An entry that you have changed or moved after importing isn't recognized, and is added again.
