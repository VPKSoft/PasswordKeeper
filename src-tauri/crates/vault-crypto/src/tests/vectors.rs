/*
MIT License

Copyright (c) 2026 Petteri Kautonen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

//! Fixed values that must open forever. If one of these tests fails, existing data has become
//! unreadable: after the first release, add a new format version instead of changing the values.
//!
//! `tests/verify_vectors.py` checks the same values without using this library.

use super::id;
use crate::{
    derive_password_keys, open_directory_key, open_directory_properties, open_entry,
    open_group_key, open_settings, seal_directory_properties, seal_entry, seal_settings,
    share_directory_key, share_group_key, sign_membership, sign_permission, verify_membership,
    verify_permission, AccountKey, DirectoryKey, GroupKeyPair, GroupPublicKey, KdfParams,
    KeyDigest, KeyShare, Membership, Permission, PermissionGrant, PrivateRecipient,
    PublicRecipient, RecipientId, RecoveryKey, SealedContent, SealedEntry, UserKey, UserKeyPair,
    UserPublicKeys,
};
use serde_json::{json, Value};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors.json");
const PASSWORD: &str = "Correct horse p\u{e4}ssword \u{fb01}";
const CONTENT: &[u8] = "{\"name\":\"Example \u{e4}\",\"password\":\"made up\"}".as_bytes();
const SALT: [u8; 32] = [0x5A; 32];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(value: &Value) -> Vec<u8> {
    let text = value.as_str().unwrap();
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn share(value: &Value) -> KeyShare {
    KeyShare {
        wrapped_key: bytes(&value["wrapped_key"]),
        signature: bytes(&value["signature"]).try_into().unwrap(),
    }
}

fn directory_history(creator: &UserPublicKeys) -> KeyDigest {
    KeyDigest::of_directory(None, id(5), 1, creator)
}

fn grant(recipient_keys: KeyDigest) -> PermissionGrant {
    PermissionGrant {
        directory_id: id(5),
        directory_key_version: 1,
        recipient: RecipientId::Group(id(4)),
        recipient_keys,
        permission: Permission::Write,
    }
}

fn group_key_grant(recipient_keys: KeyDigest) -> PermissionGrant {
    PermissionGrant {
        recipient: RecipientId::GroupKey(id(4), 3),
        ..grant(recipient_keys)
    }
}

fn membership(user_keys: KeyDigest) -> Membership {
    Membership {
        group_id: id(4),
        group_key_version: 3,
        user_id: id(2),
        user_keys,
        is_manager: true,
    }
}

#[test]
fn fixed_values_still_open() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(FILE).unwrap()).unwrap();
    let text = |name: &str| v[name].as_str().unwrap();

    let account_key = AccountKey::from_text(text("account_key")).unwrap();
    let params = KdfParams::new(64 * 1024, 3, 4).unwrap();
    let keys = derive_password_keys(PASSWORD, &account_key, &SALT, params).unwrap();
    assert_eq!(hex(keys.auth_key.as_bytes()), text("auth_key"));
    let user_key =
        UserKey::unwrap(id(1), &keys.wrapping_key, &bytes(&v["wrapped_user_key"])).unwrap();

    let recovery_keys = RecoveryKey::from_text(text("recovery_key"))
        .unwrap()
        .derive_keys()
        .unwrap();
    assert_eq!(
        hex(recovery_keys.auth_key.as_bytes()),
        text("recovery_auth_key")
    );
    let recovered = UserKey::unwrap(
        id(1),
        &recovery_keys.wrapping_key,
        &bytes(&v["recovery_wrapped_user_key"]),
    )
    .unwrap();
    assert_eq!(recovered.key.as_bytes(), user_key.key.as_bytes());

    let owner = UserKeyPair::unwrap(&user_key, 1, &bytes(&v["wrapped_private_keys"])).unwrap();
    let public = owner.public_keys();
    assert_eq!(hex(public.kem_public_key()), text("kem_public_key"));
    assert_eq!(hex(public.signing_public_key()), text("signing_public_key"));
    assert_eq!(hex(public.signature()), text("public_keys_signature"));
    assert_eq!(public.fingerprint(), text("fingerprint"));

    let group = GroupPublicKey::verify(
        id(4),
        1,
        &bytes(&v["group_public_key"]),
        public,
        &bytes(&v["group_public_key_signature"]),
    )
    .unwrap();
    let group_history = KeyDigest::of_group(None, &group, public);
    let group_pair = open_group_key(
        &share(&v["group_key_share"]),
        &group,
        &owner,
        public,
        &group_history,
    )
    .unwrap();
    let recipient = PrivateRecipient::Group(&group_pair);
    let key = open_directory_key(
        &share(&v["directory_key_share"]),
        id(5),
        1,
        recipient,
        public,
        Some(&directory_history(public)),
    )
    .unwrap();

    let entry = SealedEntry {
        wrapped_key: bytes(&v["entry"]["wrapped_key"]),
        content: bytes(&v["entry"]["content"]),
        signature: bytes(&v["entry"]["signature"]).try_into().unwrap(),
    };
    assert_eq!(
        *open_entry(&key, id(6), 7, &entry, public).unwrap(),
        CONTENT
    );
    let properties = SealedContent {
        content: bytes(&v["properties"]["content"]),
        signature: bytes(&v["properties"]["signature"]).try_into().unwrap(),
    };
    assert_eq!(
        *open_directory_properties(&key, 2, &properties, public).unwrap(),
        b"Work"
    );
    assert_eq!(
        *open_settings(&user_key, 3, &bytes(&v["settings"])).unwrap(),
        b"{}"
    );
    assert_eq!(
        verify_permission(
            &grant(group_history),
            public,
            &bytes(&v["permission_signature"])
        ),
        Ok(())
    );
    let signature = bytes(&v["group_key_permission_signature"]);
    assert_eq!(
        verify_permission(&group_key_grant(group_history), public, &signature),
        Ok(())
    );
    assert_eq!(
        verify_membership(
            &membership(public.digest()),
            public,
            &bytes(&v["membership_signature"])
        ),
        Ok(())
    );
}

/// Makes the file again. Only needed for a new format version.
#[test]
#[ignore = "replaces the fixed values"]
fn generate_vectors() {
    let account_key = AccountKey::generate().unwrap();
    let recovery_key = RecoveryKey::generate().unwrap();
    let keys = derive_password_keys(
        PASSWORD,
        &account_key,
        &SALT,
        KdfParams::new(64 * 1024, 3, 4).unwrap(),
    )
    .unwrap();
    let recovery_keys = recovery_key.derive_keys().unwrap();
    let user_key = UserKey::generate(id(1)).unwrap();
    let owner = UserKeyPair::generate(id(1), 1).unwrap();
    let public = owner.public_keys();
    let group = GroupKeyPair::generate(id(4)).unwrap();
    let group_public = group.public_key(&owner).unwrap();
    let group_history = KeyDigest::of_group(None, &group_public, public);
    let key = DirectoryKey::generate(id(5)).unwrap();
    let group_share = share_group_key(&group, public, &owner, &group_history).unwrap();
    let directory_share = share_directory_key(
        &key,
        PublicRecipient::Group(&group_public),
        &owner,
        Some(&directory_history(public)),
    )
    .unwrap();
    let entry = seal_entry(&key, id(6), 7, CONTENT, &owner).unwrap();
    let properties = seal_directory_properties(&key, 2, b"Work", &owner).unwrap();

    let vectors = json!({
        "comment": "Made-up values. See src/tests/vectors.rs",
        "password": PASSWORD,
        "account_key": *account_key.to_text(),
        "auth_key": hex(keys.auth_key.as_bytes()),
        "wrapped_user_key": hex(&user_key.wrap(&keys.wrapping_key).unwrap()),
        "recovery_key": *recovery_key.to_text(),
        "recovery_auth_key": hex(recovery_keys.auth_key.as_bytes()),
        "recovery_wrapped_user_key": hex(&user_key.wrap(&recovery_keys.wrapping_key).unwrap()),
        "wrapped_private_keys": hex(&owner.wrap(&user_key).unwrap()),
        "kem_public_key": hex(public.kem_public_key()),
        "signing_public_key": hex(public.signing_public_key()),
        "public_keys_signature": hex(public.signature()),
        "fingerprint": public.fingerprint(),
        "group_public_key": hex(group_public.kem_public_key()),
        "group_public_key_signature": hex(group_public.signature()),
        "group_key_share": {
            "wrapped_key": hex(&group_share.wrapped_key),
            "signature": hex(&group_share.signature),
        },
        "directory_key_share": {
            "wrapped_key": hex(&directory_share.wrapped_key),
            "signature": hex(&directory_share.signature),
        },
        "entry": {
            "wrapped_key": hex(&entry.wrapped_key),
            "content": hex(&entry.content),
            "signature": hex(&entry.signature),
        },
        "properties": { "content": hex(&properties.content), "signature": hex(&properties.signature) },
        "settings": hex(&seal_settings(&user_key, 3, b"{}").unwrap()),
        "permission_signature": hex(&sign_permission(&grant(group_history), &owner)),
        "group_key_permission_signature": hex(&sign_permission(&group_key_grant(group_history), &owner)),
        "membership_signature": hex(&sign_membership(&membership(public.digest()), &owner)),
    });
    std::fs::write(FILE, serde_json::to_string_pretty(&vectors).unwrap() + "\n").unwrap();
}
