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

//! Tests the vault with a real server that has no users yet. `ClientTests.cs` of the server runs this.

mod common;

use common::{assert_fails, client, end_of, text, trust, PASSWORD};
use server_client::{
    codes, EntryChanges, EntryToDelete, EntryToSave, FolderStore, KnownServers, MemoryStore,
    OpenedEntry, ServerClient, State, VaultContents,
};
use std::{
    collections::BTreeMap,
    env,
    net::SocketAddr,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::net::{TcpListener, TcpStream};

fn new_entry(directory_id: &str, content: &str) -> EntryToSave {
    EntryToSave {
        id: None,
        directory_id: directory_id.to_owned(),
        revision: 0,
        content: content.to_owned(),
    }
}

fn edited(entry: &OpenedEntry, content: &str) -> EntryToSave {
    EntryToSave {
        id: Some(entry.id.clone()),
        revision: entry.revision,
        ..new_entry(&entry.directory_id, content)
    }
}

async fn save(
    client: &ServerClient,
    saved: Vec<EntryToSave>,
) -> server_client::Result<VaultContents> {
    client
        .change_entries(EntryChanges {
            saved,
            deleted: Vec::new(),
        })
        .await
}

fn delete(entry: &OpenedEntry) -> EntryChanges {
    EntryChanges {
        saved: Vec::new(),
        deleted: vec![EntryToDelete {
            id: entry.id.clone(),
            revision: entry.revision,
        }],
    }
}

/// The contents of the entries in order. All of them must have opened.
fn texts(entries: &[OpenedEntry]) -> Vec<&str> {
    let mut texts: Vec<_> = entries
        .iter()
        .map(|entry| entry.content.as_deref().expect("the entry opens"))
        .collect();
    texts.sort_unstable();
    texts
}

/// A connection to the server that can be cut.
async fn start_proxy(server: &str) -> (String, Arc<AtomicBool>) {
    let target: SocketAddr = server
        .trim_end_matches('/')
        .rsplit("//")
        .next()
        .and_then(|address| address.replace("localhost", "127.0.0.1").parse().ok())
        .expect("the address of the server");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("https://{}", listener.local_addr().unwrap());
    let is_cut = Arc::new(AtomicBool::new(false));
    let cut = is_cut.clone();
    tokio::spawn(async move {
        while let Ok((mut incoming, _)) = listener.accept().await {
            let cut = cut.clone();
            tokio::spawn(async move {
                if cut.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(mut outgoing) = TcpStream::connect(target).await else {
                    return;
                };
                let until_cut = async {
                    while !cut.load(Ordering::Relaxed) {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                };
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut incoming, &mut outgoing) => {}
                    () = until_cut => {}
                }
            });
        }
    });
    (address, is_cut)
}

/// The app after a restart. The account key is given each time.
fn restarted(folder: &Path) -> ServerClient {
    ServerClient::new(
        MemoryStore::default(),
        FolderStore::new(folder),
        KnownServers::in_file(folder.join("known-servers.json")),
        "offline",
    )
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server"]
async fn vault_works_on_two_devices() {
    let server = env::var("PASSWORD_KEEPER_TEST_SERVER").expect("the address of the server");
    let code = env::var("PASSWORD_KEEPER_TEST_SETUP_CODE").expect("the setup code");
    let admin = client("admin");
    trust(&admin, &server).await;
    let keys = admin.create_keys().unwrap();
    admin
        .create_admin(
            &server,
            &code,
            "admin",
            "Admin",
            text(PASSWORD),
            end_of(&keys),
        )
        .await
        .unwrap();
    let invitation = admin.invite_user("alice", "Alice", "member").await.unwrap();
    let computer = client("computer");
    let keys = computer.create_keys().unwrap();
    computer
        .accept_invitation(&invitation.text, text(PASSWORD), end_of(&keys))
        .await
        .unwrap();
    let laptop = client("laptop");
    trust(&laptop, &server).await;
    let key = Some(text(&keys.account_key));
    laptop
        .sign_in(&server, "alice", text(PASSWORD), key)
        .await
        .unwrap();

    // The admin has no vault
    assert_fails(admin.sync().await, codes::NOT_ALLOWED);
    assert_fails(admin.create_directory("{}").await, codes::NOT_ALLOWED);
    assert_fails(admin.settings().await, codes::NOT_ALLOWED);

    // An empty vault, and saving to it
    let contents = computer.sync().await.unwrap();
    assert!(contents.directories.is_empty() && contents.entries.is_empty());
    let (home, contents) = computer
        .create_directory(r#"{"name":"Koti ä"}"#)
        .await
        .unwrap();
    assert_eq!(
        contents.directories[0].properties.as_deref(),
        Some(r#"{"name":"Koti ä"}"#)
    );
    let contents = save(
        &computer,
        vec![new_entry(&home, "bank"), new_entry(&home, "mail 🔑")],
    )
    .await
    .unwrap();
    assert_eq!(texts(&contents.entries), ["bank", "mail 🔑"]);

    // The other device gets everything first, and then only the changes
    let contents = laptop.sync().await.unwrap();
    assert_eq!(texts(&contents.entries), ["bank", "mail 🔑"]);
    let bank = contents
        .entries
        .iter()
        .find(|entry| entry.content.as_deref() == Some("bank"))
        .unwrap();
    let contents = save(&laptop, vec![edited(bank, "bank 2")]).await.unwrap();
    assert_eq!(texts(&contents.entries), ["bank 2"]);
    assert_eq!(contents.entries[0].revision, 2);

    // A change to an old revision is refused, and nothing is lost
    assert_fails(
        save(
            &computer,
            vec![edited(bank, "bank 3"), new_entry(&home, "x")],
        )
        .await,
        codes::REVISION_CONFLICT,
    );
    let contents = computer.sync().await.unwrap();
    assert_eq!(texts(&contents.entries), ["bank 2"]);
    let bank = &contents.entries[0];
    let all = computer.vault_contents().await.unwrap();
    assert_eq!(texts(&all.entries), ["bank 2", "mail 🔑"]);

    // Earlier versions
    save(&computer, vec![edited(bank, "bank 3")]).await.unwrap();
    let revisions = laptop.entry_revisions(&bank.id).await.unwrap();
    let contents: Vec<_> = revisions
        .iter()
        .map(|entry| (entry.revision, entry.content.as_deref()))
        .collect();
    assert_eq!(contents, [(2, Some("bank 2")), (1, Some("bank"))]);

    // Deleting and restoring
    let bank = laptop.sync().await.unwrap().entries.remove(0);
    let contents = laptop.change_entries(delete(&bank)).await.unwrap();
    assert_eq!(contents.removed, [bank.id.as_str()]);
    let contents = computer.sync().await.unwrap();
    assert_eq!(contents.removed, [bank.id.as_str()]);
    assert_fails(
        computer.change_entries(delete(&bank)).await,
        codes::REVISION_CONFLICT,
    );
    let deleted = computer.deleted_entries(&home).await.unwrap();
    assert_eq!(texts(&deleted), ["bank 3"]);
    let contents = save(&computer, vec![edited(&deleted[0], "bank 3")])
        .await
        .unwrap();
    let bank = &contents.entries[0];
    assert_eq!(
        (bank.revision, bank.id.as_str()),
        (4, deleted[0].id.as_str())
    );

    // Moving to another directory
    let (work, _) = computer.create_directory("{}").await.unwrap();
    let mut changes = delete(bank);
    changes.saved.push(new_entry(&work, "bank 4"));
    let contents = computer.change_entries(changes).await.unwrap();
    assert_eq!(texts(&contents.entries), ["bank 4"]);
    assert_eq!(contents.removed, [bank.id.as_str()]);
    assert_eq!(contents.entries[0].directory_id, work);

    // Many entries at once, the largest possible one and a too large one
    let large = "x".repeat(1024 * 1024 - 4);
    let mut expected: Vec<String> = (0..450)
        .map(|i| format!("{i:04} {}", "y".repeat(3000)))
        .collect();
    expected.push(large.clone());
    let entries = expected
        .iter()
        .map(|content| new_entry(&work, content))
        .collect();
    save(&computer, entries).await.unwrap();
    assert_fails(
        save(&computer, vec![new_entry(&work, &(large + "x"))]).await,
        codes::ENTRY_TOO_LARGE,
    );
    let by_id = |contents: VaultContents| -> BTreeMap<_, _> {
        contents
            .entries
            .into_iter()
            .map(|entry| {
                (
                    entry.id,
                    (entry.directory_id, entry.revision, entry.content),
                )
            })
            .collect()
    };
    laptop.sync().await.unwrap();
    let on_laptop = laptop.vault_contents().await.unwrap();
    expected.extend(["bank 4".to_owned(), "mail 🔑".to_owned()]);
    expected.sort_unstable();
    assert_eq!(texts(&on_laptop.entries), expected);
    let on_laptop = by_id(on_laptop);
    assert_eq!(on_laptop, by_id(computer.vault_contents().await.unwrap()));

    // Changing and deleting a directory
    let update = async |device: &ServerClient, revision| {
        device
            .update_directory(&work, revision, r#"{"name":"Work"}"#)
            .await
    };
    update(&computer, 1).await.unwrap();
    assert_fails(update(&laptop, 1).await, codes::REVISION_CONFLICT);
    let contents = laptop.sync().await.unwrap();
    let directory = contents.directories.iter().find(|d| d.id == work).unwrap();
    assert_eq!(directory.properties.as_deref(), Some(r#"{"name":"Work"}"#));
    let contents = laptop.delete_directory(&work).await.unwrap();
    assert_eq!(contents.directories.len(), 1);
    assert_eq!(contents.removed.len(), 452);
    computer.sync().await.unwrap();
    let left = computer.vault_contents().await.unwrap();
    assert_eq!(texts(&left.entries), ["mail 🔑"]);
    assert_fails(
        save(&computer, vec![new_entry(&work, "x")]).await,
        codes::DIRECTORY_NOT_FOUND,
    );

    // Settings
    let settings = computer.settings().await.unwrap();
    assert_eq!((settings.revision, settings.content), (0, None));
    computer.save_settings(0, "ä").await.unwrap();
    assert_fails(laptop.save_settings(0, "b").await, codes::REVISION_CONFLICT);
    let settings = laptop.settings().await.unwrap();
    assert_eq!(settings.content.as_deref(), Some("ä"));
    laptop.save_settings(settings.revision, "b").await.unwrap();
    assert_eq!(computer.settings().await.unwrap().revision, 2);

    // Locking keeps only encrypted data, which opens again without asking the server
    computer.lock();
    assert_fails(computer.vault_contents().await, codes::LOCKED);
    assert_fails(computer.sync().await, codes::LOCKED);
    computer.unlock(text(PASSWORD)).await.unwrap();
    let left = computer.vault_contents().await.unwrap();
    assert_eq!(texts(&left.entries), ["mail 🔑"]);

    // Reading without a connection, after restarting the app
    let folder = tempfile::tempdir().unwrap();
    let (proxy, is_cut) = start_proxy(&server).await;
    trust(&restarted(folder.path()), &proxy).await;
    let set_cut = async |value| {
        is_cut.store(value, Ordering::Relaxed);
        // The open connections notice it after a moment
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    let key = || Some(text(&keys.account_key));
    let sign_in = async |password: &str| {
        let device = restarted(folder.path());
        let result = device.sign_in(&proxy, "Alice", text(password), key()).await;
        result.map(|status| (device, status))
    };
    set_cut(true).await;
    assert_fails(sign_in(PASSWORD).await, codes::CONNECTION_FAILED);
    set_cut(false).await;
    let (device, status) = sign_in(PASSWORD).await.unwrap();
    assert!(!status.is_offline && status.synced_at.is_none());
    device.sync().await.unwrap();
    device.settings().await.unwrap();
    set_cut(true).await;
    assert_fails(device.sync().await, codes::CONNECTION_FAILED);
    assert_eq!(
        texts(&device.vault_contents().await.unwrap().entries),
        ["mail 🔑"]
    );
    drop(device);

    assert_fails(sign_in("wrong horse battery").await, codes::WRONG_PASSWORD);
    let (device, status) = sign_in(PASSWORD).await.unwrap();
    assert!(status.is_offline && status.synced_at.is_some());
    assert_eq!(status.state, State::Unlocked);
    let copied = device.vault_contents().await.unwrap();
    assert_eq!(texts(&copied.entries), ["mail 🔑"]);
    assert_eq!(
        device.settings().await.unwrap().content.as_deref(),
        Some("b")
    );
    device.lock();
    assert_fails(device.vault_contents().await, codes::LOCKED);
    device.unlock(text(PASSWORD)).await.unwrap();
    assert_fails(device.sync().await, codes::OFFLINE);
    assert_fails(
        device.change_entries(delete(&copied.entries[0])).await,
        codes::OFFLINE,
    );
    for file in std::fs::read_dir(folder.path()).unwrap() {
        let copy = std::fs::read_to_string(file.unwrap().path()).unwrap();
        for secret in ["mail", "Koti", PASSWORD, &keys.account_key] {
            assert!(!copy.contains(secret), "{secret}");
        }
    }

    // The next sign-in gets only what has changed after the copy
    set_cut(false).await;
    save(&computer, vec![new_entry(&home, "phone")])
        .await
        .unwrap();
    let (device, status) = sign_in(PASSWORD).await.unwrap();
    assert!(!status.is_offline && status.synced_at.is_some());
    assert_eq!(texts(&device.sync().await.unwrap().entries), ["phone"]);
    let all = device.vault_contents().await.unwrap();
    assert_eq!(texts(&all.entries), ["mail 🔑", "phone"]);

    // The copy opens with a changed password, and not at all after removing it
    let other = "another horse battery";
    device
        .change_password(text(PASSWORD), text(other))
        .await
        .unwrap();
    set_cut(true).await;
    assert_fails(sign_in(PASSWORD).await, codes::WRONG_PASSWORD);
    let (device, _) = sign_in(other).await.unwrap();
    device.remove_copy().await.unwrap();
    assert_eq!(device.status().state, State::SignedOut);
    assert_fails(sign_in(other).await, codes::CONNECTION_FAILED);

    // The data survives recovering the account
    let recovered = client("new computer");
    trust(&recovered, &server).await;
    let new_keys = recovered.create_keys().unwrap();
    recovered
        .recover(
            &server,
            "alice",
            text(&keys.recovery_key),
            text("another long password"),
            end_of(&new_keys),
        )
        .await
        .unwrap();
    let contents = recovered.sync().await.unwrap();
    assert_eq!(texts(&contents.entries), ["mail 🔑", "phone"]);

    // Another user sees nothing of it
    let invitation = admin.invite_user("bob", "Bob", "manager").await.unwrap();
    let bob = client("Bob's computer");
    let keys = bob.create_keys().unwrap();
    bob.accept_invitation(&invitation.text, text(PASSWORD), end_of(&keys))
        .await
        .unwrap();
    let contents = bob.sync().await.unwrap();
    assert!(contents.directories.is_empty() && contents.entries.is_empty());
    assert_fails(bob.deleted_entries(&home).await, codes::DIRECTORY_NOT_FOUND);
    assert_fails(
        bob.delete_directory(&home).await,
        codes::DIRECTORY_NOT_FOUND,
    );
}
