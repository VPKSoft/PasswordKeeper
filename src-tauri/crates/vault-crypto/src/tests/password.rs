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

//! The master password, the account key and the recovery key.

use super::id;
use crate::{
    derive_password_keys, AccountKey, DerivedKeys, Error, KdfParams, RecoveryKey, UserKey,
    UserKeyPair,
};

fn derive(password: &str, account_key: &AccountKey, salt: u8) -> DerivedKeys {
    derive_password_keys(
        password,
        account_key,
        &[salt; 32],
        KdfParams::new(64 * 1024, 3, 4).unwrap(),
    )
    .unwrap()
}

#[test]
fn the_password_the_account_key_and_the_salt_all_matter() {
    let account_key = AccountKey::generate().unwrap();
    let user_key = UserKey::generate(id(1)).unwrap();
    let keys = derive("password", &account_key, 1);
    let wrapped = user_key.wrap(&keys.wrapping_key).unwrap();

    let same = derive("password", &account_key, 1);
    assert_eq!(same.auth_key.as_bytes(), keys.auth_key.as_bytes());
    let opened = UserKey::unwrap(id(1), &same.wrapping_key, &wrapped).unwrap();
    assert_eq!(opened.key.as_bytes(), user_key.key.as_bytes());
    assert!(
        UserKey::unwrap(id(2), &same.wrapping_key, &wrapped).is_err(),
        "another user"
    );

    for other in [
        derive("Password", &account_key, 1),
        derive("password", &AccountKey::generate().unwrap(), 1),
        derive("password", &account_key, 2),
    ] {
        assert_ne!(other.auth_key.as_bytes(), keys.auth_key.as_bytes());
        assert_eq!(
            UserKey::unwrap(id(1), &other.wrapping_key, &wrapped).unwrap_err(),
            Error::Decryption
        );
    }
}

#[test]
fn the_sign_in_key_does_not_open_anything() {
    let keys = RecoveryKey::generate().unwrap().derive_keys().unwrap();
    assert_ne!(keys.auth_key.as_bytes(), keys.wrapping_key.key.as_bytes());
}

#[test]
fn the_same_letters_in_another_encoding_give_the_same_keys() {
    let account_key = AccountKey::generate().unwrap();
    let composed = derive("p\u{e4}ssi", &account_key, 1);
    let decomposed = derive("pa\u{308}ssi", &account_key, 1);
    assert_eq!(composed.auth_key.as_bytes(), decomposed.auth_key.as_bytes());
}

#[test]
fn an_empty_password_is_refused() {
    let account_key = AccountKey::generate().unwrap();
    let result = derive_password_keys("", &account_key, &[1; 32], KdfParams::DEFAULT);
    assert_eq!(result.unwrap_err(), Error::EmptyPassword);
}

#[test]
fn weak_and_heavy_settings_are_refused() {
    let default = KdfParams::DEFAULT;
    assert_eq!(
        KdfParams::new(
            default.memory_kib(),
            default.iterations(),
            default.parallelism()
        ),
        Ok(default)
    );
    for (memory, iterations, parallelism) in [
        (65_535, 3, 4),
        (65_536, 2, 4),
        (65_536, 3, 0),
        (u32::MAX, 3, 4),
        (65_536, u32::MAX, 4),
        (65_536, 3, 17),
    ] {
        assert_eq!(
            KdfParams::new(memory, iterations, parallelism),
            Err(Error::KdfParams)
        );
    }
}

#[test]
fn the_recovery_key_opens_the_user_key() {
    let user_key = UserKey::generate(id(1)).unwrap();
    let recovery_key = RecoveryKey::generate().unwrap();
    let wrapped = user_key
        .wrap(&recovery_key.derive_keys().unwrap().wrapping_key)
        .unwrap();

    let typed = RecoveryKey::from_text(&recovery_key.to_text()).unwrap();
    let opened =
        UserKey::unwrap(id(1), &typed.derive_keys().unwrap().wrapping_key, &wrapped).unwrap();
    assert_eq!(opened.key.as_bytes(), user_key.key.as_bytes());

    let other = RecoveryKey::generate().unwrap().derive_keys().unwrap();
    assert!(UserKey::unwrap(id(1), &other.wrapping_key, &wrapped).is_err());
}

#[test]
fn typed_keys_allow_small_differences_but_not_mistakes() {
    let key = RecoveryKey::generate().unwrap();
    let text = key.to_text();
    assert_eq!(text.len(), 66);

    let relaxed = text
        .to_lowercase()
        .replace('-', " ")
        .replace('0', "o")
        .replace('1', "l");
    let typed = RecoveryKey::from_text(&relaxed).unwrap();
    assert_eq!(*typed.to_text(), *text);

    for index in 4..text.len() {
        let old = &text[index..=index];
        if old != "-" {
            let mut wrong = text.to_string();
            wrong.replace_range(index..=index, if old == "7" { "8" } else { "7" });
            assert_eq!(
                RecoveryKey::from_text(&wrong).unwrap_err(),
                Error::InvalidKeyText
            );
        }
    }
    for wrong in ["", "PKR", &text[..65], &format!("{}0", *text), "PKR-\u{e4}"] {
        assert_eq!(
            RecoveryKey::from_text(wrong).unwrap_err(),
            Error::InvalidKeyText
        );
    }
    assert!(
        AccountKey::from_text(&text).is_err(),
        "a recovery key is not an account key"
    );
    assert!(AccountKey::from_text(&text.replace("PKR", "PKA")).is_err());
}

#[test]
fn private_keys_open_with_the_user_key() {
    let user_key = UserKey::generate(id(1)).unwrap();
    let pair = UserKeyPair::generate(id(1), 2).unwrap();
    let wrapped = pair.wrap(&user_key).unwrap();

    assert_eq!(
        UserKeyPair::unwrap(&user_key, 2, &wrapped)
            .unwrap()
            .public_keys(),
        pair.public_keys()
    );
    assert!(
        UserKeyPair::unwrap(&user_key, 1, &wrapped).is_err(),
        "another version"
    );
    assert!(UserKeyPair::unwrap(&UserKey::generate(id(1)).unwrap(), 2, &wrapped).is_err());
    assert!(
        pair.wrap(&UserKey::generate(id(9)).unwrap()).is_err(),
        "the key of another user"
    );
}

#[test]
fn secrets_are_not_printed() {
    let key = AccountKey::generate().unwrap();
    assert_eq!(format!("{key:?}"), "AccountKey(Secret(..))");
}
