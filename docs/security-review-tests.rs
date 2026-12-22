// Proofs of concept for docs/security-review.md.
// To run: append this to src-tauri/crates/server-client/src/sharing/tests.rs, then
//   cargo test -p server-client poc_ -- --nocapture
// They pass while the vulnerabilities are there, except the control test, which should always pass.

// ---- Security review proofs of concept ----

/// A shared directory of Alice. Bob can only read it, so nothing in it is signed by Bob.
fn poc_setup() -> (World, App, App, Uuid) {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let mut bob = world.add_user("bob");
    let id = world.create(&mut alice, true);
    let access = [
        (user(&alice), Permission::Manage),
        (user(&bob), Permission::Read),
    ];
    alice.give(&mut world, id, &access);
    alice.save(&mut world, id, "top secret");
    alice.sync(&world);
    bob.sync(&world);
    (world, alice, bob, id)
}

/// Replaces the public keys of a user with keys whose private half the server has.
fn swap_keys(world: &mut World, victim: &App) -> Vault {
    let fake = Vault::create(victim.id()).unwrap();
    let keys = fake.latest_pair().unwrap().public_keys().clone();
    world.user(victim).keys = vec![PublicKeys {
        version: 1,
        kem_public_key: Bytes(keys.kem_public_key().to_vec()),
        signing_public_key: Bytes(keys.signing_public_key().to_vec()),
        signature: Bytes(keys.signature().to_vec()),
    }];
    fake
}

fn server_reads(
    world: &mut World,
    id: Uuid,
    key: &vault_crypto::DirectoryKey,
    author: &vault_crypto::UserPublicKeys,
) -> String {
    let entry = world.entries.iter().find(|e| e.directory_id == id).unwrap().clone();
    let sealed = vault_crypto::SealedEntry {
        wrapped_key: entry.wrapped_key.unwrap().0,
        content: entry.content.unwrap().0,
        signature: entry.signature.0.as_slice().try_into().unwrap(),
    };
    let text = vault_crypto::open_entry(key, entry.id, entry.revision, &sealed, author).unwrap();
    String::from_utf8(text.to_vec()).unwrap()
}

#[test]
fn poc_a1_server_gets_directory_key_through_upkeep() {
    let (mut world, mut alice, bob, id) = poc_setup();
    let fake = swap_keys(&mut world, &bob);
    // The server "loses" Bob's copy of the key, so it looks like Bob has not got it yet
    world.directory(id).keys.retain(|(who, _)| *who != bob.id());

    // Control: the device that has already seen Bob's keys refuses
    assert_eq!(alice.keep_up(&mut world), 0);

    // A device of Alice that has not seen Bob's keys shares by itself, without any question
    let mut fresh = alice.on_new_device();
    assert_eq!(fresh.keep_up(&mut world), 1);
    let shared = world
        .directory(id)
        .keys
        .iter()
        .find(|(who, _)| *who == bob.id())
        .map(|(_, key)| key.clone())
        .unwrap();
    let author = alice.vault.latest_pair().unwrap().public_keys().clone();
    let key = vault_crypto::open_directory_key(
        &vault_crypto::KeyShare {
            wrapped_key: shared.wrapped_key.0.clone(),
            signature: shared.signature.0.as_slice().try_into().unwrap(),
        },
        id,
        shared.version,
        vault_crypto::PrivateRecipient::User(fake.latest_pair().unwrap()),
        &author,
    )
    .unwrap();
    let text = server_reads(&mut world, id, &key, &author);
    println!("POC-A1 the server reads: {text}");
    assert_eq!(text, "top secret");
}

#[test]
fn poc_a2_server_gets_group_private_key_through_upkeep() {
    let mut world = World::default();
    let mut alice = world.add_user("alice");
    let bob = world.add_user("bob");
    let group_id = world.create_group(&mut alice);
    alice.set_members(&mut world, group_id, &[(alice.id(), true), (bob.id(), false)]);
    let id = world.create(&mut alice, true);
    let access = [
        (user(&alice), Permission::Manage),
        (Recipient::Group(group_id), Permission::Read),
    ];
    alice.give(&mut world, id, &access);
    alice.save(&mut world, id, "group secret");
    alice.sync(&world);

    let fake = swap_keys(&mut world, &bob);
    let state = world.group(group_id);
    state.keys.retain(|(who, _)| *who != bob.id());
    state.info.keys[0].held_by.retain(|who| *who != bob.id());

    let mut fresh = alice.on_new_device();
    assert_eq!(fresh.keep_up(&mut world), 1);

    let author = alice.vault.latest_pair().unwrap().public_keys().clone();
    let state = world.group(group_id);
    let (_, share) = state.keys.iter().find(|(who, _)| *who == bob.id()).unwrap().clone();
    let info = &state.info.keys[0];
    let group_public = vault_crypto::GroupPublicKey::verify(
        group_id,
        1,
        &info.kem_public_key.0,
        &author,
        &info.signature.0,
    )
    .unwrap();
    let pair = vault_crypto::open_group_key(
        &vault_crypto::KeyShare {
            wrapped_key: share.wrapped_key.0.clone(),
            signature: share.signature.0.as_slice().try_into().unwrap(),
        },
        &group_public,
        fake.latest_pair().unwrap(),
        &author,
    )
    .unwrap();
    let (_, wrapped) = world
        .directory(id)
        .keys
        .iter()
        .find(|(who, _)| *who == group_id)
        .unwrap()
        .clone();
    let key = vault_crypto::open_directory_key(
        &vault_crypto::KeyShare {
            wrapped_key: wrapped.wrapped_key.0.clone(),
            signature: wrapped.signature.0.as_slice().try_into().unwrap(),
        },
        id,
        wrapped.version,
        vault_crypto::PrivateRecipient::Group(&pair),
        &author,
    )
    .unwrap();
    let text = server_reads(&mut world, id, &key, &author);
    println!("POC-A2 the server reads: {text}");
    assert_eq!(text, "group secret");
}

/// A writer who is removed, helped by the server, replaces an entry using the old key.
fn poc_d(hide_the_directory_first: bool, skip: u64) -> Result<Vec<Option<String>>> {
    let (mut world, mut alice, bob, id) = setup();
    let target = world
        .entries
        .iter()
        .find(|entry| entry.signed_by.user_id == alice.id())
        .unwrap()
        .clone();
    // Bob's app has the old key, and seals a new revision of Alice's entry that the server does not get yet
    let stale = bob
        .data
        .seal_changes(
            &bob.vault,
            &EntryChanges {
                saved: vec![EntryToSave {
                    id: Some(target.id.to_string()),
                    directory_id: id.to_string(),
                    revision: target.revision + skip,
                    content: "changed by bob after removal".to_owned(),
                }],
                deleted: Vec::new(),
            },
        )
        .unwrap();

    // Alice removes Bob and her app makes a new key
    alice.give(&mut world, id, &[(user(&alice), Permission::Manage)]);
    alice.keep_up(&mut world);
    assert_eq!(world.directory(id).sealed.key_version, 2);
    assert!(alice.texts().contains(&Some("from alice".to_owned())));

    if hide_the_directory_first {
        // One answer without the directory
        let mut answer = world.answer(alice.id());
        answer.directories.clear();
        answer.entries.clear();
        if let Some(access) = &mut answer.access {
            access.directories.clear();
        }
        alice.receive(answer).unwrap();
    }

    // The directory comes back, with Bob's revision in place of the entry
    for new in stale.into_iter().flat_map(|request| request.saved) {
        assert_eq!(new.key_version, 1);
        world.add_entry(SealedEntry {
            id: new.id,
            directory_id: new.directory_id,
            revision: new.revision,
            key_version: new.key_version,
            wrapped_key: Some(new.wrapped_key),
            content: Some(new.content),
            signature: new.signature,
            signed_by: bob.signer(),
            created_at: String::new(),
            saved_at: String::new(),
            deleted_at: None,
        });
    }
    let answer = world.answer(alice.id());
    alice.receive(answer)?;
    Ok(alice.texts())
}

#[test]
fn poc_d1_old_key_is_accepted_when_the_revision_number_is_reused() {
    let result = poc_d(false, 0);
    println!("POC-D1 same revision number: {:?}", result.as_ref().map_err(|e| e.code.clone()));
    assert!(result
        .unwrap()
        .contains(&Some("changed by bob after removal".to_owned())));
}

#[test]
fn poc_d2_control_old_key_with_a_new_revision_number_is_refused() {
    let result = poc_d(false, 1);
    println!("POC-D2 control: {:?}", result.as_ref().map_err(|e| e.code.clone()));
    assert!(result.is_err());
}

#[test]
fn poc_d2_the_same_is_accepted_after_the_directory_was_hidden() {
    let result = poc_d(true, 1);
    println!("POC-D2 after hiding: {:?}", result.as_ref().map_err(|e| e.code.clone()));
    assert!(result
        .unwrap()
        .contains(&Some("changed by bob after removal".to_owned())));
}
