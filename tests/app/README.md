# Tests of the app

These tests start the real server and the real app, and use the app like a user does: they click, type and read what is displayed. They work only on Windows, as they control the app through the debugging port of WebView2. Only `browser.test.mjs` also works on Linux, where `support/webdriver.mjs` controls the app with `WebKitWebDriver` and the errors in the console can't be read. They need no other packages than those of the app.

```powershell
npm run test-app                            # Builds everything and runs all of the tests
npm run test-app -- sharing                 # Only sharing.test.mjs
npm run test-app -- --no-build sharing      # Without building first
```

Before the first time, install what the app and the [server](../../server/README.md) need, run `npm ci` and `npm ci --prefix extension`, and create the test database with `./setup.ps1 -Test` in the `server` folder.

On GitHub, start the workflow **App tests** by hand from the Actions tab. When a step fails, the pictures of the windows are saved with the run.

| File | What it tests |
| --- | --- |
| `vault.test.mjs` | Signing in, importing, also from other password managers, exporting, editing, locking and signing out |
| `codes.test.mjs` | One-time codes |
| `fields.test.mjs` | The types of the entries, the fields added by the user, and hiding the empty ones |
| `notes.test.mjs` | Notes that try to do harm |
| `sharing.test.mjs` | Sharing and groups, with two copies of the app |
| `browser.test.mjs` | The [extension](../../extension/README.md) in a real browser: connecting, filling in, codes and saving |
| `help-screenshots.mjs` | Not a test: takes the pictures of the help pages, with `--fi` in Finnish |

## Good to know

- **The tests delete everything in the database `password_keeper_test`**, and refuse to use any other. The tests of the server use the same database, so don't run both at the same time.
- The windows of the app open on the screen. They can be behind other windows, but don't click them.
- The test copy of the app has its own identifier, `PasswordKeeperAppTests`, so it doesn't touch the settings or data of the real one. Windows keeps the account keys of all copies in the same Credential Manager. The server of each test file has its own port, and only the keys saved for that port are deleted.
- The steps of a file continue from each other. When one fails, the rest are skipped, and a picture of each window is saved to `tests/app/.output`.
- On GitHub, WebView2 ignores the environment variable that opens its debugging port, so the workflow sets a policy in the registry instead. Both use `support/browser-arguments.mjs`.
- `browser.test.mjs` needs Chrome, or the browser in the environment variable `TEST_BROWSER`: `edge` or `firefox`. If Firefox isn't installed in its usual place, `TEST_FIREFOX` is the path of `firefox.exe`. It uses a new profile, and every web address leads to the pages of the test. On Linux a browser must have been used once before, so that it has its folder. While it runs, the test copy of the app is registered for the browsers of the user, under its own name.
- The dialogs for choosing a file and the links that open the browser are answered by the test, as they are outside of the page. See `support/page-helpers.mjs`.
- `support/devtools.mjs` runs functions inside the page. They can't use the variables around them, only their arguments and `appTest`.

## Adding a step

Break what the step tests, and see that the step fails, before trusting it.
