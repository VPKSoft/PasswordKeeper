# Independent security review

Phase 6 of the [server migration plan](server-migration-plan.md). Reviewed 2026-12-22, branch `develop` at `1fa96db`.

**The findings aren't fixed yet.** The server mode they are about isn't in any release, as the latest one, 0.9.2, works only with files. The notes code of findings 3 and 4 is in 0.9.2 too.

The review was done from the code and the documents in the repository, without the session data of those who wrote them.

## Result

Not ready for release. Two findings break what the design promises against a server that lies, and one lets a user with write access attack other users through a shared note.

| # | Severity | Finding | Shown by |
|---|---|---|---|
| 1 | High | A lying server gets the keys of shared folders and groups | Tests |
| 2 | High | A removed writer and the server can replace entries, using the old key | Tests |
| 3 | Medium | A shared note can show a fake password prompt that sends what is typed elsewhere | Browser test |
| 4 | Medium | A link in a note opens in the app's own window | Browser test |

The tests for 1 and 2 are in [security-review-tests.rs](security-review-tests.rs). The server in them is the one the existing sharing tests use, not the real one, which a lying server doesn't have to behave like.

## 1. A lying server gets the keys of shared folders and groups

A manager's app shares keys by itself after synchronizing ([client/sharing.rs](../src-tauri/crates/server-client/src/client/sharing.rs), `keep_up`). The public keys it shares to come from the server. They are compared with earlier ones only if this device has pinned that user ([access.rs](../src-tauri/crates/server-client/src/access.rs), `Trust::new`), and the signed permissions and memberships name the user, not the user's keys.

**Attack.** The server replaces a member's public keys with its own, and reports that the member hasn't got the folder key (or group key) yet. A manager's app that hasn't seen the member before, such as on a new device or after removing the passwords from a device, shares the key to the server's keys. Nobody is asked anything.

**Shown.** `poc_a1` reads an entry of a shared folder as the server. `poc_a2` does the same through a group. A device that had already pinned the member refused.

**Impact.** The server reads shared passwords. Personal folders aren't affected. A member who only reads signs nothing, so nothing looks wrong on the manager's device.

**Fix.** Sign the recipient's key fingerprint as part of each permission and membership, and share automatically only to the keys that were signed. A changed key then needs a person's approval. This changes the signed formats, so it is much cheaper before the release than after. Keys that the user has never signed for are still trusted the first time they are seen. Keeping the pins with the user's account, encrypted with the user key, would cover more of that.

## 2. A removed writer and the server can replace entries, using the old key

`SyncedData` states that nobody can add entries with a key they should no longer use ([data.rs](../src-tauri/crates/server-client/src/data.rs), `settled`). Two things get around it. Both need the server and someone who had write access.

**2a. The revision number is enough.** `apply` lets an entry with an old key through if it is "known", and known means only that the revision number is the same. The removed writer signs a new content with the old key, giving it the revision the entry has after it was encrypted again, which is normally the earlier one plus one. The other users' apps accept it and show the new content.

**2b. Hiding the folder once.** `settle` rebuilds the list from the folders in the latest answer. If the server leaves a folder out once, the app forgets which key version the folder had, and accepts an old-key entry with any revision number when the folder is back.

**Shown.** `poc_d1` replaces an entry without hiding anything. `poc_d2_control` shows that another revision number is refused, and `poc_d2_the_same...` that it is accepted after hiding.

**Impact.** A shared password or address can be silently changed, for example to a site of the attacker's.

**Fix.** Treat an entry as known only if its key version and signature are the same as before. Keep the settled version of a folder when the folder disappears, and only ever raise it. A device that syncs for the first time has nothing to compare with. Refusing old keys there too would need the entries to be encrypted again as part of the key change.

## 3. A shared note can show a fake password prompt

Notes are cleaned with DOMPurify's default settings ([MarkDownView.tsx](../src/components/reusable/MarkDownView.tsx), [HtmlView.tsx](../src/components/reusable/HtmlView.tsx)), and there is no content security policy (`"csp": null` in [tauri.conf.json](../src-tauri/tauri.conf.json)). The plan asks for a strict one.

The defaults keep `<style>`, `<form action>`, password fields, buttons and images from other sites. Whoever can write a shared entry also decides whether it is shown as Markdown (`useMarkdown`, [EntryNotesEditor.tsx](../src/components/software/EntryNotesEditor.tsx)).

**Shown.** The real view components, in a browser: a note covered the whole window with its own content, loaded an image from a server, and sent a typed test value to an address of its choosing. The HTML editor ran no script from a set of common script injections.

**Impact.** Someone with write access, such as a member of a team folder, can ask a manager for the master password or recovery key in what looks like the app. A password alone isn't enough to sign in from another device, as the account key is also needed.

**Fix.** Set a content security policy that allows nothing from outside, with `form-action 'none'`. Tell DOMPurify to remove `style`, `form`, `input`, `button` and similar elements and `style` attributes, and keep the note inside its own area (`contain: paint`).

## 4. A link in a note opens in the app's own window

`HtmlView` doesn't handle link clicks. `MarkDownView` adds its handlers once, when it is created, so links of a note that is shown later don't have them. Clicking such a link moves the app's window, which has no title bar or back button, to the site. That site then looks like part of the app.

**Shown.** The same browser test: neither kind of link was stopped.

**Fix.** Handle clicks on the element that contains the note, so that it works for any content, and open only `http` and `https` in the browser. Also refuse navigation away from the app in the Rust side.

## Smaller points

From reading the code, not tested.

- `is_personal` comes from the server unsigned. On a new device it can show a user's own shared folder as personal.
- Group names and display names are unsigned, so the server or an administrator can rename or imitate.
- If an administrator removes a member and adds them back before any manager's app has made a new key, the old membership still counts, without a manager approving.
- With `BehindProxy`, `X-Forwarded-For` is trusted from anyone who reaches the port ([Program.cs](../server/src/PasswordKeeper.Server/Program.cs)). The compose setup limits that to the proxy and the computer itself.
- The HTTPS requirement can be passed over plain HTTP with `Host: localhost` ([RequestChecks.cs](../server/src/PasswordKeeper.Server/Endpoints/RequestChecks.cs)), if the port is reachable.
- Every user with a vault can list all users, groups and memberships.
- A new member gets all earlier key versions, and so also deleted entries and history.
- Signed-in requests have no quotas or rate limits, and a session has no maximum lifetime.
- A user's key pairs can't be replaced after a compromise.
- The file password is still in `react-secure-storage` ([App.tsx](../src/App.tsx)). The plan removes it, presumably together with the file mode.

## Checked without findings

- The encryption library: authenticated encryption with key commitment, context binding and signatures.
- Permission checks of the server's queries, and locking when access changes.
- Tokens, invitation and setup codes: randomness, hashing and refresh token rotation.
- Administrators are kept out of the vault endpoints.
- The app's connection: TLS 1.3, no redirects, plain HTTP only to the computer itself.
- The application's database user can't change the audit log.

The unit tests of `vault-crypto` and `server-client` pass.

## Not covered

- The packaged app. Findings 3 and 4 were shown in a browser, not in the Tauri window.
- A running server: the server's tests and the client's tests that need a server weren't run.
- Known vulnerabilities in dependencies, the updater, the installers and the parts of the user interface other than notes.

A review by a person with experience in cryptography is still worth having for the encryption library and the fix of finding 1.
