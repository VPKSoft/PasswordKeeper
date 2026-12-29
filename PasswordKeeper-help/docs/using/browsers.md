---
sidebar_position: 4
---

# Filling in logins in a browser

:::note

The extension needs version 1.1.0 or later of the app: earlier ones don't have **Browsers** in the **Tools** menu. Nobody has tried it on macOS, or on Linux with a browser installed as a Snap or a Flatpak.

:::

The extension fills in the user name, the password and the one-time code on web pages. It gets them from the PasswordKeeper app on the same computer, so the app must be open and unlocked. It works in Chrome, Edge and other browsers based on Chromium, and in Firefox 140 or later.

## Connect a browser

1. Install the extension:
   - **Chrome, Edge and other browsers based on Chromium:** from the [Chrome Web Store](https://chromewebstore.google.com/detail/passwordkeeper/ogofnobcgamijlnolghaljnoafoaejlc). If the browser asks, allow extensions from other stores.
   - **Firefox:** from [Firefox Add-ons](https://addons.mozilla.org/firefox/addon/passwordkeeper/).
2. In the app, select **Tools > Browsers** and turn on **Allow the browser extension to connect**.
3. Click the extension in the browser, and then **Connect**.
4. The app shows a code. If the extension shows the same one, click **Accept** in the app.

Never accept a browser if you didn't ask for it yourself.

If you start to use another browser later, turn the connection off and on again in **Tools > Browsers**, so that the app finds the new browser.

## Choose the sites of a login

A login is offered only on the sites you have added to it. Edit the entry and add the address in **Sites for browsers**. If the entry has an address in **Domain**, there is a button for adding it. This has to be done once for each login made with an earlier version.

- `example.com` also means `www.example.com`, but no other addresses under it. For those, choose **Also on subdomains**.
- Only encrypted pages (HTTPS) are filled in. For a device in your own network without encryption, write the address with `http://` in front.

## Fill in a login

1. Open the page where you sign in, and click the extension or press **Alt+Shift+K**.
2. Choose the login. If the page asks for the password on the next page, do the same there.
3. If the login has one-time codes, click **Code** when the page asks for one.

The extension never sends the form, so check the page and sign in yourself. The app tells you each time it gives a login to a browser.

If the extension doesn't find the fields, copy the values from the app.

## Save a new login

Type the user name and the password on the page, but don't sign in yet. Click the extension and **Save a login for this site**, and then **Continue in the app**. Choose the folder in the app and click **Ok**.

If you already have a login with the same site and user name, the app opens it with the new password.

## Use passkeys

:::note

Passkeys need version 1.2.0 or later of both the app and the extension.

:::

A passkey signs you in without a password. PasswordKeeper keeps it in the login, so you can use it on all of your computers.

**To create a passkey:**

1. Open the page of the site where you can add a passkey, and click the extension or press **Alt+Shift+K**.
2. Click the button of the page that adds a passkey. A window of the extension opens.
3. Click **Continue in the app**, check the entry in the app and click **Ok**. The page gets the passkey only after it has been saved.

The site chooses how long it waits, and it can be only a minute. The app shows the time left. If it runs out, the passkey isn't saved, and you can start again on the page.

**To sign in:**

1. Open the page where you sign in, and click the extension.
2. Click the passkey button of the page, and choose the login in the window that opens.

In Firefox, click the extension again each time the page changes. In Chrome and Edge once is enough, as long as you stay on the same site. If you don't click the extension first, the browser asks for the passkey in its own way.

To use a passkey that is on your phone or a security key, click **Use another passkey or device** in the window.

- Anyone who can see a shared folder can sign in with the passkeys in it.
- If an entry has several passkeys for the same user, the newest one is the first. Before you remove an older one, check that you can sign in with the newest.
- When you remove a passkey from an entry, remove it also in the settings of the site. If it is your only way to sign in, add another one first.
- Suggestions of passkeys in the user name field, and passkeys in a page inside another page, come only from the browser.

## Remove a browser

Select **Tools > Browsers** and click the button next to the browser. Do this if you no longer use the browser, or if someone else has got into it.

## What is not filled in

Payment cards, addresses, API keys, SSH keys and the fields you have added yourself are never given to a browser. Copy them from the app.

## Is it safe?

The extension shows the logins only in its own window, which the web page can't change or cover. The app checks the address before it gives anything, so a page with a similar address gets nothing. The browser keeps none of your passwords.

The private key of a passkey never leaves the app. The page gets only an answer signed with it, which is good for one sign-in on that site.

It can't protect from a harmful program on your computer, which could pretend to be a browser you have accepted. See [What it can't protect from](../security.md#what-it-cant-protect-from).
