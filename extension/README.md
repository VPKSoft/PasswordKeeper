# Browser extension

Fills in logins from the running PasswordKeeper app. The design and its security rules are in the [plan](../docs/browser-extension-plan.md), and the instructions for users in the [help](../PasswordKeeper-help/docs/using/browsers.md).

The extension is in the [Chrome Web Store](https://chromewebstore.google.com/detail/passwordkeeper/ogofnobcgamijlnolghaljnoafoaejlc) and in [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/passwordkeeper/) since version 1.2.0. The app has **Tools > Browsers** since version 1.1.0.

## Try it

1. Build the extension: `npm ci`, and then `npm run build`.
2. Start the app from the source code with `npm run tauri dev` in the root folder, and turn on **Tools > Browsers**.
3. Load the extension:
   - **Chrome, Edge and others based on Chromium:** on the page of the extensions (`chrome://extensions`), turn on the developer mode and load the folder `dist/chromium`.
   - **Firefox:** on `about:debugging#/runtime/this-firefox`, load `dist/firefox/manifest.json` as a temporary add-on. Firefox forgets it when it closes.

The app started with another identifier, as with `--config '{"identifier":"PasswordKeeperTest"}'`, needs its own build: `npm run build -- --host io.github.vpksoft.passwordkeepertest`.

## Code

| File | What it does |
| --- | --- |
| `Build.mjs` | Builds the pages with Vite and writes a manifest for each browser family |
| `src/AppLink.ts` | The messages to the app |
| `src/BrowserKey.ts` | The signing key that identifies the browser. The only thing the extension saves |
| `src/CurrentPage.ts` | Chooses the frames of the page to fill in |
| `src/PageScript.ts` | Runs in the page: finds and fills in the fields |
| `src/Popup.tsx` | The view |
| `src/PasskeyPage.ts` | Runs in the page: replaces its passkey functions, and passes what it asks to the window |
| `src/PasskeyWindow.tsx` | The window that opens when a page asks for a passkey |
| `src/Background.ts` | Opens the window, and prepares the next page of the same site in Chrome. Remembers nothing |
| `public/_locales` | The texts. An error code of the app needs an `error_<code>` text |

- Ask the app for a password only after the page has been found to have a place for it, and check the address again before filling in.
- Never draw anything in a page, and never send a form.
- Never save or log anything from the vault or about the pages.
- Permissions that aren't needed make the stores and the users suspicious. The extension must work without access to all sites.

The tests are in [`tests/app/browser.test.mjs`](../tests/app/browser.test.mjs).

## Before sending it to the stores

These need the maintainer:

- [x] Create the developer account of the Chrome Web Store and upload a draft. It gave the ID that is in `STORE_IDS` in [install.rs](../src-tauri/src/browser/install.rs).
- [x] Create the developer account of Firefox Add-ons.
- [ ] Create the developer account of Edge Add-ons, if the extension is sent there. Edge can also install it from the Chrome Web Store.
- [x] Try the extension on Linux. The workflow **App tests** does it with Chrome and Firefox, but not with those installed as a Snap or a Flatpak.
- [ ] Try the extension on macOS. The maintainer has no Mac, so version 1.1.0 is released without it.
- [ ] Take the packages of the released version from the workflow **Extension**, or build them from the tag with `npm run build -- --store`. Zip the contents of `dist/chromium` and `dist/firefox`, not the folders themselves.
- [x] Publish the privacy policy in the [help](../PasswordKeeper-help/docs/privacy-policy.md) before giving its address to the stores.
- [ ] Send the packages, with the texts below. Mozilla also needs the source code: give a link to the tag, and tell that `npm ci` and `npm run build -- --store` in this folder with Node 24 make the same files.
- [ ] Turn on verified uploads in the Chrome Web Store.
- [ ] If the extension is sent to Edge Add-ons, add the ID it gives to `STORE_IDS` and release the app again.
- [x] When the Chrome Web Store has accepted the extension, add the link to the help, and remove the note from the privacy policy.
- [x] When Firefox Add-ons has accepted the extension, add the link to the help, and remove the note about it not being there.

### Texts for the stores

**Name:** PasswordKeeper

**Summary:** Fills in the logins you have saved in the PasswordKeeper app. The app must be open and unlocked.

**The parts about passkeys are for version 1.2.0.** Leave them out of a listing of 1.1.0.

**Description:**

> Sign in to web pages with the passwords you keep in PasswordKeeper, a free and open source password manager for Windows, Linux and macOS.
>
> Open the extension on a login page and choose a login. It fills in the user name and the password, and also the one-time code if the login has one. You can also save a new login.
>
> Passkeys work too: open the extension, and then use the passkey button of the page. The app keeps the passkey and signs with it.
>
> - Needs the PasswordKeeper app on the same computer, open and unlocked.
> - Only the logins of the open site are offered, and only you choose when they are filled in.
> - The browser keeps none of your passwords.
> - No analytics, no advertising and no connections to the Internet.
>
> You must accept the browser in the app before it gets anything.

**Single purpose (Chrome):** Saving the logins and passkeys of the open web page, and signing in with them, using the PasswordKeeper app on the same computer.

**Why each permission is needed:**

| Permission | Reason |
| --- | --- |
| `activeTab` | To read the address of the open page, fill in its login fields and answer its passkey requests, only after the user opens the extension there |
| `scripting` | To find and fill in the login fields, and to pass the passkey requests of the page to the extension |
| `nativeMessaging` | To get the logins from the PasswordKeeper app on the same computer |

**Data to disclose:** authentication information, and web history (the address of the open site). They are sent only to the app on the same computer, not sold, and not used for anything else.

**For the reviewers:** the extension does nothing without the app. Install the app and a server as told in the [README](../README.md), turn on **Tools > Browsers**, and add a login with a site. To try passkeys, open the extension on a page such as `https://webauthn.io` before using its buttons.
