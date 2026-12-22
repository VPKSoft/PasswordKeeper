# vault-crypto

End-to-end encryption for PasswordKeeper: phase 1 of the [server migration plan](../../../docs/server-migration-plan.md). The app uses it through `server-client`.

The library has no user interface, network or file code. It takes and returns bytes, which the app sends to the server.

It has been [reviewed by AI](../../../docs/security-review.md) only. A review by a security expert is still needed.

## Usage

```rust
use vault_crypto::*;

// A new user
let user_id = Uuid::from_u128(1); // The server gives the ID
let account_key = AccountKey::generate()?;
let salt = KdfParams::generate_salt()?;
let keys = derive_password_keys("master password", &account_key, &salt, KdfParams::DEFAULT)?;
let user_key = UserKey::generate(user_id)?;
let wrapped_user_key = user_key.wrap(&keys.wrapping_key)?;
let me = UserKeyPair::generate(user_id, 1)?;
let wrapped_private_keys = me.wrap(&user_key)?;

// An entry in a directory
let directory_key = DirectoryKey::generate(Uuid::from_u128(2))?;
let entry_id = Uuid::from_u128(3);
let sealed = seal_entry(&directory_key, entry_id, 1, b"{}", &me)?;
let content = open_entry(&directory_key, entry_id, 1, &sealed, me.public_keys())?;
# assert_eq!(*content, b"{}");
# Ok::<(), Error>(())
```

## What the caller must check

The library proves who signed something, not whether they were allowed to. The app must check that:

- the signer has the needed permission in the directory or group. Permissions (`sign_permission`) and memberships (`sign_membership`) are signed too, so this must be followed back to the creator of the directory or group
- a permission for a group is given with `RecipientId::GroupKey`, which tells whose changes to accept. `RecipientId::Group` doesn't tell who the members were
- the revision isn't older than the latest one seen (`ensure_not_older`)
- the public keys of a user are the same as before, and otherwise warn. Users can compare fingerprints
- a key is shared only to the public keys that a permission or a membership was signed for (`recipient_keys`, `user_keys`), so that the server can't replace them.

## Formats

All numbers are big-endian. The first byte of encrypted data is the format version, now 1.

| Data | Layout |
| --- | --- |
| Symmetric encryption | version (1), salt (32), commitment (32), ciphertext, tag (16) |
| Shared key | version (1), X-Wing encapsulated key (1120), ciphertext (32), tag (16) |
| Padded contents | length (4), data, zeros |
| Account and recovery key as text | `PKA` or `PKR`, then the key (32) and the start of its SHA-256 checksum (3) in Crockford's Base32 |

**Symmetric encryption:** HKDF-SHA-512 derives 76 bytes from the key, the salt and the context: an AES-256-GCM-SIV key (32), a nonce (12) and a commitment (32). The commitment is compared before decrypting.

**Shared keys:** HPKE base mode with X-Wing, HKDF-SHA-512 and AES-256-GCM. The context is the HPKE `info`, and the result is signed with Ed25519.

**Key history:** a shared key is also signed with the SHA-512 digest of who created each version of it, with their public keys (`KeyDigest`). The recipient calculates it from what the server tells, and can't open the key if the server names another creator. A personal directory has no history.

**Password:** Argon2id gives 32 bytes, and the account key is added after them. HKDF-SHA-512 derives the sign-in key and the wrapping key from the result.

**Context:** everything encrypted or signed includes what it is, which IDs, versions and revision it belongs to, and who signed it. `message.rs` builds it: a length in front of each text or byte string, and fixed sizes for everything else.

## Known limits

- X-Wing is still a draft standard. Check the final version before release.
- Signatures (Ed25519) don't withstand quantum computers, unlike the encryption. An attacker would need one at the time of the attack, so data captured today is not at risk.
- Secrets are erased from memory after use, but the operating system or a dependency may have made copies.
- Someone who has had access to a directory may have kept its contents and old keys. Changing the key protects only what is saved afterwards.
- The server can hide or delete data. The app can notice old revisions, but not entries it has never seen.

## Tests

From `src-tauri`:

```sh
cargo test -p vault-crypto
```

`tests/vectors.json` contains fixed values that must open in every future version. `tests/verify_vectors.py` opens them without this library, using other implementations of the algorithms:

```sh
pip install "cryptography>=51" argon2-cffi
python crates/vault-crypto/tests/verify_vectors.py
```

If a format changes, add a new version next to the old one and keep the old values.
