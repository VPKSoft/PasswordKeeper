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

//! Entries, directory properties, settings and the formats under them.

use super::{directory, id, user};
use crate::{
    aead, ensure_not_older, open_directory_properties, open_entry, open_settings,
    padding::{pad, unpad},
    seal_directory_properties, seal_entry, seal_settings, Error, UserKey,
};

#[test]
fn an_entry_opens_with_the_same_data() {
    let (key, author) = (directory(1), user(2));
    for content in [&b""[..], b"{\"password\":\"\xC3\xA4\"}", &[7; 100_000]] {
        let sealed = seal_entry(&key, id(3), 4, content, &author).unwrap();
        assert_eq!(
            *open_entry(&key, id(3), 4, &sealed, author.public_keys()).unwrap(),
            content
        );
    }
}

#[test]
fn every_changed_byte_of_an_entry_is_noticed() {
    let (key, author) = (directory(1), user(2));
    let sealed = seal_entry(&key, id(3), 4, b"content", &author).unwrap();
    let open = |changed| open_entry(&key, id(3), 4, &changed, author.public_keys());

    for index in 0..sealed.wrapped_key.len() {
        let mut changed = sealed.clone();
        changed.wrapped_key[index] ^= 1;
        assert!(open(changed).is_err());
    }
    for index in 0..sealed.content.len() {
        let mut changed = sealed.clone();
        changed.content[index] ^= 1;
        assert!(open(changed).is_err());
    }
    for index in 0..sealed.signature.len() {
        let mut changed = sealed.clone();
        changed.signature[index] ^= 1;
        assert_eq!(open(changed).unwrap_err(), Error::Signature);
    }
}

#[test]
fn an_entry_opens_only_where_it_belongs() {
    let (key, author, other) = (directory(1), user(2), user(9));
    let sealed = seal_entry(&key, id(3), 4, b"content", &author).unwrap();
    let public = author.public_keys();

    assert!(
        open_entry(&key, id(8), 4, &sealed, public).is_err(),
        "another entry"
    );
    assert!(
        open_entry(&key, id(3), 5, &sealed, public).is_err(),
        "an old revision shown as a new one"
    );
    assert!(
        open_entry(&key, id(3), 3, &sealed, public).is_err(),
        "a new revision shown as an old one"
    );
    assert!(
        open_entry(&key.rotate().unwrap(), id(3), 4, &sealed, public).is_err(),
        "another key version"
    );
    assert!(
        open_entry(&directory(7), id(3), 4, &sealed, public).is_err(),
        "another directory"
    );
    assert!(
        open_entry(&key, id(3), 4, &sealed, other.public_keys()).is_err(),
        "another author"
    );

    let mut moved = key.clone();
    moved.directory_id = id(7);
    assert!(
        open_entry(&moved, id(3), 4, &sealed, public).is_err(),
        "the same key, another directory"
    );
}

#[test]
fn parts_of_two_revisions_can_not_be_mixed() {
    let (key, author) = (directory(1), user(2));
    let old = seal_entry(&key, id(3), 4, b"old", &author).unwrap();
    let new = seal_entry(&key, id(3), 5, b"new", &author).unwrap();
    let mut mixed = new.clone();
    mixed.content.clone_from(&old.content);
    assert_eq!(
        open_entry(&key, id(3), 5, &mixed, author.public_keys()).unwrap_err(),
        Error::Signature
    );
}

#[test]
fn encryption_alone_also_ties_data_to_its_place() {
    let sealed = aead::seal(&[1; 32], b"here", b"content").unwrap();
    assert_eq!(
        aead::open(&[1; 32], b"there", &sealed).unwrap_err(),
        Error::Decryption
    );
}

#[test]
fn every_save_uses_new_keys() {
    let (key, author) = (directory(1), user(2));
    let first = seal_entry(&key, id(3), 4, b"content", &author).unwrap();
    let second = seal_entry(&key, id(3), 4, b"content", &author).unwrap();
    assert_ne!(first.wrapped_key, second.wrapped_key);
    assert_ne!(first.content, second.content);
}

#[test]
fn older_revisions_are_refused() {
    assert_eq!(ensure_not_older(5, 4), Err(Error::OlderRevision));
    assert_eq!(ensure_not_older(5, 5), Ok(()));
    assert_eq!(ensure_not_older(5, 6), Ok(()));
}

#[test]
fn directory_properties_are_tied_to_the_directory_revision_and_author() {
    let (key, author) = (directory(1), user(2));
    let sealed = seal_directory_properties(&key, 3, b"Work", &author).unwrap();
    let public = author.public_keys();

    assert_eq!(
        *open_directory_properties(&key, 3, &sealed, public).unwrap(),
        b"Work"
    );
    assert!(open_directory_properties(&key, 4, &sealed, public).is_err());
    assert!(open_directory_properties(&directory(7), 3, &sealed, public).is_err());
    assert!(open_directory_properties(&key, 3, &sealed, user(9).public_keys()).is_err());
}

#[test]
fn settings_are_tied_to_the_user_and_revision() {
    let key = UserKey::generate(id(1)).unwrap();
    let sealed = seal_settings(&key, 2, b"{}").unwrap();

    assert_eq!(*open_settings(&key, 2, &sealed).unwrap(), b"{}");
    assert_eq!(
        open_settings(&key, 3, &sealed).unwrap_err(),
        Error::Decryption
    );
    assert!(open_settings(&UserKey::generate(id(1)).unwrap(), 2, &sealed).is_err());
}

#[test]
fn encryption_alone_also_notices_every_changed_byte() {
    let sealed = aead::seal(&[1; 32], b"here", b"content").unwrap();
    for index in 0..sealed.len() {
        let mut changed = sealed.clone();
        changed[index] ^= 1;
        assert!(
            aead::open(&[1; 32], b"here", &changed).is_err(),
            "byte {index}"
        );
    }
}

#[test]
fn malformed_data_gives_an_error() {
    let sealed = aead::seal(&[1; 32], b"", b"content").unwrap();
    for len in 0..sealed.len() {
        assert!(aead::open(&[1; 32], b"", &sealed[..len]).is_err());
    }
    let mut newer = sealed;
    newer[0] = 2;
    assert_eq!(
        aead::open(&[1; 32], b"", &newer).unwrap_err(),
        Error::UnsupportedVersion
    );
}

#[test]
fn padding_hides_the_exact_length() {
    for (len, expected) in [
        (0, 256),
        (252, 256),
        (253, 512),
        (2_044, 2_048),
        (2_045, 2_560),
        (10_000, 10_240),
    ] {
        let padded = pad(&vec![1; len]).unwrap();
        assert_eq!(padded.len(), expected, "{len} bytes");
        assert_eq!(*unpad(&padded).unwrap(), vec![1; len]);
    }
    assert!(unpad(&[]).is_err());
    assert!(unpad(&[0, 0, 0, 9, 1]).is_err(), "too short");
    assert!(
        unpad(&[0, 0, 0, 1, 1, 1]).is_err(),
        "something hidden in the padding"
    );
}
