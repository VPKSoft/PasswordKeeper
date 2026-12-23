---
sidebar_position: 1
---

# Install the app

You need the app on each computer where you use your passwords. You also need an account on a server. Ask the admin of your server for an invitation, or [install a server of your own](../admin/install-server.md).

Download the app from the latest [release](https://github.com/VPKSoft/PasswordKeeper/releases/latest). The files are under **Assets**. `X.Y.Z` is the version.

| System | File |
| --- | --- |
| Windows 10 and 11 | `PasswordKeeper_X.Y.Z_x64-setup.exe` |
| Linux | `PasswordKeeper_X.Y.Z_amd64.AppImage` |
| macOS with Apple silicon (M1 or later) | `PasswordKeeper_aarch64.app.tar.gz` |

You don't need the files that end with `.sig`, or `latest.json`. The app uses them when it updates itself.

## Windows

1. Download and run `PasswordKeeper_X.Y.Z_x64-setup.exe`.
2. Windows may say that it protected your PC, as it doesn't know the app. Check that you downloaded the file from the address above, click **More info** and then **Run anyway**.
3. Follow the installer. It needs no administrator rights.
4. Open PasswordKeeper from the Start menu.

If the installation fails, install [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section) first. Windows 11 already has it.

## Linux

The app needs a 64-bit Intel or AMD processor and a system that is at least as new as Ubuntu 24.04.

1. Download `PasswordKeeper_X.Y.Z_amd64.AppImage`, and move it to a folder where it can stay, such as `~/Applications`.
2. Allow running it, and run it:

   ```sh
   chmod +x PasswordKeeper_*_amd64.AppImage
   ./PasswordKeeper_*_amd64.AppImage
   ```

If the system says that `libfuse.so.2` is missing, install it. On Ubuntu 24.04 the command is `sudo apt install libfuse2t64`.

If you start the app from a terminal on Linux Mint, it may say `Failed to load module "xapp-gtk3-module"`. You can ignore that.

The app keeps the account key in the keyring of the system, such as GNOME Keyring or KWallet. Without one, the app asks for the account key each time you sign in.

## macOS

:::note

Version 1.0.0 is built and its code is tested automatically on macOS, but nobody has tried using it there yet. Please [tell us](https://github.com/VPKSoft/PasswordKeeper/issues) if something doesn't work.

:::

1. Download `PasswordKeeper_aarch64.app.tar.gz` and open it, so that you get `PasswordKeeper.app`.
2. Move `PasswordKeeper.app` to the **Applications** folder.
3. macOS refuses to open the app, as it isn't from the App Store or signed with a certificate from Apple. Allow it in the terminal:

   ```sh
   xattr -cr /Applications/PasswordKeeper.app
   ```

4. Open PasswordKeeper.

## The first start

The app tells that your passwords are on a server. Select **Sign in**, and continue with [Your account](your-account.md):

- **You got an invitation:** [create the account](your-account.md#create-the-account).
- **You already have an account:** [sign in on another device](your-account.md#sign-in-on-another-device).
- **You are setting up a new server:** [create the admin account](../admin/install-server.md#4-create-the-admin-account).

## Update the app

Select **Tools > About**. If there is a new version, click the button with the arrow down to install it. The app starts again by itself. You can also download the new version and install it over the old one. Your passwords are on the server, so updating doesn't touch them.

:::warning

If you use version 0.9.2 or older, read [Move your passwords from a file](moving-from-files.md) before updating. The new version needs a server.

:::

## Remove the app

1. In the app, select **Tools > Server account > Remove the passwords from this device**. Your passwords stay on the server.
2. On Windows, uninstall PasswordKeeper in the settings of Windows. On Linux and macOS, delete the file or the app.
