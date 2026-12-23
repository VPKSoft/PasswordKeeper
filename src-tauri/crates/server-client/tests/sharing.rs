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

//! Tests sharing with a real server that has no users yet. `ClientTests.cs` of the server runs this.

mod common;

use common::{assert_fails, client, end_of, text, trust, PASSWORD};
use server_client::{
    codes, AccessGrant, EntryChanges, EntryToSave, GroupMember, OpenedDirectory, OpenedGroup,
    ServerClient, UserChanges, VaultContents,
};
use std::env;

struct User {
    client: ServerClient,
    id: String,
    account_key: String,
}

async fn add_user(admin: &ServerClient, name: &str, role: &str) -> User {
    let invitation = admin.invite_user(name, name, role).await.unwrap();
    let client = client(name);
    let keys = client.create_keys().unwrap();
    let status = client
        .accept_invitation(&invitation.text, text(PASSWORD), end_of(&keys))
        .await
        .unwrap();
    User {
        client,
        id: status.user.unwrap().id,
        account_key: keys.account_key.clone(),
    }
}

fn give(user: &User, permission: &str) -> AccessGrant {
    AccessGrant {
        user_id: Some(user.id.clone()),
        group_id: None,
        permission: permission.to_owned(),
    }
}

fn member(user: &User, is_manager: bool) -> GroupMember {
    GroupMember {
        user_id: user.id.clone(),
        is_manager,
        is_waiting: false,
    }
}

async fn save(user: &User, directory_id: &str, content: &str) -> server_client::Result<()> {
    let changes = EntryChanges {
        saved: vec![EntryToSave {
            id: None,
            directory_id: directory_id.to_owned(),
            revision: 0,
            content: content.to_owned(),
        }],
        deleted: Vec::new(),
    };
    user.client.change_entries(changes).await.map(|_| ())
}

/// Everything the user has after synchronizing.
async fn contents(user: &User) -> VaultContents {
    user.client.sync().await.unwrap();
    user.client.vault_contents().await.unwrap()
}

/// The contents of the entries in order. All of them must open.
async fn texts(user: &User) -> Vec<String> {
    let mut texts: Vec<_> = contents(user)
        .await
        .entries
        .into_iter()
        .map(|entry| entry.content.expect("the entry opens"))
        .collect();
    texts.sort_unstable();
    texts
}

fn revision(contents: &VaultContents, id: &str) -> u64 {
    let directory = contents.directories.iter().find(|d| d.id == id).unwrap();
    directory.access.as_ref().unwrap().revision
}

fn group<'a>(contents: &'a VaultContents, id: &str) -> &'a OpenedGroup {
    contents.groups.iter().find(|group| group.id == id).unwrap()
}

fn permission(directory: &OpenedDirectory) -> &str {
    let access = directory.access.as_ref().unwrap();
    access.permission.as_deref().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server"]
async fn directories_are_shared_between_users_and_groups() {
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
    let (alice, bob, carol) = tokio::join!(
        add_user(&admin, "alice", "manager"),
        add_user(&admin, "bob", "member"),
        add_user(&admin, "carol", "member"),
    );

    // Creating needs the role, and the admin has no part in this
    let properties = r#"{"name":"Shared 🔑"}"#;
    assert_fails(
        bob.client.create_shared_directory(properties).await,
        codes::MANAGER_NEEDED,
    );
    assert_fails(
        bob.client.create_group("Group").await,
        codes::MANAGER_NEEDED,
    );
    assert_fails(admin.share_targets().await, codes::NOT_ALLOWED);
    let (id, _) = alice
        .client
        .create_shared_directory(properties)
        .await
        .unwrap();
    save(&alice, &id, "secret one").await.unwrap();

    // The fingerprints are the same for both
    let targets = alice.client.share_targets().await.unwrap();
    assert_eq!(targets.users.len(), 3);
    let shown = targets.users.iter().find(|user| user.id == bob.id).unwrap();
    assert_eq!(shown.user_name.as_deref(), Some("bob"));
    assert!(shown.fingerprint.is_some());
    assert_eq!(shown.fingerprint, bob.client.status().fingerprint);

    // Sharing with a user
    let seen = revision(&contents(&alice).await, &id);
    let access = [give(&alice, "manage"), give(&bob, "write")];
    let set = async |user: &User, revision, access: &[AccessGrant]| {
        user.client
            .set_directory_access(&id, revision, access)
            .await
    };
    set(&alice, seen, &access).await.unwrap();
    assert_fails(
        set(&alice, seen, &[give(&alice, "manage")]).await,
        codes::REVISION_CONFLICT,
    );
    let received = contents(&bob).await;
    assert_eq!(
        received.directories[0].properties.as_deref(),
        Some(properties)
    );
    assert_eq!(permission(&received.directories[0]), "write");
    save(&bob, &id, "secret two").await.unwrap();
    assert_eq!(texts(&alice).await, ["secret one", "secret two"]);
    assert!(contents(&carol).await.directories.is_empty());
    let seen = revision(&received, &id);
    assert_fails(set(&bob, seen, &access).await, codes::PERMISSION_NEEDED);
    let seen = revision(&contents(&alice).await, &id);
    assert_fails(
        set(&alice, seen, &[give(&bob, "manage")]).await,
        codes::INCOMPLETE_ACCESS,
    );

    // Removing Bob. The entries get the new key, and he gets nothing
    set(&alice, seen, &[give(&alice, "manage")]).await.unwrap();
    save(&alice, &id, "secret three").await.unwrap();
    let left = contents(&bob).await;
    assert!(left.directories.is_empty() && left.entries.is_empty());
    assert_fails(save(&bob, &id, "x").await, codes::DIRECTORY_NOT_FOUND);
    let three = ["secret one", "secret three", "secret two"];
    assert_eq!(texts(&alice).await, three);
    assert!(contents(&alice)
        .await
        .entries
        .iter()
        .any(|entry| entry.revision == 2));

    // A group from the admin. Nobody gets in before a manager of the group approves
    let created = admin.add_group("Family").await.unwrap();
    admin
        .add_group_member(&created.id, &alice.id, true)
        .await
        .unwrap();
    admin
        .add_group_member(&created.id, &bob.id, false)
        .await
        .unwrap();
    let seen = contents(&alice).await;
    let family = group(&seen, &created.id);
    assert!(!family.is_in_use && family.is_manager);
    assert!(family.members.iter().all(|member| member.is_waiting));
    alice
        .client
        .set_group_members(
            &created.id,
            family.revision,
            &[member(&alice, true), member(&bob, false)],
        )
        .await
        .unwrap();
    let mut access = vec![give(&alice, "manage")];
    access.push(AccessGrant {
        user_id: None,
        group_id: Some(created.id.clone()),
        permission: "write".to_owned(),
    });
    let seen = revision(&contents(&alice).await, &id);
    set(&alice, seen, &access).await.unwrap();
    assert_eq!(texts(&bob).await, three);
    save(&bob, &id, "secret four").await.unwrap();
    admin
        .add_group_member(&created.id, &carol.id, true)
        .await
        .unwrap();
    texts(&alice).await;
    assert!(contents(&carol).await.directories.is_empty());

    // The admin removes Bob, and Alice's app changes the keys by itself. Carol is approved after that
    admin
        .remove_group_member(&created.id, &bob.id)
        .await
        .unwrap();
    assert!(contents(&bob).await.directories.is_empty());
    let seen = contents(&alice).await;
    let family = group(&seen, &created.id);
    assert_eq!(family.members.len(), 2);
    alice
        .client
        .set_group_members(
            &created.id,
            family.revision,
            &[member(&alice, true), member(&carol, false)],
        )
        .await
        .unwrap();
    save(&alice, &id, "secret five").await.unwrap();
    let five = [
        "secret five",
        "secret four",
        "secret one",
        "secret three",
        "secret two",
    ];
    assert_eq!(texts(&carol).await, five);

    // Replacing a member in one step
    let seen = contents(&alice).await;
    alice
        .client
        .set_group_members(
            &created.id,
            group(&seen, &created.id).revision,
            &[member(&alice, true), member(&bob, false)],
        )
        .await
        .unwrap();
    assert!(contents(&carol).await.directories.is_empty());
    assert_eq!(texts(&bob).await, five);
    // Also on a device that has seen nothing before
    let laptop = client("laptop");
    trust(&laptop, &server).await;
    let key = Some(text(&bob.account_key));
    laptop
        .sign_in(&server, "bob", text(PASSWORD), key)
        .await
        .unwrap();
    assert_eq!(laptop.sync().await.unwrap().entries.len(), 5);
    assert_fails(admin.delete_group(&created.id).await, "group_in_use");

    // Disabling Carol, who has the directory directly, and enabling her again
    let mut access = access.clone();
    access.push(give(&carol, "read"));
    let seen = revision(&contents(&alice).await, &id);
    set(&alice, seen, &access).await.unwrap();
    assert_eq!(texts(&carol).await, five);
    let enable = async |enabled| {
        let changes = UserChanges {
            enabled: Some(enabled),
            ..UserChanges::default()
        };
        admin.update_user(&carol.id, &changes).await.unwrap();
    };
    enable(false).await;
    assert_eq!(texts(&alice).await, five);
    enable(true).await;
    texts(&alice).await;
    let key = Some(text(&carol.account_key));
    let carol = User {
        client: client("carol again"),
        ..carol
    };
    trust(&carol.client, &server).await;
    carol
        .client
        .sign_in(&server, "carol", text(PASSWORD), key)
        .await
        .unwrap();
    assert_eq!(texts(&carol).await, five);
    assert_fails(save(&carol, &id, "x").await, codes::PERMISSION_NEEDED);
}
