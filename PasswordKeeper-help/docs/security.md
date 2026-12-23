---
sidebar_position: 6
---

# How your passwords are protected

Your passwords are encrypted on your device before they are sent. The server can't open them, and neither can the admin who takes care of it.

| The server and the admin can see | Only you, and those you share with, can see |
| --- | --- |
| User names, display names and roles | The names and contents of your entries |
| The names of groups and their members | The names of your folders |
| Who can use which shared folder | Your settings for the notes |
| When and how much you have saved, and when you have signed in | |

**Nobody can reset a forgotten master password for you**, not even the admin. That is why you get a [recovery key](getting-started/your-account.md#your-keys) when you create the account.

## Roles

| Role | Can do |
| --- | --- |
| Member | Keep passwords, and use the folders shared with them |
| Manager | Also create shared folders and groups |
| Admin | Invite and disable users and manage the groups. Has no passwords |

If you take care of a server, see [Install the server](admin/install-server.md).

## The encryption

- Your entries, folder names and settings are encrypted with [AES-256-GCM-SIV](https://en.wikipedia.org/wiki/AES-GCM-SIV).
- The key comes from your master password with [Argon2id](https://en.wikipedia.org/wiki/Argon2), which makes guessing slow, together with the random account key. So the master password alone isn't enough, even if someone steals the database.
- Sharing uses a combination of X25519 and ML-KEM-768, so what is captured today should stay safe also from future quantum computers.
- Changes to who can use shared folders and groups are signed, so the server can't add anyone in secret.

The details are in the [plan of the server version](https://github.com/VPKSoft/PasswordKeeper/blob/develop/docs/server-migration-plan.md).

## The connection

The connection to the server is always encrypted. The app also checks that the server is the right one: by a certificate from a certificate authority, or by the server code you get in the invitation or from the admin. If the server changes, the app sends nothing to it before you give a new code.

## What it can't protect from

- **A harmful program on your device** can see what you see while the view is open. Keep the device updated, and lock the view when you leave.
- **Someone you have shared with** can remember or copy the passwords. Change them after [removing someone](sharing.md#remove-someone).
- **Losing your keys:** without the master password and the recovery key, nobody can open your passwords.
