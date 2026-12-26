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

//! The extension of these tests also does what a harmful one could.

use super::*;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use tokio::io::DuplexStream;

const OTP_URL: &str = "otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

struct TestVault {
    status: Mutex<VaultStatus>,
    entries: Mutex<Vec<(&'static str, Value)>>,
    events: Mutex<Vec<Event>>,
    /// Locks the vault while it is being read.
    locks_when_read: Mutex<bool>,
}

impl Vault for TestVault {
    fn status(&self) -> VaultStatus {
        self.status.lock().unwrap().clone()
    }

    async fn read(&self, id: Option<String>) -> Option<Vec<ReadEntry>> {
        let entries = self.entries.lock().unwrap();
        let found = entries
            .iter()
            .filter(|(known, _)| id.as_deref().is_none_or(|id| id == *known))
            .map(|(id, content)| ReadEntry {
                id: (*id).to_owned(),
                is_shared: *id == "shared",
                content: content.to_string().into(),
            })
            .collect();
        if *self.locks_when_read.lock().unwrap() {
            self.status.lock().unwrap().state = State::Locked;
        }
        Some(found)
    }

    fn notify(&self, event: Event) {
        self.events.lock().unwrap().push(event);
    }
}

struct Setup {
    link: Arc<Link<TestVault>>,
    folder: TempDir,
}

fn login(name: &str, site: &str) -> Value {
    json!({
        "name": name,
        "userName": "maria",
        "password": format!("secret of {name}"),
        "notes": "secret notes",
        "customFields": [{ "id": 1, "name": "secret field", "value": "secret value" }],
        "sites": [{ "address": site }],
    })
}

fn setup() -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let mut with_code = login("Bank", "bank.example");
    with_code["otpAuthKey"] = OTP_URL.into();
    let mut card = login("Card", "bank.example");
    card["type"] = "card".into();
    let mut future = login("Future", "bank.example");
    future["type"] = "passkey".into();
    let entries = vec![
        ("bank", with_code),
        ("shared", login("another bank", "bank.example")),
        ("shop", login("Shop", "shop.example")),
        ("card", card),
        ("future", future),
    ];
    let vault = TestVault {
        status: Mutex::new(VaultStatus {
            state: State::Unlocked,
            user_id: Some("maria".to_owned()),
            is_offline: false,
        }),
        entries: Mutex::new(entries),
        events: Mutex::default(),
        locks_when_read: Mutex::default(),
    };
    let link = Link::new(
        vault,
        SettingsFile::open(folder.path().join("browsers.json")),
    );
    link.set_enabled(true).unwrap();
    Setup {
        link: Arc::new(link),
        folder,
    }
}

impl Setup {
    fn set_state(&self, state: State) {
        self.link.vault.status.lock().unwrap().state = state;
    }

    fn events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.link.vault.events.lock().unwrap())
    }

    /// A browser that has been paired and signed in.
    async fn paired(&self, number: u8) -> Browser {
        let mut browser = Browser::new(self, number);
        browser.sign_in().await;
        browser
            .ask(json!({ "type": "pair", "name": "Chrome" }))
            .await;
        assert!(self.link.answer_browser(&browser.id(), true).unwrap());
        self.events();
        browser
    }
}

struct Browser {
    stream: DuplexStream,
    key: SigningKey,
}

impl Browser {
    fn new(setup: &Setup, number: u8) -> Self {
        let (stream, other) = tokio::io::duplex(1024 * 1024);
        let link = setup.link.clone();
        tokio::spawn(async move { link.serve(other).await });
        Self {
            stream,
            key: SigningKey::from_bytes(&[number; 32]),
        }
    }

    fn id(&self) -> String {
        to_id(self.key.verifying_key().as_bytes())
    }

    async fn send(&mut self, message: &[u8]) -> Option<Value> {
        self.stream.write_all(&frame(message).unwrap()).await.ok()?;
        let mut header = [0; 4];
        self.stream.read_exact(&mut header).await.ok()?;
        let mut answer = vec![0; message_len(header).unwrap()];
        self.stream.read_exact(&mut answer).await.ok()?;
        Some(serde_json::from_slice(&answer).unwrap())
    }

    async fn ask(&mut self, message: Value) -> Value {
        let answer = self.send(message.to_string().as_bytes()).await;
        answer.expect("an answer")
    }

    async fn hello(&mut self) -> Vec<u8> {
        let hello = json!({ "type": "hello", "protocol": 1, "key": self.id() });
        let answer = self.ask(hello).await;
        assert_eq!(answer["protocol"], 1);
        STANDARD
            .decode(answer["challenge"].as_str().unwrap())
            .unwrap()
    }

    async fn prove(&mut self, signed: &[u8]) -> Value {
        let signature = STANDARD.encode(self.key.sign(signed).to_bytes());
        self.ask(json!({ "type": "prove", "signature": signature }))
            .await
    }

    async fn sign_in(&mut self) -> Value {
        let challenge = self.hello().await;
        self.prove(&[SIGNED_PREFIX, &challenge].concat()).await
    }

    async fn find(&mut self, address: &str) -> Value {
        self.ask(json!({ "type": "find", "address": address }))
            .await
    }

    async fn get(&mut self, id: &str, address: &str) -> Value {
        self.ask(json!({ "type": "get", "id": id, "address": address }))
            .await
    }
}

fn error(code: &str) -> Value {
    json!({ "error": code })
}

const BANK: &str = "https://bank.example";

/// Everything that needs pairing.
fn requests() -> [Value; 7] {
    [
        json!({ "type": "find", "address": BANK }),
        json!({ "type": "get", "id": "bank", "address": BANK }),
        json!({ "type": "code", "id": "bank", "address": BANK }),
        json!({ "type": "save", "address": BANK, "userName": "a", "password": "b" }),
        find_passkeys(BANK, None, &[]),
        use_passkey("bank", "old", BANK),
        create_passkey(BANK, "maria", &[]),
    ]
}

const CHALLENGE: &str = "Y2hhbGxlbmdl";

fn find_passkeys(address: &str, site: Option<&str>, allowed: &[&str]) -> Value {
    json!({ "type": "findPasskeys", "address": address, "rpId": site, "allowed": allowed })
}

fn use_passkey(id: &str, passkey_id: &str, address: &str) -> Value {
    json!({
        "type": "usePasskey",
        "address": address,
        "id": id,
        "passkeyId": passkey_id,
        "challenge": CHALLENGE,
    })
}

fn create_passkey(address: &str, user_name: &str, excluded: &[&str]) -> Value {
    json!({
        "type": "createPasskey",
        "address": address,
        "userId": "dXNlcg",
        "userName": user_name,
        "challenge": CHALLENGE,
        "excluded": excluded,
    })
}

#[tokio::test]
async fn an_unknown_browser_gets_nothing() {
    let setup = setup();
    let mut browser = Browser::new(&setup, 1);
    for signed_in in [false, true] {
        if signed_in {
            // Not even whether the vault is locked
            assert_eq!(
                browser.sign_in().await,
                json!({ "isPaired": false, "hasPasskeys": false })
            );
        }
        for request in requests() {
            assert_eq!(browser.ask(request).await, error("not_paired"));
        }
    }
    assert!(setup.events().is_empty());
}

#[tokio::test]
async fn pairing_needs_the_user() {
    let setup = setup();
    let mut browser = Browser::new(&setup, 1);
    // Asking needs the key too
    let pair = json!({ "type": "pair", "name": "Chrome\n" });
    assert_eq!(browser.ask(pair.clone()).await, error("not_paired"));
    browser.sign_in().await;
    let code = browser.ask(pair.clone()).await["code"].clone();
    assert_eq!(code.as_str().unwrap().len(), 7);
    assert_eq!(setup.events(), [Event::Changed]);
    assert_eq!(browser.find(BANK).await, error("not_paired"));

    // Opening the popup again shows the same code, and another browser has another one
    let mut again = Browser::new(&setup, 1);
    assert_eq!(
        again.sign_in().await,
        json!({ "isPaired": false, "hasPasskeys": false, "code": code })
    );
    assert_eq!(again.ask(pair.clone()).await["code"], code);
    let mut other = Browser::new(&setup, 2);
    other.sign_in().await;
    assert_ne!(other.ask(pair).await["code"], code);
    let waiting = setup.link.waiting_browsers();
    assert_eq!(waiting.len(), 2);
    assert_eq!(
        (waiting[0].name.as_str(), json!(waiting[0].code)),
        ("Chrome", code)
    );

    assert!(setup.link.answer_browser(&browser.id(), true).unwrap());
    assert!(setup.link.answer_browser(&other.id(), false).unwrap());
    assert!(!setup.link.answer_browser(&other.id(), true).unwrap());
    assert!(!setup.link.answer_browser("?", true).unwrap());
    assert!(browser.find(BANK).await["logins"].is_array());
    assert_eq!(other.find(BANK).await, error("not_paired"));
    assert_eq!(
        Browser::new(&setup, 1).sign_in().await,
        json!({ "isPaired": true, "state": "unlocked", "hasPasskeys": true })
    );

    // The browser is remembered, until the user removes it
    let file = setup.folder.path().join("browsers.json");
    assert_eq!(SettingsFile::open(file.clone()).get().browsers.len(), 1);
    setup.link.remove_browser(&browser.id()).unwrap();
    assert_eq!(browser.find(BANK).await, error("not_paired"));
    assert!(SettingsFile::open(file).get().browsers.is_empty());
}

#[tokio::test(start_paused = true)]
async fn requests_to_be_paired_are_limited_and_expire() {
    let setup = setup();
    let mut browsers = Vec::new();
    for number in 1..=4 {
        let mut browser = Browser::new(&setup, number);
        browser.sign_in().await;
        let answer = browser.ask(json!({ "type": "pair", "name": "x" })).await;
        assert_eq!(answer == error("too_many_requests"), number == 4);
        browsers.push(browser);
    }
    tokio::time::advance(WAITING_TIME).await;
    assert!(setup.link.waiting_browsers().is_empty());
    assert!(!setup.link.answer_browser(&browsers[0].id(), true).unwrap());
    assert!(setup.link.browsers().is_empty());
}

#[tokio::test]
async fn only_the_right_signature_is_accepted() {
    let setup = setup();
    setup.paired(1).await;
    let mut browser = Browser::new(&setup, 1);
    let mut first = [SIGNED_PREFIX, &browser.hello().await].concat();
    assert_eq!(browser.prove(&first[1..]).await, error("wrong_signature"));
    // Each value is good for one try, and not for another connection
    assert_eq!(browser.prove(&first).await, error("invalid_message"));
    browser.hello().await;
    assert_eq!(browser.prove(&first).await, error("wrong_signature"));
    // Without the prefix
    first = browser.hello().await;
    assert_eq!(browser.prove(&first).await, error("wrong_signature"));
    // Someone who knows only the public key
    let id = browser.id();
    browser.key = SigningKey::from_bytes(&[9; 32]);
    let hello = json!({ "type": "hello", "protocol": 1, "key": id });
    let answer = browser.ask(hello).await;
    let challenge = STANDARD.decode(answer["challenge"].as_str().unwrap());
    let signed = [SIGNED_PREFIX, &challenge.unwrap()].concat();
    assert_eq!(browser.prove(&signed).await, error("wrong_signature"));
    assert_eq!(browser.find(BANK).await, error("not_paired"));
}

#[tokio::test]
async fn a_new_hello_forgets_the_earlier_browser() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    assert!(browser.find(BANK).await["logins"].is_array());
    browser.hello().await;
    assert_eq!(browser.find(BANK).await, error("not_paired"));
}

#[tokio::test]
async fn finds_only_the_logins_of_the_site() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    assert_eq!(
        browser.find(BANK).await,
        json!({ "logins": [
            { "id": "shared", "name": "another bank", "userName": "maria", "isShared": true, "hasCode": false },
            { "id": "bank", "name": "Bank", "userName": "maria", "isShared": false, "hasCode": true },
        ] })
    );
    for address in [
        "https://other.example",
        "http://bank.example",
        "https://bank.example.evil.org",
    ] {
        assert_eq!(
            browser.find(address).await,
            json!({ "logins": [] }),
            "{address}"
        );
    }
    for address in ["", "bank.example", "file:///C:/", "about:blank"] {
        assert_eq!(
            browser.find(address).await,
            error("not_a_site"),
            "{address}"
        );
    }
    // The user isn't told of a list without secrets
    assert!(setup.events().is_empty());
}

#[tokio::test]
async fn gives_only_the_login_of_the_site() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    assert_eq!(
        browser.get("bank", BANK).await,
        json!({ "userName": "maria", "password": "secret of Bank" })
    );
    let given = |what| Event::Given {
        browser: "Chrome".to_owned(),
        site: "bank.example".to_owned(),
        what,
    };
    assert_eq!(setup.events(), [given(Given::Login)]);
    for id in ["shop", "card", "future", "missing"] {
        assert_eq!(browser.get(id, BANK).await, error("not_found"), "{id}");
    }
    let evil = "https://bank.example.evil.org";
    assert_eq!(browser.get("bank", evil).await, error("not_found"));
    assert!(setup.events().is_empty());

    let code = |id: &str, address: &str| json!({ "type": "code", "id": id, "address": address });
    let answer = browser.ask(code("bank", BANK)).await;
    // Never the key it is calculated from
    assert_eq!(answer.as_object().unwrap().len(), 2);
    assert_eq!(answer["code"].as_str().unwrap().len(), 6);
    assert!(answer["validUntil"].as_u64().unwrap() > now() / 1000 - 1);
    assert_eq!(setup.events(), [given(Given::Code)]);
    assert_eq!(browser.ask(code("shared", BANK)).await, error("no_code"));
    assert_eq!(browser.ask(code("bank", evil)).await, error("not_found"));
}

#[tokio::test]
async fn gives_nothing_when_locked_signed_out_or_turned_off() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    for (state, code) in [(State::Locked, "locked"), (State::SignedOut, "signed_out")] {
        setup.set_state(state);
        for request in requests() {
            assert_eq!(browser.ask(request).await, error(code));
        }
        let mut again = Browser::new(&setup, 1);
        assert_eq!(again.sign_in().await["state"], json!(state));
    }
    // The vault is locked while it is being read
    for request in requests() {
        setup.set_state(State::Unlocked);
        *setup.link.vault.locks_when_read.lock().unwrap() = true;
        assert_eq!(browser.ask(request).await, error("locked"));
    }
    assert!(setup.events().is_empty());
    *setup.link.vault.locks_when_read.lock().unwrap() = false;
    setup.set_state(State::Unlocked);
    assert!(setup.link.take_login().is_none());
    assert!(setup.link.take_passkey().is_none());

    setup.link.set_enabled(false).unwrap();
    for request in requests() {
        assert_eq!(browser.ask(request).await, error("disabled"));
    }
    assert_eq!(
        Browser::new(&setup, 1)
            .ask(json!({ "type": "hello", "protocol": 1, "key": browser.id() }))
            .await,
        error("disabled")
    );
}

#[tokio::test(start_paused = true)]
async fn the_number_of_requests_is_limited() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    // Also those that fail, and opening a new connection doesn't help
    for i in 0..MAX_GIVEN {
        let id = if i % 2 == 0 { "bank" } else { "missing" };
        assert_ne!(browser.get(id, BANK).await, error("too_many_requests"));
    }
    let mut again = Browser::new(&setup, 1);
    again.sign_in().await;
    assert_eq!(again.get("bank", BANK).await, error("too_many_requests"));
    let code = json!({ "type": "code", "id": "bank", "address": BANK });
    assert_eq!(again.ask(code).await, error("too_many_requests"));
    for i in 0..=MAX_GIVEN {
        let answer = again.ask(use_passkey("bank", "x", BANK)).await;
        let code = ["not_found", "too_many_requests"][usize::from(i == MAX_GIVEN)];
        assert_eq!(answer, error(code));
    }
    for _ in 0..MAX_FOUND {
        assert!(again.find(BANK).await["logins"].is_array());
    }
    assert_eq!(again.find(BANK).await, error("too_many_requests"));
    tokio::time::advance(LIMIT_TIME).await;
    assert_eq!(again.get("bank", BANK).await["userName"], "maria");
}

#[tokio::test(start_paused = true)]
async fn a_login_to_save_waits_for_the_user() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    let mut save = async |address: &str, user_name: &str| {
        let answer = browser
            .ask(json!({ "type": "save", "address": address, "userName": user_name, "password": "new" }))
            .await;
        tokio::time::advance(LIMIT_TIME).await;
        assert_eq!(answer, json!({ "isReceived": true }));
    };
    save("http://nas:8080/login?x=1", "maria").await;
    assert_eq!(setup.events(), [Event::Saved]);
    let login = setup.link.take_login().unwrap();
    assert_eq!(
        (login.name.as_str(), login.site.as_str()),
        ("nas:8080", "http://nas:8080")
    );
    assert_eq!(
        (login.user_name.as_str(), login.password.as_str()),
        ("maria", "new")
    );
    assert_eq!(login.entry_id, None);
    assert!(setup.link.take_login().is_none());

    // The same user name on the same site, when there is no doubt which one it is
    save("https://shop.example", "maria").await;
    let entry_id = setup.link.take_login().unwrap().entry_id;
    assert_eq!(entry_id.as_deref(), Some("shop"));
    save("https://shop.example", "john").await;
    assert_eq!(setup.link.take_login().unwrap().entry_id, None);
    save(BANK, "maria").await;
    assert_eq!(setup.link.take_login().unwrap().entry_id, None);

    // Locking forgets it, another user doesn't get it, and it doesn't wait forever
    save(BANK, "maria").await;
    setup.link.forget();
    assert!(setup.link.take_login().is_none());
    save(BANK, "maria").await;
    setup.link.vault.status.lock().unwrap().user_id = Some("john".to_owned());
    assert!(setup.link.take_login().is_none());
    save(BANK, "maria").await;
    tokio::time::advance(WAITING_TIME).await;
    assert!(setup.link.take_login().is_none());

    setup.link.vault.status.lock().unwrap().is_offline = true;
    let save = json!({ "type": "save", "address": BANK, "userName": "a", "password": "b" });
    assert_eq!(browser.ask(save).await, error("offline"));
}

/// Asks for something that waits for the user, and gives what the app does meanwhile.
async fn ask_and<T>(
    setup: &Setup,
    browser: &mut Browser,
    message: Value,
    action: impl FnOnce(SavedPasskey) -> T,
) -> (Value, T) {
    let wait = async {
        while !setup.events().contains(&Event::Passkey) {
            tokio::task::yield_now().await;
        }
        action(setup.link.take_passkey().unwrap())
    };
    tokio::join!(browser.ask(message), wait)
}

#[tokio::test]
async fn a_passkey_is_given_only_after_saving() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    let shop = "https://shop.example";
    let request = create_passkey(shop, "maria", &[]);
    let (answer, saved) = ask_and(&setup, &mut browser, request, |saved| {
        // It is given to the view only once
        assert!(setup.link.take_passkey().is_none());
        assert!(!setup.link.is_passkey_waited("other"));
        assert!(!setup.link.answer_passkey("other", true));
        assert!(setup.link.is_passkey_waited(&saved.passkey.id));
        assert!(setup.link.answer_passkey(&saved.passkey.id, true));
        saved
    })
    .await;
    assert_eq!(answer["id"], json!(saved.passkey.id));
    // Everything that the page gets
    let mut keys: Vec<_> = answer.as_object().unwrap().keys().collect();
    keys.sort();
    let expected = [
        "attestationObject",
        "authenticatorData",
        "clientDataJSON",
        "id",
        "publicKey",
    ];
    assert_eq!(keys, expected);
    assert!(!answer.to_string().contains(&*saved.passkey.private_key));
    assert_eq!(
        (saved.site.as_str(), saved.entry_id.as_deref()),
        ("shop.example", Some("shop"))
    );
    assert!(!setup.link.answer_passkey(&saved.passkey.id, true));

    // It is saved in an entry that has no sites, as the passkey itself tells its site
    let id = saved.passkey.id.clone();
    let created_at = saved.passkey.created_at;
    let entry = json!({ "name": "New", "passkeys": [saved.passkey] });
    let mut card = entry.clone();
    card["type"] = "card".into();
    setup
        .link
        .vault
        .entries
        .lock()
        .unwrap()
        .extend([("new", entry), ("card2", card)]);
    let found = json!({ "passkeys": [
        { "id": "new", "passkeyId": id, "name": "New", "userName": "maria", "isShared": false, "createdAt": created_at },
    ] });
    let none = json!({ "passkeys": [] });
    for (request, expected) in [
        (find_passkeys(shop, None, &[]), &found),
        (
            find_passkeys(shop, Some("shop.example"), &["x", &id]),
            &found,
        ),
        (find_passkeys(shop, None, &["x"]), &none),
        (find_passkeys(BANK, None, &[]), &none),
        (
            find_passkeys("https://login.shop.example", None, &[]),
            &none,
        ),
        (
            find_passkeys("https://login.shop.example", Some("shop.example"), &[]),
            &found,
        ),
    ] {
        assert_eq!(browser.ask(request.clone()).await, *expected, "{request}");
    }
    assert!(setup.events().is_empty());
    let used = browser.ask(use_passkey("new", &id, shop)).await;
    assert_eq!(
        (&used["id"], &used["userHandle"]),
        (&json!(id), &json!("dXNlcg"))
    );
    assert!(used["signature"].is_string());
    assert_eq!(
        setup.events(),
        [Event::Given {
            browser: "Chrome".to_owned(),
            site: "shop.example".to_owned(),
            what: Given::Passkey,
        }]
    );
    for request in [
        use_passkey("new", &id, BANK),
        use_passkey("new", "x", shop),
        use_passkey("shop", &id, shop),
        use_passkey("card2", &id, shop),
    ] {
        assert_eq!(
            browser.ask(request.clone()).await,
            error("not_found"),
            "{request}"
        );
    }
    let again = create_passkey(shop, "maria", &["x", &id]);
    assert_eq!(browser.ask(again).await, error("passkey_exists"));
    assert!(setup.events().is_empty());
}

#[tokio::test]
async fn a_page_gets_no_passkeys_of_other_sites() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    for (address, site) in [
        ("http://bank.example", None),
        ("https://bank.example", Some("shop.example")),
        ("https://bank.example", Some("example")),
        ("https://me.github.io", Some("github.io")),
        ("https://bank.example.evil.org", Some("bank.example")),
    ] {
        let mut requests = [
            find_passkeys(address, site, &[]),
            use_passkey("bank", "x", address),
            create_passkey(address, "maria", &[]),
        ];
        for request in &mut requests {
            request["rpId"] = json!(site);
            assert_eq!(
                browser.ask(request.clone()).await,
                error("wrong_site"),
                "{request}"
            );
        }
    }
    let mut request = create_passkey(BANK, "maria", &[]);
    request["userId"] = "?".into();
    assert_eq!(browser.ask(request).await, error("invalid_message"));
    assert!(setup.events().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_passkey_that_is_not_saved_is_not_given() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    let request = || create_passkey(BANK, "maria", &[]);
    let (answer, id) = ask_and(&setup, &mut browser, request(), |saved| {
        setup.link.answer_passkey(&saved.passkey.id, false);
        // Two logins have the same user name
        assert_eq!(saved.entry_id, None);
        saved.passkey.id
    })
    .await;
    assert_eq!(answer, error("passkey_refused"));
    assert!(!setup.link.is_passkey_waited(&id));

    // The user locks the vault, or does nothing
    let (answer, ()) = ask_and(&setup, &mut browser, request(), |_| {
        setup.set_state(State::Locked);
        setup.link.forget();
    })
    .await;
    assert_eq!(answer, error("locked"));
    setup.set_state(State::Unlocked);
    let started = Instant::now();
    let (answer, ()) = ask_and(&setup, &mut browser, request(), |_| ()).await;
    assert_eq!(answer, error("passkey_refused"));
    assert!(started.elapsed() >= WAITING_TIME);

    // The site gives less time, but can't make the app wait longer than usual
    for (wait_time, expected) in [(50_000, 50), (u64::MAX, WAITING_TIME.as_secs())] {
        let mut request = request();
        request["waitTime"] = json!(wait_time);
        let started = Instant::now();
        let (answer, saved) = ask_and(&setup, &mut browser, request, |saved| saved).await;
        assert_eq!(answer, error("passkey_refused"));
        assert_eq!(started.elapsed().as_secs(), expected);
        assert!(saved.ends_at.abs_diff(now() + expected * 1000) < 10_000);
        assert!(!setup.link.answer_passkey(&saved.passkey.id, true));
    }

    // The page stops waiting
    let message = frame(request().to_string().as_bytes()).unwrap();
    browser.stream.write_all(&message).await.unwrap();
    while !setup.events().contains(&Event::Passkey) {
        tokio::task::yield_now().await;
    }
    let id = setup.link.take_passkey().unwrap().passkey.id;
    assert!(setup.link.is_passkey_waited(&id));
    drop(browser);
    while setup.link.is_passkey_waited(&id) {
        tokio::task::yield_now().await;
    }
    assert!(!setup.link.answer_passkey(&id, true));

    setup.link.vault.status.lock().unwrap().is_offline = true;
    let mut browser = Browser::new(&setup, 1);
    browser.sign_in().await;
    assert_eq!(browser.ask(request()).await, error("offline"));
}

#[tokio::test]
async fn strange_messages_and_entries() {
    let setup = setup();
    let mut browser = setup.paired(1).await;
    for message in [
        "",
        "{",
        "[]",
        "{}",
        r#"{"type":"list"}"#,
        r#"{"type":"find"}"#,
        "\u{0}",
    ] {
        let answer = browser.send(message.as_bytes()).await;
        assert_eq!(answer, Some(error("invalid_message")), "{message}");
    }
    let hello = json!({ "type": "hello", "protocol": 2, "key": browser.id() });
    let mut newer = Browser::new(&setup, 1);
    assert_eq!(newer.ask(hello).await, error("unsupported_protocol"));

    // A name can be very long, but the list must not be
    let long = "ä".repeat(500_000);
    let entries: Vec<_> = (0..3)
        .map(|_| ("long", login(&long, "bank.example")))
        .collect();
    *setup.link.vault.entries.lock().unwrap() = entries;
    let logins = browser.find(BANK).await["logins"].clone();
    assert_eq!(logins.as_array().unwrap().len(), 3);
    assert_eq!(
        logins[0]["name"].as_str().unwrap().chars().count(),
        MAX_LISTED_CHARS
    );
    assert_eq!(browser.get("long", BANK).await, error("too_long"));

    // Too long a message closes the connection
    let long = json!({ "type": "find", "address": "x".repeat(MAX_REQUEST_LEN) });
    assert_eq!(browser.send(long.to_string().as_bytes()).await, None);
}

#[tokio::test]
async fn the_number_of_connections_is_limited() {
    let setup = setup();
    let mut browsers = Vec::new();
    for number in 0..MAX_CONNECTIONS {
        let mut browser = Browser::new(&setup, number.try_into().unwrap());
        browser.hello().await;
        browsers.push(browser);
    }
    let mut extra = Browser::new(&setup, 100);
    assert_eq!(extra.send(b"{}").await, None);
}

#[test]
fn without_the_file_nothing_is_allowed() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("browsers.json");
    std::fs::write(&file, "damaged").unwrap();
    let settings = SettingsFile::open(file);
    assert!(!settings.get().is_enabled && settings.get().browsers.is_empty());
}
