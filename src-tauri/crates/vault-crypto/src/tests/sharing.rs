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

//! Sharing directories and groups, permissions and removing access.

use super::{directory, id, user};
use crate::{
    message::Message, open_directory_key, open_entry, open_group_key, seal_entry,
    share_directory_key, share_group_key, sign_membership, sign_permission, verify_membership,
    verify_permission, Error, GroupKeyPair, GroupPublicKey, KeyDigest, Membership, Permission,
    PermissionGrant, PrivateRecipient, PublicRecipient, RecipientId, UserKeyPair, UserPublicKeys,
};

/// Made up but always the same, as most tests are about something else.
fn history() -> KeyDigest {
    digest(b"history")
}

fn digest(text: &[u8]) -> KeyDigest {
    KeyDigest::new(Message::new("test").bytes(text))
}

#[test]
fn a_directory_is_shared_with_a_user() {
    let (owner, member, outsider) = (user(1), user(2), user(3));
    let key = directory(5);
    let share = share_directory_key(
        &key,
        PublicRecipient::User(member.public_keys()),
        &owner,
        Some(&history()),
    )
    .unwrap();
    let open = |pair, signer: &UserKeyPair| {
        open_directory_key(
            &share,
            id(5),
            1,
            PrivateRecipient::User(pair),
            signer.public_keys(),
            Some(&history()),
        )
    };

    let entry = seal_entry(&key, id(6), 1, b"content", &owner).unwrap();
    let opened = open(&member, &owner).unwrap();
    assert_eq!(
        *open_entry(&opened, id(6), 1, &entry, owner.public_keys()).unwrap(),
        b"content"
    );

    assert!(open(&outsider, &owner).is_err(), "another recipient");
    assert_eq!(
        open(&member, &outsider).unwrap_err(),
        Error::Signature,
        "another signer"
    );
}

#[test]
fn a_shared_key_can_not_be_changed_or_used_elsewhere() {
    let (owner, member) = (user(1), user(2));
    let recipient = PrivateRecipient::User(&member);
    let share = share_directory_key(
        &directory(5),
        PublicRecipient::User(member.public_keys()),
        &owner,
        Some(&history()),
    )
    .unwrap();

    assert!(
        open_directory_key(
            &share,
            id(6),
            1,
            recipient,
            owner.public_keys(),
            Some(&history())
        )
        .is_err(),
        "another directory"
    );
    assert!(
        open_directory_key(
            &share,
            id(5),
            2,
            recipient,
            owner.public_keys(),
            Some(&history())
        )
        .is_err(),
        "another version"
    );

    for index in 0..share.wrapped_key.len() {
        let mut changed = share.clone();
        changed.wrapped_key[index] ^= 1;
        assert!(open_directory_key(
            &changed,
            id(5),
            1,
            recipient,
            owner.public_keys(),
            Some(&history())
        )
        .is_err());
    }
    let mut empty = share;
    empty.wrapped_key.clear();
    assert!(open_directory_key(
        &empty,
        id(5),
        1,
        recipient,
        owner.public_keys(),
        Some(&history())
    )
    .is_err());
}

#[test]
fn members_of_a_group_open_its_directories() {
    let (manager, member, outsider) = (user(1), user(2), user(3));
    let group = GroupKeyPair::generate(id(4)).unwrap();
    let public = group.public_key(&manager).unwrap();
    let group_share = share_group_key(&group, member.public_keys(), &manager, &history()).unwrap();
    let key = directory(5);
    let directory_share = share_directory_key(
        &key,
        PublicRecipient::Group(&public),
        &manager,
        Some(&history()),
    )
    .unwrap();

    let opened_group = open_group_key(
        &group_share,
        &public,
        &member,
        manager.public_keys(),
        &history(),
    )
    .unwrap();
    let opened = open_directory_key(
        &directory_share,
        id(5),
        1,
        PrivateRecipient::Group(&opened_group),
        manager.public_keys(),
        Some(&history()),
    )
    .unwrap();
    assert_eq!(opened.key.as_bytes(), key.key.as_bytes());

    assert!(open_group_key(
        &group_share,
        &public,
        &outsider,
        manager.public_keys(),
        &history()
    )
    .is_err());
    let recipient = PrivateRecipient::User(&member);
    assert!(open_directory_key(
        &directory_share,
        id(5),
        1,
        recipient,
        manager.public_keys(),
        Some(&history())
    )
    .is_err());
}

#[test]
fn a_group_key_must_match_the_public_key() {
    let (manager, member) = (user(1), user(2));
    let group = GroupKeyPair::generate(id(4)).unwrap();
    let imposter = GroupKeyPair::generate(id(4)).unwrap();
    let share = share_group_key(&imposter, member.public_keys(), &manager, &history()).unwrap();
    let public = group.public_key(&manager).unwrap();
    let result = open_group_key(&share, &public, &member, manager.public_keys(), &history());
    assert_eq!(result.unwrap_err(), Error::InvalidPublicKey);
}

#[test]
fn a_removed_user_can_not_open_what_is_saved_later() {
    let (owner, removed, remaining) = (user(1), user(2), user(3));
    let old_key = directory(5);
    let old_share = share_directory_key(
        &old_key,
        PublicRecipient::User(removed.public_keys()),
        &owner,
        Some(&history()),
    )
    .unwrap();
    let removed_key = open_directory_key(
        &old_share,
        id(5),
        1,
        PrivateRecipient::User(&removed),
        owner.public_keys(),
        Some(&history()),
    )
    .unwrap();

    let new_key = old_key.rotate().unwrap();
    let new_share = share_directory_key(
        &new_key,
        PublicRecipient::User(remaining.public_keys()),
        &owner,
        Some(&history()),
    )
    .unwrap();
    let entry = seal_entry(&new_key, id(6), 2, b"new password", &owner).unwrap();

    assert!(open_entry(&removed_key, id(6), 2, &entry, owner.public_keys()).is_err());
    let recipient = PrivateRecipient::User(&removed);
    assert!(open_directory_key(
        &new_share,
        id(5),
        2,
        recipient,
        owner.public_keys(),
        Some(&history())
    )
    .is_err());

    let mut guessed = removed_key;
    guessed.version = 2;
    assert_eq!(
        open_entry(&guessed, id(6), 2, &entry, owner.public_keys()).unwrap_err(),
        Error::Decryption
    );

    let recipient = PrivateRecipient::User(&remaining);
    let opened = open_directory_key(
        &new_share,
        id(5),
        2,
        recipient,
        owner.public_keys(),
        Some(&history()),
    )
    .unwrap();
    assert_eq!(
        *open_entry(&opened, id(6), 2, &entry, owner.public_keys()).unwrap(),
        b"new password"
    );
}

#[test]
fn a_removed_member_can_not_open_what_the_group_gets_later() {
    let (manager, removed) = (user(1), user(2));
    let old_group = GroupKeyPair::generate(id(4)).unwrap();
    let new_group = old_group.rotate().unwrap();
    let public = new_group.public_key(&manager).unwrap();
    let share = share_directory_key(
        &directory(5),
        PublicRecipient::Group(&public),
        &manager,
        Some(&history()),
    )
    .unwrap();

    let recipient = PrivateRecipient::Group(&old_group);
    assert!(open_directory_key(
        &share,
        id(5),
        1,
        recipient,
        manager.public_keys(),
        Some(&history())
    )
    .is_err());
    let recipient = PrivateRecipient::User(&removed);
    assert!(open_directory_key(
        &share,
        id(5),
        1,
        recipient,
        manager.public_keys(),
        Some(&history())
    )
    .is_err());
    assert_eq!(new_group.version(), 2);
}

#[test]
fn permissions_can_not_be_changed_or_brought_back() {
    let (owner, other) = (user(1), user(2));
    let grant = PermissionGrant {
        directory_id: id(5),
        directory_key_version: 1,
        recipient: RecipientId::User(id(2)),
        recipient_keys: digest(b"keys"),
        permission: Permission::Read,
    };
    let signature = sign_permission(&grant, &owner);
    assert_eq!(
        verify_permission(&grant, owner.public_keys(), &signature),
        Ok(())
    );

    for changed in [
        PermissionGrant {
            permission: Permission::Manage,
            ..grant
        },
        PermissionGrant {
            recipient: RecipientId::User(id(3)),
            ..grant
        },
        PermissionGrant {
            recipient: RecipientId::Group(id(2)),
            ..grant
        },
        PermissionGrant {
            recipient: RecipientId::GroupKey(id(2), 1),
            ..grant
        },
        PermissionGrant {
            recipient_keys: digest(b"other keys"),
            ..grant
        },
        PermissionGrant {
            directory_id: id(6),
            ..grant
        },
        PermissionGrant {
            directory_key_version: 2,
            ..grant
        },
    ] {
        assert_eq!(
            verify_permission(&changed, owner.public_keys(), &signature),
            Err(Error::Signature)
        );
    }
    assert_eq!(
        verify_permission(&grant, other.public_keys(), &signature),
        Err(Error::Signature)
    );
    assert!(Permission::Read < Permission::Write && Permission::Write < Permission::Manage);
}

#[test]
fn public_keys_belong_to_one_user_and_version() {
    let pair = user(1);
    let keys = pair.public_keys();
    let other = user(2);
    let verify = |user, version, kem, signing: &[u8]| {
        UserPublicKeys::verify(id(user), version, kem, signing, keys.signature())
    };

    assert_eq!(
        verify(1, 1, keys.kem_public_key(), keys.signing_public_key()).as_ref(),
        Ok(keys)
    );
    assert_eq!(
        verify(2, 1, keys.kem_public_key(), keys.signing_public_key()),
        Err(Error::Signature)
    );
    assert_eq!(
        verify(1, 2, keys.kem_public_key(), keys.signing_public_key()),
        Err(Error::Signature)
    );
    let swapped = other.public_keys().kem_public_key();
    assert_eq!(
        verify(1, 1, swapped, keys.signing_public_key()),
        Err(Error::Signature)
    );
    assert_eq!(
        verify(1, 1, &[0; 5], keys.signing_public_key()),
        Err(Error::InvalidPublicKey)
    );
    assert_eq!(
        verify(1, 1, keys.kem_public_key(), &[0; 5]),
        Err(Error::InvalidPublicKey)
    );
    let mut weak = [0; 32];
    weak[0] = 1;
    assert_eq!(
        verify(1, 1, keys.kem_public_key(), &weak),
        Err(Error::InvalidPublicKey)
    );
}

#[test]
fn group_public_keys_are_signed_by_their_creator() {
    let (manager, other) = (user(1), user(2));
    let key = GroupKeyPair::generate(id(4))
        .unwrap()
        .public_key(&manager)
        .unwrap();
    let verify = |group, version, creator: &UserKeyPair| {
        GroupPublicKey::verify(
            id(group),
            version,
            key.kem_public_key(),
            creator.public_keys(),
            key.signature(),
        )
    };
    assert_eq!(verify(4, 1, &manager).as_ref(), Ok(&key));
    assert_eq!(verify(5, 1, &manager), Err(Error::Signature));
    assert_eq!(verify(4, 2, &manager), Err(Error::Signature));
    assert_eq!(verify(4, 1, &other), Err(Error::Signature));
}

#[test]
fn fingerprints_differ_between_users_and_keys() {
    let first = user(1);
    let fingerprint = first.public_keys().fingerprint();
    assert_eq!(fingerprint.len(), 47);
    assert_eq!(fingerprint, first.public_keys().fingerprint());
    assert_ne!(fingerprint, user(1).public_keys().fingerprint());
}

#[test]
fn memberships_can_not_be_changed_or_brought_back() {
    let (manager, other) = (user(1), user(2));
    let membership = Membership {
        group_id: id(4),
        group_key_version: 2,
        user_id: id(3),
        user_keys: digest(b"keys"),
        is_manager: false,
    };
    let signature = sign_membership(&membership, &manager);
    assert_eq!(
        verify_membership(&membership, manager.public_keys(), &signature),
        Ok(())
    );

    for changed in [
        Membership {
            group_id: id(5),
            ..membership
        },
        Membership {
            group_key_version: 3,
            ..membership
        },
        Membership {
            user_id: id(2),
            ..membership
        },
        Membership {
            user_keys: digest(b"other keys"),
            ..membership
        },
        Membership {
            is_manager: true,
            ..membership
        },
    ] {
        assert_eq!(
            verify_membership(&changed, manager.public_keys(), &signature),
            Err(Error::Signature)
        );
    }
    assert_eq!(
        verify_membership(&membership, other.public_keys(), &signature),
        Err(Error::Signature)
    );
}

#[test]
fn a_shared_key_tells_who_created_it() {
    let (owner, member, other) = (user(1), user(2), user(3));
    let of = |previous, version, creator: &UserKeyPair| {
        KeyDigest::of_directory(previous, id(5), version, creator.public_keys())
    };
    let first = of(None, 1, &owner);
    let history = of(Some(&first), 2, &member);
    let key = directory(5).rotate().unwrap();
    let recipient = PublicRecipient::User(member.public_keys());
    let share = share_directory_key(&key, recipient, &owner, Some(&history)).unwrap();
    let open = |history: Option<KeyDigest>| {
        let recipient = PrivateRecipient::User(&member);
        open_directory_key(
            &share,
            id(5),
            2,
            recipient,
            owner.public_keys(),
            history.as_ref(),
        )
    };
    assert!(open(Some(history)).is_ok());
    // The same user with other keys
    let imposter = user(1);
    for wrong in [
        None,
        Some(first),
        Some(of(None, 2, &member)),
        Some(of(Some(&first), 2, &other)),
        Some(of(Some(&of(None, 1, &other)), 2, &member)),
        Some(of(Some(&of(None, 1, &imposter)), 2, &member)),
    ] {
        assert_eq!(open(wrong).unwrap_err(), Error::Signature);
    }
}

#[test]
fn a_shared_group_key_tells_who_created_it() {
    let (manager, member) = (user(1), user(2));
    let pair = GroupKeyPair::generate(id(4)).unwrap();
    let public = pair.public_key(&manager).unwrap();
    let history = KeyDigest::of_group(None, &public, manager.public_keys());
    let share = share_group_key(&pair, member.public_keys(), &manager, &history).unwrap();
    let open = |history: KeyDigest| {
        let signer = manager.public_keys();
        open_group_key(&share, &public, &member, signer, &history)
    };
    assert!(open(history).is_ok());
    let other_key = GroupKeyPair::generate(id(4)).unwrap();
    let other_key = other_key.public_key(&manager).unwrap();
    for wrong in [
        KeyDigest::of_group(None, &public, member.public_keys()),
        KeyDigest::of_group(None, &public, user(1).public_keys()),
        KeyDigest::of_group(Some(&history), &public, manager.public_keys()),
        KeyDigest::of_group(None, &other_key, manager.public_keys()),
    ] {
        assert_eq!(open(wrong).unwrap_err(), Error::Signature);
    }
}
