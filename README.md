# PasswordKeeper

A free and open source password manager for Windows, Linux and macOS. It keeps your passwords on a server of your own, encrypted so that the server can't read them.

> [!IMPORTANT]
> Versions since 1.0.0 need a server. The earlier version, [0.9.2](https://github.com/VPKSoft/PasswordKeeper/releases/tag/app-v0.9.2), keeps the passwords in an encrypted file and needs none. See [Moving from version 0.9.2](#moving-from-version-092) before updating.

![The main window](PasswordKeeper-help/docs/img/vault.png)

The [help](https://vpksoft.github.io/PasswordKeeper/) has instructions with pictures:

- [Install the app](https://vpksoft.github.io/PasswordKeeper/docs/getting-started/installation) and [create your account](https://vpksoft.github.io/PasswordKeeper/docs/getting-started/your-account)
- [Share passwords with others](https://vpksoft.github.io/PasswordKeeper/docs/sharing)
- For the admin: [install the server](https://vpksoft.github.io/PasswordKeeper/docs/admin/install-server), [add and manage users](https://vpksoft.github.io/PasswordKeeper/docs/admin/users), and [backups and updates](https://vpksoft.github.io/PasswordKeeper/docs/admin/maintenance)

## Why PasswordKeeper

Everyone needs a password manager, so a good one should be available to everyone. PasswordKeeper aims to be that:

- **Free:** no price, no subscription and no paid features.
- **Open:** the app, the server and the design of the encryption are all here, under the [MIT license](LICENSE). Anyone can check how the passwords are protected, change the code and share it.
- **Yours:** you run the server, or someone you trust does. You can export your passwords to a file at any time.

## Features

- The same passwords on all of your devices, and reading them also without a connection
- Folders shared with other users and groups, with permission to read, change or manage
- Logins, payment cards, API keys, SSH keys and addresses, and fields of your own in any of them
- One-time codes for two-factor authentication (2FA), added from a QR code
- Earlier versions of entries, and restoring deleted ones
- Notes with Markdown or formatted text
- A password generator, search and tags
- Locking by itself when not used, and clearing copied passwords from the clipboard
- Import and export of encrypted `.pkd` files, also from version 0.9.2
- Import from Bitwarden, 1Password, LastPass, KeePass, KeePassXC, Dashlane, NordPass, Proton Pass, Chrome, Edge, Firefox and Apple Passwords, coming in version 1.3.0
- Dark mode, and the user interface in English and Finnish

## Install

You need the app on each device, and one server for all of its users.

### The server

With [Docker](https://www.docker.com):

```sh
git clone --branch app-v1.2.1 https://github.com/VPKSoft/PasswordKeeper.git
cd PasswordKeeper/server
./setup.sh --docker      # Linux and macOS
./setup.ps1 -Docker      # Windows
```

At first only the same computer can connect to it. The [instructions of the server](server/README.md) tell how to allow other computers, create the admin account and install without Docker. Remember also the [backups](server/BACKUP.md).

### The app

| System | File in the [releases](https://github.com/VPKSoft/PasswordKeeper/releases) | How to install |
| --- | --- | --- |
| Windows | `PasswordKeeper_X.Y.Z_x64-setup.exe` | Run the file. Windows may warn about an unknown app. If the installation fails, install [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section) first |
| Linux | `PasswordKeeper_X.Y.Z_amd64.AppImage` | Allow running it with `chmod +x`, and run it |
| macOS (Apple silicon) | `PasswordKeeper_aarch64.app.tar.gz` | Extract `PasswordKeeper.app`, run `xattr -cr PasswordKeeper.app` in the terminal, and open the app. Nobody has tried it on macOS yet |

### Moving from version 0.9.2

Sign in and select **File > Import a file**. The file isn't changed. If you don't want to use a server, stay with 0.9.2 and don't accept the update, as the new version can't show a file without signing in. See [Move your passwords from a file](https://vpksoft.github.io/PasswordKeeper/docs/getting-started/moving-from-files).

## Security

The app encrypts everything before sending it. The server and its admin can't see the entries or the names of the folders, but they do see the users, the groups and who can use which shared folder.

| What | How |
| --- | --- |
| Entries, folder names and settings | [AES-256-GCM-SIV](https://en.wikipedia.org/wiki/AES-GCM-SIV) |
| The key from the master password | [Argon2id](https://en.wikipedia.org/wiki/Argon2), together with a random account key |
| Sharing | HPKE with X-Wing (X25519 and ML-KEM-768), and Ed25519 signatures |
| The connection | HTTPS with TLS 1.3. The app recognizes the server by its certificate or by a server code |

**Nobody can reset a forgotten master password.** If you lose both it and the recovery key, the passwords are lost.

**No security expert has reviewed the code yet.** It has been written with the help of AI, and the [security review](docs/security-review.md) was also done by AI. Its high and medium findings were fixed, but the review doesn't cover the latest changes.

Read more:

- [How your passwords are protected](https://vpksoft.github.io/PasswordKeeper/docs/security), for users
- [The design of the server version](docs/server-migration-plan.md)
- [The encryption library and its formats](src-tauri/crates/vault-crypto/README.md)

### The `.pkd` file

Exported files are encrypted with AES-256-GCM-SIV. The key comes from the password of the file with Argon2id.

| Content | Length |
| --- | --- |
| Random salt | 32 bytes |
| Random nonce | 12 bytes |
| Length of the encrypted data, a little-endian unsigned integer | 8 bytes |
| Encrypted data | The length above |

The data is JSON of the type `FileData` in [PasswordEntry.ts](src/types/PasswordEntry.ts).

## Development

The app is made with [Tauri](https://tauri.app): Rust in `src-tauri`, and React and TypeScript in `src`. The server in `server` uses ASP.NET Core and PostgreSQL.

1. Install [Rust](https://www.rust-lang.org), [Node.js](https://nodejs.org) 24 or later, and the [other things Tauri needs](https://tauri.app/start/prerequisites/).
2. Run `./init.ps1` on Windows, or `./init.sh` on Linux and macOS.
3. Start a server as told in [its instructions](server/README.md).
4. Start the app:

   ```sh
   npm run tauri dev
   ```

| Command | What it does |
| --- | --- |
| `npm run lint` | Checks the TypeScript code. `npm run lint-fix` also fixes it |
| `npm run build` | Builds the user interface, which the Rust tests need |
| `cargo test --manifest-path src-tauri/Cargo.toml --workspace` | Tests the Rust code |
| `npm run test-app` | [Tests the whole app](tests/app/README.md) with a real server, only on Windows |
| `npm run release` | Builds the installers |

With [VS Code](https://code.visualstudio.com), install the extensions [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb), [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) and [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode), and debug with <kbd>F5</kbd>.

### Versions

The app and the server have the same version, which follows [Semantic Versioning](https://semver.org). [Versions](docs/versioning.md) tells which number to raise and how to make a release.

## Thanks to

[Tauri](https://tauri.app), [React](https://react.dev), [Ant Design](https://ant.design), [Font Awesome *Free*](https://fontawesome.com/search?o=r&m=free), [i18next](https://www.i18next.com), [Html5-QRCode](https://www.npmjs.com/package/html5-qrcode), [qrcode](https://www.npmjs.com/package/qrcode), [gauth-decode](https://www.npmjs.com/package/gauth-decode), [totp-rs](https://crates.io/crates/totp-rs), [html-react-parser](https://www.npmjs.com/package/html-react-parser), [DOMPurify](https://www.npmjs.com/package/dompurify), [Marked](https://www.npmjs.com/package/marked), [Jodit](https://github.com/xdan/jodit), [Jodit React](https://github.com/jodit/jodit-react), [RustCrypto](https://github.com/RustCrypto), [ASP.NET Core](https://dotnet.microsoft.com/apps/aspnet), [PostgreSQL](https://www.postgresql.org), [Flyway](https://github.com/flyway/flyway) and [Caddy](https://caddyserver.com)

## License

[MIT](LICENSE)
