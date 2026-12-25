# Passkey prototype

A separate test extension that shows whether passkeys of websites can work with only `activeTab` and `scripting`. **It isn't for real use and must not be merged to `develop`:** it makes the passkeys itself and forgets them. In the real feature the app would keep the keys and sign.

1. The user opens the extension, which replaces `navigator.credentials.create` and `get` in the page.
2. The user presses the passkey button of the site. A window of the extension asks to confirm.
3. The extension answers the page. If it has no suitable passkey, the browser's own function is called.

Try it: `node tests/app/passkey-prototype.mjs chrome`, or `edge` or `firefox`. It needs `openssl`. The pages are local, so it doesn't tell how real sites behave.

Known limits: a page that asks for a passkey while loading, or has saved the original function, gets the browser's own dialog. Only the main frame is handled, and suggestions in text fields (`mediation: "conditional"`) are left to the browser.

## Results

Tried on 2026-12-25 on Windows with local pages. Creating, signing in, cancelling and refusing another site's passkey work in Chrome, Edge and Firefox, with a strict content security policy in the page.

In Chrome and Edge the next page of the same site works too. In Firefox the extension must be opened again after each page change.

Not tried: real sites, other extensions with passkeys, and macOS or Linux.
