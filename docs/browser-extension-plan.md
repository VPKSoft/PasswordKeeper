# Browser extension plan

Status: **phases 1 to 3 are built and tested on Windows with Chrome, Edge and Firefox, and on Linux with Chrome and Firefox.** Written 2026-12-23, and built the same day. The app shows it since version 1.1.0, so that the stores can review the extension. What is left is in [What is left](#what-is-left).

## What is left

| Phase | State |
| --- | --- |
| 1. Connection | Done |
| 2. Filling | Done |
| 3. Codes and saving | Done |
| 4. macOS and Linux | Linux is tested with Chrome and Firefox. Nothing has been tried with a real browser on macOS, or with a browser installed as a Snap or Flatpak |
| 5. Release | The help, the privacy policy, the texts and the packages for the stores are ready. The extension is in the Chrome Web Store since version 1.2.0, and has been sent to Firefox Add-ons. Its acceptance there and a review by a security expert are left. The steps are in the [README of the extension](../extension/README.md#before-sending-it-to-the-stores) |

**Changed while building:**

- **Proving which browser it is:** `hello` gives a random value, and a new message `prove` gives its signature. Only then does the app tell its state, and only to a paired browser.
- **The host program is inside the app**, which writes it to its own data folder when the feature is turned on. So it works the same way from an AppImage, and a browser that is using it doesn't prevent an update.
- **Pairing** can be accepted only while the vault is unlocked.
- **The extension doesn't ask for `storage`.** The key is in IndexedDB, which needs no permission, and there are no settings.
- **`find`** also tells if a login has one-time codes, so that the popup knows when to show the button.
- **Sites** are saved in the entry as `sites`, a list of `{ "address": "example.com", "includesSubdomains": true }`. **Domain** alone is never enough: the user adds it to the sites with a button.
- **Limits:** a browser can ask for logins 30 times and get 10 logins or codes in a minute.

## Summary

The extension gets logins from the running desktop app, not from the server. The user clicks the extension, sees the logins saved for the open site and chooses one to fill. The app keeps the keys, the vault and the connection to the server.

One extension codebase covers Chrome, Edge and other Chromium browsers, and Firefox 140 or later.

**Not in the first version:** payment cards, addresses and the user's own fields, suggestions inside web pages, filling without a click, Safari and phones. [Passkeys](#passkeys) were added in version 1.2.0. Firefox for Android [doesn't offer native messaging](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/runtime/connectNative) to ordinary extensions.

## Decisions

The rest of the plan assumes the recommended choices. The maintainer confirmed decisions 1 and 5 on 2026-12-23. The others are still assumptions.

| Decision | Recommended | Alternative and its cost |
| --- | --- | --- |
| 1. Where logins come from. *Confirmed* | The desktop app, which must be running and unlocked | Directly from the server. Works without the app, but needs a second client with its own keys and can't check a self-signed server in Chrome |
| 2. How filling starts | From the extension's own popup, by a click or a keyboard shortcut | A menu inside the page's login fields. Quicker to use, but needs access to all sites and can be attacked by the page |
| 3. Distribution | Public listings in the Chrome Web Store, Edge Add-ons and Firefox Add-ons | Firefox can also install a signed file from GitHub. Chrome and Edge users would have to load the extension in developer mode |
| 4. One-time codes | Filled with a separate click, and only the code leaves the app | Left out. Safer if a site is compromised, but codes must be copied from the app |
| 5. Payment cards and addresses. *Confirmed* | Left out of the first version, and copied from the app | Filled too. Saves typing in web shops, but these entries have no site, so the app can't check that the page is the right one |

## Why through the app

The app already does the hard parts: signing in, encryption, sharing rules, offline use and recognizing the server. With native messaging the browser starts a small program that passes messages to it.

```mermaid
flowchart LR
    subgraph Browser
        POPUP[Extension popup] -->|fills the chosen login| PAGE[Web page]
    end
    POPUP <-->|stdio| HOST[Host program<br/>only passes messages]
    subgraph App[Desktop app]
        MODULE[Browser module<br/>checks the browser and the site] <--> VAULT[Opened vault<br/>erased when the app locks]
    end
    HOST <-->|pipe or socket| MODULE
    VAULT <-->|HTTPS| SERVER[Server<br/>encrypted data only]
```

Connecting directly to the server was rejected for these reasons:

- **The server can't be recognized.** Most servers have a self-signed certificate that the app checks by the [server code](server-migration-plan.md#recognizing-the-server). Extensions can read a certificate only in [Firefox](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/webRequest/getSecurityInfo), not in Chrome. Users would have to install the certificate on each computer, which the server plan already rejected.
- **The encryption would run in the browser.** `vault-crypto` and the trust rules of `server-client` would need a WebAssembly version, and Argon2id takes 256 MiB of memory at each unlock.
- **More secrets in more places.** The account key would also be stored in the browser, and the master password typed there.

The cost is that the app must be installed, running and unlocked. Closing the app signs out, so the user must keep it open. Keeping it in the system tray could be a later improvement.

## Design

### Parts

| Part | Place in the repository | What it does |
| --- | --- | --- |
| Extension | `extension/`, with its own `package.json` | Popup in TypeScript and React, built with Vite. English and Finnish texts through Crowdin |
| Host program | `src-tauri/crates/browser-host` | Passes messages between the browser and the app. Holds no data and makes no decisions |
| Browser module | `src-tauri/src/browser` | Accepts connections, pairs browsers, finds logins and gives them out |
| Site matching | `src-tauri/crates/site-match` | Compares a web address with the saved sites. Separate, so it can be tested thoroughly |
| App view | **Tools > Browsers** | Turns the feature on, and lists and removes paired browsers |

### Pairing a browser

1. The feature is off until the user turns it on in the app. The app then registers the host program for the installed browsers, for this user only.
2. The extension creates its own signing key and asks to be paired.
3. The app and the popup show the same short code, and the user accepts it in the app.
4. The app remembers the public key. Each later connection must sign a new random value.

### Filling a login

1. The user opens the popup on a login page. The popup connects and sends the address of the tab.
2. The app answers with the names and user names of matching logins. If it is locked, the popup asks the user to unlock the app.
3. The user chooses one. The app checks the site again and sends only that user name and password.
4. The extension fills the fields and forgets the values. It doesn't submit the form.

### Messages

| Message | Answer |
| --- | --- |
| `hello` with the public key | Protocol version and a random value to sign |
| `prove` with the signature | Whether the browser is paired, and for a paired one if the app is locked, unlocked or signed out |
| `pair` with a name | The code to compare. The user accepts the browser in the app |
| `find` with an address | Names, user names, and whether each is in a shared folder and has one-time codes |
| `get` with an entry and the address | User name and password |
| `code` with an entry and the address | The current one-time code, never the 2FA key |
| `save` with an address and a login | Received. The user finishes saving in the app |

| `findPasskeys` with an address, and what the page accepts | Names, user names, when each was created, and whether each is in a shared folder |
| `usePasskey` with an entry, a passkey, the address and a random value of the page | The signed answer for the page |
| `createPasskey` with an address, what the page tells of the user, and how long the page waits | The public key, after the user has saved the passkey in the app |

There is no message that lists the whole vault. The protocol has its own version, because the stores update the extension at a different time than the app.

### Entry types

Only logins are offered to the browser. An entry without a type is a login, and all of its fields for filling are in the entry itself.

| Type in the app | In the first version |
| --- | --- |
| Login | Offered on its saved sites. User name, password and one-time code can be filled |
| Payment card, address | Never sent. See decision 5 |
| API key | Never sent, although it also has a **Domain** field |
| SSH key | Never sent. Its **Host** isn't a website |
| A type this version of the app doesn't know | Never sent |

- **Changed types:** an entry changed from a login to another type keeps its old password and domain. The type decides, so it is no longer offered.
- **The user's own fields:** neither their names nor values are sent, also when they belong to a login. Some sites ask for a third value, such as a customer number, which must be copied from the app at first.

### What must change in the app

- **Sites of a login.** **Domain** is free text that nothing checks. Add a list of sites to the encrypted content, and suggest its first value from **Domain**. The list needs its own key in the entry, as `typeFields` holds only text. App versions that don't know the list keep it when they save the entry. The server and its database don't change.
- **Reading an entry in Rust.** Only [`EntryTypes.ts`](../src/misc/EntryTypes.ts) in the frontend knows the types and fields today. The browser module needs a small reader for logins that also accepts entries written by someone else or by a newer version. The same example entries should test both.
- **Reading the vault.** `vault_contents` also clears the list of changes waiting for the view, so the browser module must not call it. `server-client` needs a new way to read entries that leaves that list alone.
- **Saving.** New logins open in the app's entry editor, where the user chooses the folder. They are then saved through `useVault`, so the view stays up to date and no shared folder is chosen automatically.
- **Locking.** Locking the app also clears the browser module. Using the extension doesn't postpone the lock in the first version.

## Security rules

A web page must never get a login the user didn't choose for that exact site.

| Threat | Rule |
| --- | --- |
| A page hides or covers the extension's menu to steal a click. In 2025 this [worked against 11 password managers](https://marektoth.com/blog/dom-based-extension-clickjacking/) | Nothing is drawn inside pages. Choosing happens in the popup, which a page can't touch |
| A fake or similar address | The app compares the exact host. `www.` is treated as the same site, and other subdomains only if the user allows it for that entry |
| An unencrypted page | Only HTTPS pages are filled, unless the saved site itself starts with `http://` |
| A frame from another site inside the page | Only the main page and frames of the same origin are filled |
| Another extension uses the host program | The browser lets in only the extension IDs listed for the host program |
| Another user of the computer connects to the app | The pipe or socket is open only to the same user |
| A compromised extension asks for many logins | One login per request, a limit on requests, and a notice in the app when a login is given. Sites the attacker asks for can still leak while the app is unlocked |
| Cards, API keys or SSH keys are requested through the extension | The app itself refuses every type except a login, and sends only the user name, the password and the one-time code |
| Passwords left behind | The extension stores only its pairing key and settings. No passwords, addresses or names in storage or logs |

**What this can't prevent:** a malicious program running as the same user could imitate a browser or read its files. Pairing makes that harder and visible, but not impossible. The help pages should say so.

The extension asks for `activeTab`, `scripting` and `nativeMessaging`. [`activeTab`](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab) gives access to a page only after the user opens the extension there, so the browser doesn't warn about reading all websites.

## Passkeys

Added in version 1.2.0. The maintainer chose on 2026-12-25 to release the extension first without them.

Browsers have no way for a password manager to offer passkeys. `webAuthenticationProxy` of Chrome is meant for remote desktops, only one extension can use it at a time, and Firefox doesn't have it. So the extension replaces `navigator.credentials.create` and `get` of the page, as other password managers do.

1. The user opens the extension, which gives it access to the page (`activeTab`). Only then are the functions replaced, so the permissions stay the same.
2. The page asks for a passkey. A window of the extension opens and asks the app.
3. **Signing in:** the user chooses a passkey in the window, and the app signs the answer.
4. **Creating:** the app makes the passkey and opens the login of the same user, or a new one, in the editor. The page gets the public key only after the entry has been saved, so that nobody is left with a passkey that was lost.

| Topic | Rule |
| --- | --- |
| Private key | Never leaves the app. It is in `passkeys` of the entry, in the format PKCS #8, and encrypted like the rest of it |
| Which site | The app decides from the address given by the browser, not by the page. A passkey is for its own site and the subdomains of it, never for names like `co.uk`. The sites of the login don't matter |
| Only logins | As with passwords, an entry of another type gives nothing |
| What the page can do | It can change or call the replaced functions, but gets only what it could ask for with the original ones. Choosing happens in the window, whose buttons work only after a moment, so that a click meant for the page doesn't hit them |
| Verifying the user | The answer tells that the user was verified, as opening the vault needs the master password. The password isn't asked again for each passkey |
| Limits | 10 passkeys in a minute for a browser, and a notice in the app each time one is used |
| Time | The site chooses how long it waits, and the extension keeps it between 10 seconds and 5 minutes. The app stops waiting 2 seconds earlier. A passkey isn't saved after that, as the site would no longer accept it |
| When in doubt | The original function is called: no suitable passkey, a security key is wanted, the app isn't running, or the site isn't allowed |

**What doesn't work:** a page that asks before the extension has been opened, or has kept the original function. The suggestions in text fields, frames, and passkeys shared between different domains are also left to the browser. In Firefox the access ends when the page changes, so the extension must be opened again.

Only the algorithm ES256 is supported, which practically all sites accept.

## Browsers and stores

Both browser families support Manifest V3 and native messaging, so the differences are mostly in the manifest and the installation. The rules below were checked on 2026-12-23.

| | Chrome, Edge and other Chromium browsers | Firefox |
| --- | --- | --- |
| Allowed extensions in the host manifest | [`allowed_origins`](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging) with the store ID. Edge Add-ons may give a different ID | [`allowed_extensions`](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_messaging) with an ID we choose |
| Registration on Windows | Registry key for each browser. [Edge](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging) also reads the keys of Chrome | Registry key under `Mozilla` |
| Registration on macOS and Linux | A file in the folder of each browser | [A file](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests) in the Mozilla folder |
| Background code, if needed later | Service worker | [Background scripts](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/manifest.json/background). One manifest can have both |
| Largest message from the app | 1 MB, which is enough as notes are never sent | Not a concern at this size |

### Store requirements

- **Chrome Web Store:** a developer account with a [one-time fee](https://developer.chrome.com/docs/webstore/register), a privacy policy, and disclosure of all data the extension handles. [Rules tightened on 1 August 2026](https://developer.chrome.com/blog/cws-policy-updates-2026) allow only data that the extension's single purpose needs.
- **Protecting the listing:** turn on [verified uploads](https://developer.chrome.com/blog/verified-uploads-cws), so that a stolen store account alone can't publish a harmful version.
- **Edge Add-ons:** a separate listing with [no registration fee](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/create-dev-account).
- **Firefox Add-ons:** Mozilla must [sign every version](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/), and needs the source code and build instructions if the code is bundled.
- **Firefox data consent:** data sent to a native program [counts as transmitted](https://extensionworkshop.com/documentation/develop/firefox-builtin-data-consent/), although it stays on the computer. The manifest should declare at least `authenticationInfo` and `browsingActivity`. The built-in consent needs Firefox 140.

The maintainer must create the store accounts, accept their terms and pay the fee.

## Phases

Each phase is merged on its own, and the feature stayed hidden in released versions until phase 5.

1. **Connection.** Host program, browser module, pairing, and a popup that shows only the state of the app. Windows first.
   *Done when* Chrome, Edge and Firefox show whether the app is locked, and a browser that isn't paired gets nothing.
2. **Filling.** Sites of a login, site matching, the list in the popup and filling.
   *Done when* the test pages are filled correctly, wrong hosts, HTTP pages and foreign frames get nothing, and only logins are ever offered.
3. **Codes and saving.** One-time codes, and saving a new or changed login through the app.
   *Done when* a code matches the one in the app, and a saved login appears there without restarting.
4. **macOS and Linux.** Registration in each browser, and a host program that works with the AppImage.
   *Done when* filling works on both with Chrome and Firefox.
5. **Release.** Security review, help pages, privacy policy, store listings and release workflow.
   *Done when* the findings are fixed and all three stores have accepted the extension.

**Possible later:** filling cards and addresses. The app would then ask for each use and show the site, as there is no saved site to compare. The security code would need its own confirmation, and the PIN would never be filled. Expiry dates and countries are free text in the app, so they must be converted for each form. The store listings and the Firefox manifest must then also declare payment and personal information.

## Testing

- **Site matching:** unit tests with similar names, ports, IP addresses, international names and shared hosting domains.
- **Browser module:** tests with a false extension, an old signature, a locked app, too many requests, and entries of every type, an unknown type and damaged content.
- **Whole path:** a new scenario in [`tests/app`](../tests/app/README.md) that uses a real browser, the real app and local test pages.
- **Leaks:** search the extension's storage and the logs for known test passwords, as the server tests do.
- **CI:** build and lint the extension on standard GitHub runners, which are free as the repository is public.

## Open risks

| Risk | Handling |
| --- | --- |
| Firefox installed as a Snap or Flatpak is isolated from other programs. Mozilla has [designed a way through](https://firefox-source-docs.mozilla.org/toolkit/components/extensions/webextensions/native-messaging-portal-design.html), but its current state wasn't confirmed | Try both at the start of phase 4, and list what works in the help |
| An AppImage runs from a temporary folder, so the browser can't rely on the path of the host program | The app copies the host program to its own data folder and updates the copy |
| Updating the app on Windows fails if a browser is using the host program | The popup connects only while it is open. Test an update with the popup open |
| The popup closes when the user moves to the app to unlock or pair | The popup shows the current state each time it is opened |
| Login pages differ, for example with the password on a second page | Test with common patterns. Copying from the app always remains possible |
| A store rejects the extension or takes long to review it | Send an early version for review before the release date is decided |
| No security expert has reviewed the app yet, and this adds a new way to get passwords out | Review the browser module and the extension before phase 5 ends, preferably by an expert |

## Versions

The extension uses the same [version number](versioning.md) as the app and the server, set by `npm run set-version`. A newer extension must work with an older app of the same major version. Adding the extension raises the minor version.
