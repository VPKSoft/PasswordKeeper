---
sidebar_position: 7
---

# Privacy policy of the browser extension

*The extension isn't in the stores of the browsers yet.*

The PasswordKeeper browser extension fills in the logins you have saved in the PasswordKeeper app. This tells what it does with your data.

**Nothing is sent to the makers of PasswordKeeper or to anyone else.** The extension has no analytics and no advertising, and it doesn't connect to the Internet. It talks only to the PasswordKeeper app on the same computer.

| Data | When it is used | Where it goes |
| --- | --- | --- |
| The address of the site you have open, without the page | When you open the extension | To the app, which finds the logins of the site |
| The names and user names of the logins of that site | When you open the extension | Shown in the extension |
| The user name and password, or the one-time code | When you choose a login | From the app to the page you have open |
| The user name and password you have typed | When you choose to save them | From the page to the app |
| What the page asks for when it creates or uses a passkey: your user name and identifier on the site, and a random value | When you use the passkey button of the page after opening the extension | From the page to the app |
| The public key of a new passkey, or an answer signed with a passkey | When you save the passkey in the app, or choose it for signing in | From the app to the page you have open. The private key stays in the app |
| A key that the app recognizes the browser by | Created when you connect the browser | Kept in the browser. It opens nothing without the app |

The extension saves only the key. The rest is forgotten when the extension closes, which happens when you click elsewhere. The key is deleted when you remove the extension.

The extension can read a page only after you have opened the extension on it. In Chrome and Edge this lasts while you stay on the same site, and the extension uses it only to make the passkey buttons of the next pages work.

*Passkeys come in version 1.2.0, which hasn't been released yet.*

The app saves your logins, encrypted, on the server you have chosen. See [How your passwords are protected](security.md).

Questions can be asked on [GitHub](https://github.com/VPKSoft/PasswordKeeper/issues).
