---
sidebar_position: 2
---

# Passwords and folders

Each password is in an entry, and each entry is in a folder. Changes are saved to the server at once, so there is no **Save**.

## Add a folder

Select **Items > Add folder** and give a name. With **Shared folder** you can [share](../sharing.md) what is in it. A manager role is needed for that.

## Add an entry

1. Select the folder, and then **Items > Add item**.
2. Choose the type.
3. Fill in what you need. Only the name is worth giving always, as the list shows it.
4. Click **Ok**.

![A new entry](../img/add.png)

- The button with the arrows next to the password generates a new one.
- Use tags to find entries that belong together. They don't affect the folder.
- To add a one-time code, see [One-time codes](one-time-codes.md).
- Select **Use Markdown** to format the notes with [Markdown](https://www.markdownguide.org/basic-syntax/).

## Types

The type decides which fields the entry has. Every type also has a name, tags and notes.

| Type | For |
| --- | --- |
| **Login** | A user name, a password and [one-time codes](one-time-codes.md) |
| **Payment card** | Credit and debit cards |
| **API key** | A key, and a secret if the service gives one |
| **SSH key** | A private key with its passphrase, and the public key |
| **Address** | A postal address, a phone number and an email address |

You can change the type later. What you have filled in stays in the entry, also when the new type doesn't have the same fields.

## Your own fields

You can add fields to any entry. Click **Add field** when you edit it, and give the field a name and a value. The buttons next to the value do this, from left to right:

- **Secret** hides the value like a password.
- **Multi-line** makes room for a longer text.
- **Remove field** removes the field and its value.

![An entry with two added fields](../img/custom_fields.png)

## Hide the empty fields

Clear **Show empty fields** above the selected entry to see only what has been filled in. The app remembers the choice on this device. When you edit an entry, all of its fields are there.

![A card without the empty fields](../img/card_short.png)

## Use a password

Select the entry and click the copy button next to the password. What you copy is cleared from the clipboard after 15 seconds. The button with the eye shows the password for a moment.

## Edit or move an entry

Select the entry and then **Items > Edit**. To move the entry, choose another folder for it. It then gets a new history in that folder.

## Delete

Select an entry or a folder and then **Items > Delete**.

**Deleting a folder also deletes everything in it, and can't be undone.** The app tells how many entries there are.

![Deleting a folder](../img/delete_folder.png)

## Restore an old version or a deleted entry

**Items > Earlier versions** shows how the selected entry was before. The server usually keeps the latest 20 versions. Choose a version and click **Restore**.

![Earlier versions of an entry](../img/history.png)

**Items > Deleted entries** shows the entries that can still be restored, usually for 30 days.

![Deleted entries](../img/deleted.png)
