# Versions

PasswordKeeper uses [Semantic Versioning 2.0.0](https://semver.org). The app and the server have the same version and are released together, also when only one of them has changed.

## Which number to raise

| Number | When | Examples |
| --- | --- | --- |
| **Major** (`2.0.0`) | Users or the admin must do something, or something stops working | The app no longer works with the server of the previous version. Saved data or `.pkd` files must be converted by hand. A feature is removed |
| **Minor** (`1.1.0`) | Something new that doesn't break anything | A new feature, setting or language. A database migration that the setup script runs by itself |
| **Patch** (`1.0.1`) | Only fixes | A fixed bug or vulnerability. Updated dependencies |

- When several apply, raise the highest one. The numbers after it become 0.
- An app and a server with the same major version must work together. When a new feature needs both, the one without it must still work as before. The app doesn't check the version of the server.
- **Before 1.0.0** a minor version may also break things, so raise the minor instead of the major.
- Encrypted formats and database migrations have version numbers of their own. They don't follow this one.
- The libraries in `src-tauri/crates` are used only inside the app and are not released, so their versions aren't raised.

Versions like `1.0.0-beta.1` aren't used. The release workflow publishes every version as the latest one, so the app would offer it to all users.

## Set the version

```sh
npm run set-version -- minor      # Or major, patch, or a version such as 1.0.0
npm run check-version
```

The first command changes every file that has the version: `package.json`, `package-lock.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` in `src-tauri`, `package.json` and `package-lock.json` in `extension`, and `Directory.Build.props` in `server`. Don't edit them by hand. The workflows run the second one and fail if the files differ.

## Release

1. Set the version in `develop`. A version that has been released is never used again.
2. Tell what changed in `docs/release-notes/X.Y.Z.md`. For a major version, begin with what the users and the admin must do. The app shows only the number of the new version, not these notes.
3. Raise the version in the commands of the [README](../README.md#the-server) and the [help](../PasswordKeeper-help/docs/admin/install-server.md) that get the code of the server.
4. To try the version first, download the installers from the latest run of the workflow **Lint & Test deployment package**. They are kept for a week.
5. Push the code to a branch named `release/X.Y.Z`. **This publishes the release** with the tag `app-vX.Y.Z` when it has been built for all three systems, and the app starts to offer the update to users. If a build fails, the release stays a draft. Run the failed jobs again to continue.
6. Delete the branch.
