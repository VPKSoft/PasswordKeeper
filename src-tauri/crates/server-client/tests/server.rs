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

//! Tests the client with a real server that has no users yet.
//!
//! `ClientTests.cs` of the server runs this. It starts the server with the test database and gives its address and
//! setup code.

mod common;

use common::{assert_fails, client, end_of, text, trust, PASSWORD};
use server_client::{codes, State, UserChanges};
use std::env;

const NEW_PASSWORD: &str = "staple correct horse";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a server"]
async fn accounts_work_from_setup_to_transfer() {
    let server = env::var("PASSWORD_KEEPER_TEST_SERVER").expect("the address of the server");
    let code = env::var("PASSWORD_KEEPER_TEST_SETUP_CODE").expect("the setup code");
    let admin = client("admin's computer");

    // Nothing is sent before the server has been recognized
    let server_code = env::var("PASSWORD_KEEPER_TEST_SERVER_CODE").expect("the server code");
    let wrong_code = "0".repeat(server_code.replace('-', "").len());
    assert_fails(
        admin.is_setup_required(&server).await,
        codes::SERVER_CODE_NEEDED,
    );
    for wrong in ["123", &wrong_code] {
        assert_fails(
            admin.trust_server(&server, wrong).await,
            codes::WRONG_SERVER_CODE,
        );
    }
    assert_fails(
        admin.is_setup_required(&server).await,
        codes::SERVER_CODE_NEEDED,
    );
    trust(&admin, &server).await;

    // Setup
    assert!(admin.is_setup_required(&server).await.unwrap());
    let admin_keys = admin.create_keys().unwrap();
    let create = async |code: &str, password: &str, end: &str| {
        admin
            .create_admin(&server, code, "Admin", "The admin", text(password), end)
            .await
    };
    let end = end_of(&admin_keys);
    assert_fails(
        create(&code, "too short", end).await,
        codes::PASSWORD_TOO_SHORT,
    );
    assert_fails(
        create(&code, PASSWORD, "WRONGEND").await,
        codes::WRONG_CONFIRMATION,
    );
    assert_fails(create("000000", PASSWORD, end).await, "wrong_setup_code");
    let status = create(&code, PASSWORD, end).await.unwrap();
    assert_eq!(status.state, State::Unlocked);
    assert!(status.is_account_key_saved);
    assert_eq!(status.fingerprint, None, "the admin has no vault");
    assert_eq!(status.user.unwrap().role, "admin");
    assert!(!admin.is_setup_required(&server).await.unwrap());

    // Inviting. A renewed invitation replaces the earlier one
    let old = admin
        .invite_user("Alice", "Alice Ä", "member")
        .await
        .unwrap();
    assert_fails(
        admin.invite_user("alice", "Other", "member").await,
        "user_name_taken",
    );
    assert_fails(
        admin.invite_user("not a name", "Other", "member").await,
        codes::INVALID_REQUEST,
    );
    let users = admin.users().await.unwrap();
    let alice_id = &users
        .iter()
        .find(|user| user.user_name == "alice")
        .unwrap()
        .id;
    let invitation = admin.renew_invitation(alice_id).await.unwrap();
    let alice = client("Alice's computer");

    // The invitation has the server code. A wrong one isn't remembered, and doesn't replace the right one
    let with_wrong_code = invitation.text.replace(&server_code, &wrong_code);
    assert_ne!(with_wrong_code, invitation.text);
    assert_fails(
        alice.open_invitation(&with_wrong_code).await,
        codes::SERVER_KEY_CHANGED,
    );
    assert_fails(
        alice.is_setup_required(&server).await,
        codes::SERVER_CODE_NEEDED,
    );
    assert_fails(
        alice.open_invitation(&old.text).await,
        codes::INVALID_INVITATION,
    );
    let invitee = alice.open_invitation(&invitation.text).await.unwrap();
    assert_eq!(invitee.display_name, "Alice Ä");
    assert!(!invitee.is_admin);
    assert_fails(
        alice.open_invitation(&with_wrong_code).await,
        codes::SERVER_KEY_CHANGED,
    );
    assert!(!alice.is_setup_required(&server).await.unwrap());

    // Accepting
    let alice_keys = alice.create_keys().unwrap();
    let status = alice
        .accept_invitation(&invitation.text, text(PASSWORD), end_of(&alice_keys))
        .await
        .unwrap();
    let fingerprint = status.fingerprint;
    assert!(fingerprint.is_some());
    assert_eq!(status.server_code.as_ref(), Some(&server_code));
    assert_fails(alice.users().await, codes::NOT_ALLOWED);

    // Locking, also while signing in
    alice.lock();
    assert_eq!(alice.status().state, State::Locked);
    assert_eq!(alice.status().fingerprint, None);
    assert_fails(alice.sessions().await, codes::LOCKED);
    assert_fails(
        alice.unlock(text("wrong password")).await,
        codes::WRONG_PASSWORD,
    );
    let status = alice.unlock(text(PASSWORD)).await.unwrap();
    assert_eq!(status.fingerprint, fingerprint);
    let (status, ()) = tokio::join!(
        alice.sign_in(&server, "alice", text(PASSWORD), None),
        async {
            tokio::task::yield_now().await;
            alice.lock();
        }
    );
    assert_eq!(status.unwrap().state, State::Locked);
    alice.unlock(text(PASSWORD)).await.unwrap();

    // Another device needs the account key
    let laptop = client("Alice's laptop");
    trust(&laptop, &server).await;
    let sign_in = async |password: &str, key: Option<&str>| {
        laptop
            .sign_in(&server, " ALICE ", text(password), key.map(text))
            .await
    };
    let key = alice.account_key(text(PASSWORD)).await.unwrap();
    assert_eq!(*key, alice_keys.account_key);
    assert_fails(
        alice.account_key(text(NEW_PASSWORD)).await,
        codes::WRONG_PASSWORD,
    );
    assert_fails(sign_in(PASSWORD, None).await, codes::ACCOUNT_KEY_NEEDED);
    assert_fails(
        sign_in(PASSWORD, Some("PKA-1")).await,
        codes::INVALID_ACCOUNT_KEY,
    );
    assert_fails(sign_in(NEW_PASSWORD, Some(&key)).await, "sign_in_failed");
    assert_fails(
        sign_in(PASSWORD, Some(&admin_keys.account_key)).await,
        "sign_in_failed",
    );
    let status = sign_in(PASSWORD, Some(&key)).await.unwrap();
    assert_eq!(status.fingerprint, fingerprint);

    // Too old access tokens are renewed, also when several requests notice it at the same time
    laptop.break_access_token_for_test().await;
    let (first, second, third) =
        tokio::join!(laptop.sessions(), laptop.sessions(), laptop.sessions());
    let sessions = first.unwrap();
    assert_eq!(second.unwrap().len(), sessions.len());
    assert_eq!(third.unwrap().len(), sessions.len());
    let current: Vec<_> = sessions
        .iter()
        .filter(|session| session.is_current)
        .collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].device_name, "Alice's laptop");

    // Changing the password signs out the other devices, and the saved account key still works
    assert_fails(
        alice
            .change_password(text(NEW_PASSWORD), text(NEW_PASSWORD))
            .await,
        codes::WRONG_PASSWORD,
    );
    alice
        .change_password(text(PASSWORD), text(NEW_PASSWORD))
        .await
        .unwrap();
    assert_fails(laptop.sessions().await, codes::SESSION_ENDED);
    assert_eq!(laptop.status().state, State::SignedOut);
    alice.lock();
    assert_fails(alice.unlock(text(PASSWORD)).await, codes::WRONG_PASSWORD);
    let status = alice.unlock(text(NEW_PASSWORD)).await.unwrap();
    assert_eq!(status.fingerprint, fingerprint);
    assert_fails(sign_in(PASSWORD, None).await, "sign_in_failed");
    sign_in(NEW_PASSWORD, None).await.unwrap();

    // Recovery keeps the vault, and changes the account key and the recovery key
    let recovered = client("Alice's new computer");
    trust(&recovered, &server).await;
    let new_keys = recovered.create_keys().unwrap();
    let recover = async |old_key: &str| {
        recovered
            .recover(
                &server,
                "alice",
                text(old_key),
                text(PASSWORD),
                end_of(&new_keys),
            )
            .await
    };
    assert_fails(recover("PKR-1").await, codes::INVALID_RECOVERY_KEY);
    assert_fails(recover(&admin_keys.recovery_key).await, "sign_in_failed");
    let status = recover(&alice_keys.recovery_key).await.unwrap();
    assert_eq!(status.fingerprint, fingerprint);
    assert_fails(alice.sessions().await, codes::SESSION_ENDED);
    let sign_in = async |key: Option<&str>| {
        alice
            .sign_in(&server, "alice", text(PASSWORD), key.map(text))
            .await
    };
    assert_fails(sign_in(None).await, "sign_in_failed");
    let status = sign_in(Some(&new_keys.account_key)).await.unwrap();
    assert_eq!(status.fingerprint, fingerprint);

    // Managing
    let set_enabled = async |enabled| {
        let changes = UserChanges {
            enabled: Some(enabled),
            ..Default::default()
        };
        admin.update_user(alice_id, &changes).await.unwrap();
    };
    let changes = UserChanges {
        role: Some("manager".to_owned()),
        ..Default::default()
    };
    admin.update_user(alice_id, &changes).await.unwrap();
    set_enabled(false).await;
    assert_fails(alice.sessions().await, codes::SESSION_ENDED);
    assert_fails(sign_in(None).await, "account_disabled");
    set_enabled(true).await;
    let status = sign_in(None).await.unwrap();
    assert_eq!(status.user.unwrap().role, "manager");
    let events = admin.audit_log(None).await.unwrap();
    let older = admin.audit_log(Some(events[0].id)).await.unwrap();
    assert!(older[0].id < events[0].id);

    // Signing out
    alice.sign_out().await;
    assert_eq!(alice.status().state, State::SignedOut);
    assert_fails(alice.sessions().await, codes::SIGNED_OUT);
    admin.delete_user(alice_id).await.unwrap();

    // Transferring the admin role
    let transfer = async |password: &str| {
        admin
            .transfer_admin(text(password), "boss", "New admin")
            .await
    };
    assert_fails(transfer(NEW_PASSWORD).await, codes::WRONG_PASSWORD);
    let invitation = transfer(PASSWORD).await.unwrap();
    let boss = client("New admin's computer");
    let invitee = boss.open_invitation(&invitation.text).await.unwrap();
    assert!(invitee.is_admin);
    let keys = boss.create_keys().unwrap();
    let status = boss
        .accept_invitation(&invitation.text, text(PASSWORD), end_of(&keys))
        .await
        .unwrap();
    assert_eq!(status.user.unwrap().role, "admin");
    assert_fails(admin.users().await, codes::SESSION_ENDED);
    assert_eq!(boss.users().await.unwrap().len(), 1);
}
