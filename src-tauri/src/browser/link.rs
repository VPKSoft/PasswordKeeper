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

//! Answers the extension. This is the only way to get something from the vault to a browser, so all of the rules are here.
//!
//! A connection starts with `hello` and `prove`, where the extension signs a random value to prove which browser it is.
//! The only other thing a browser that hasn't been accepted by the user can do is to ask for that with `pair`.

use super::{
    known::{now, BrowserKey, KnownBrowser, SettingsFile},
    login::Login,
    passkey::{self, Created, Passkey},
};
use crate::auth2fa::gen_secret_otpauth;
use base64::{engine::general_purpose::STANDARD, Engine};
use browser_host::{frame, message_len};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use server_client::{ReadEntry, State};
use site_match::Page;
use std::{
    cmp::Reverse,
    collections::{HashMap, VecDeque},
    future::Future,
    io,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::{oneshot, Semaphore},
    time::{timeout, Instant},
};
use zeroize::Zeroizing;

/// The version of the messages. The extension and the app are updated at different times.
const PROTOCOL: u32 = 1;

/// What the extension signs is this and the random value, so that the signature is good for nothing else.
const SIGNED_PREFIX: &[u8] = b"PasswordKeeper browser 1\0";

/// The longest message from the extension.
const MAX_REQUEST_LEN: usize = 64 * 1024;

/// The longest user name and password to give, and the longest text in a list. The browsers limit the size of an answer.
const MAX_VALUE_LEN: usize = 16 * 1024;
const MAX_LISTED_CHARS: usize = 200;
const MAX_LISTED: usize = 100;

const MAX_CONNECTIONS: usize = 8;

/// A connection where nothing happens is closed.
const IDLE_TIME: Duration = Duration::from_secs(10 * 60);

/// How long a request to be paired, and a login or a passkey to save, wait for the user.
const WAITING_TIME: Duration = Duration::from_secs(5 * 60);
const MAX_WAITING: usize = 3;

/// How many times a browser may do something in a minute.
const LIMIT_TIME: Duration = Duration::from_secs(60);
const MAX_FOUND: usize = 30;
const MAX_GIVEN: usize = 10;

/// What this needs from the rest of the app.
pub trait Vault: Send + Sync + 'static {
    fn status(&self) -> VaultStatus;
    /// Reads all entries, or the one with the ID.
    fn read(&self, id: Option<String>) -> impl Future<Output = Option<Vec<ReadEntry>>> + Send;
    fn notify(&self, event: Event);
}

#[derive(Clone, PartialEq)]
pub struct VaultStatus {
    /// An admin has no vault, so for them this is signed out.
    pub state: State,
    pub user_id: Option<String>,
    pub is_offline: bool,
}

/// What was given to a browser.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Given {
    Login,
    Code,
    /// Not the passkey itself, but an answer signed with it.
    Passkey,
}

/// Something the user should see.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Event {
    /// The list of browsers or requests has changed.
    Changed,
    /// Something was given to a browser.
    Given {
        browser: String,
        site: String,
        what: Given,
    },
    /// There is a login to save.
    Saved,
    /// There is a passkey to save.
    Passkey,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum Request {
    #[serde(rename_all = "camelCase")]
    Hello {
        protocol: u32,
        key: String,
    },
    Prove {
        signature: String,
    },
    Pair {
        name: String,
    },
    Find {
        address: String,
    },
    Get {
        id: String,
        address: String,
    },
    Code {
        id: String,
        address: String,
    },
    #[serde(rename_all = "camelCase")]
    Save {
        address: String,
        user_name: String,
        password: Zeroizing<String>,
    },
    #[serde(rename_all = "camelCase")]
    FindPasskeys {
        address: String,
        /// The site of the passkey, if the page tells it.
        rp_id: Option<String>,
        /// The passkeys that the page accepts. Empty means all of them.
        allowed: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    UsePasskey {
        address: String,
        rp_id: Option<String>,
        id: String,
        passkey_id: String,
        challenge: String,
    },
    #[serde(rename_all = "camelCase")]
    CreatePasskey {
        address: String,
        rp_id: Option<String>,
        user_id: String,
        user_name: String,
        challenge: String,
        /// The passkeys that the user already has. Another one isn't created for the same account.
        excluded: Vec<String>,
        /// How long the page still waits, in milliseconds. The site chooses it.
        wait_time: Option<u64>,
    },
}

/// Why a request was refused. The extension has a text for each.
type Refusal = &'static str;

type Answer = Result<Zeroizing<Vec<u8>>, Refusal>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HelloAnswer {
    protocol: u32,
    challenge: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProveAnswer {
    is_paired: bool,
    /// Only for a paired browser.
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<State>,
    /// Tells the extension that this version of the app has passkeys.
    has_passkeys: bool,
    /// The code to compare, if this browser is waiting for the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
}

#[derive(Serialize)]
struct PairAnswer {
    code: String,
}

#[derive(Serialize)]
struct FindAnswer {
    logins: Vec<FoundLogin>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FoundLogin {
    id: String,
    name: String,
    user_name: String,
    is_shared: bool,
    has_code: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GetAnswer<'a> {
    user_name: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CodeAnswer {
    code: String,
    /// As seconds since 1970.
    valid_until: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveAnswer {
    is_received: bool,
}

#[derive(Serialize)]
struct FindPasskeysAnswer {
    passkeys: Vec<FoundPasskey>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FoundPasskey {
    id: String,
    passkey_id: String,
    name: String,
    user_name: String,
    is_shared: bool,
    /// Tells apart those of the same user.
    created_at: u64,
}

#[derive(Serialize)]
struct ErrorAnswer {
    error: Refusal,
}

fn to_answer(value: &impl Serialize) -> Answer {
    // Large enough that growing doesn't leave copies of a password in memory
    let mut json = Zeroizing::new(Vec::with_capacity(4 * MAX_VALUE_LEN));
    serde_json::to_writer(&mut *json, value).map_err(|_| "failed")?;
    Ok(json)
}

/// A browser waiting for the user to accept it.
struct PairRequest {
    key: BrowserKey,
    name: String,
    code: String,
    asked_at: Instant,
}

/// A browser that waits, for displaying.
#[derive(Serialize)]
pub struct WaitingBrowser {
    pub id: String,
    pub name: String,
    pub code: String,
}

/// A login that the user wants to save. It waits until the user finishes saving it in the app.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLogin {
    /// The host of the page, for a name.
    pub name: String,
    /// The site to save.
    pub site: String,
    pub user_name: String,
    pub password: Zeroizing<String>,
    /// The login with the same site and user name, if there is exactly one.
    pub entry_id: Option<String>,
}

struct WaitingLogin {
    login: SavedLogin,
    user_id: Option<String>,
    asked_at: Instant,
}

/// A passkey that must be saved before the page gets it, so that the user isn't left without it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPasskey {
    /// The host of the page, for a name.
    pub name: String,
    /// The site to save.
    pub site: String,
    pub passkey: Passkey,
    /// The login with the same site and user name, if there is exactly one.
    pub entry_id: Option<String>,
    /// When the page stops waiting, in milliseconds since 1970.
    pub ends_at: u64,
}

struct WaitingPasskey {
    id: String,
    /// Missing when the app has started to save it.
    passkey: Option<SavedPasskey>,
    user_id: Option<String>,
    /// Closed when the page no longer waits.
    answer: oneshot::Sender<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Limited {
    Finding,
    Giving,
    /// Creating or using a passkey.
    Passkeys,
}

#[derive(Default)]
struct Waiting {
    browsers: Vec<PairRequest>,
    login: Option<WaitingLogin>,
    passkey: Option<WaitingPasskey>,
    used: HashMap<(BrowserKey, Limited), VecDeque<Instant>>,
}

/// What is known of the other end of a connection.
#[derive(Default)]
struct Connection {
    challenge: Option<[u8; 32]>,
    key: BrowserKey,
    is_proven: bool,
}

/// The connections from the browsers to the vault.
pub struct Link<V> {
    pub vault: V,
    settings: Mutex<SettingsFile>,
    waiting: Mutex<Waiting>,
    connections: Semaphore,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_waiting(asked_at: Instant) -> bool {
    asked_at.elapsed() < WAITING_TIME
}

/// Makes a text from the extension or an entry suitable for a list.
fn to_listed(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_LISTED_CHARS)
        .collect()
}

pub fn to_id(key: &BrowserKey) -> String {
    STANDARD.encode(key)
}

fn from_id(id: &str) -> Option<BrowserKey> {
    STANDARD.decode(id).ok()?.try_into().ok()
}

fn new_code() -> Result<String, Refusal> {
    let number = getrandom::u32().map_err(|_| "failed")? % 1_000_000;
    Ok(format!("{:03} {:03}", number / 1000, number % 1000))
}

impl<V: Vault> Link<V> {
    pub fn new(vault: V, settings: SettingsFile) -> Self {
        Self {
            vault,
            settings: Mutex::new(settings),
            waiting: Mutex::default(),
            connections: Semaphore::new(MAX_CONNECTIONS),
        }
    }

    pub fn is_enabled(&self) -> bool {
        lock(&self.settings).get().is_enabled
    }

    pub fn set_enabled(&self, is_enabled: bool) -> io::Result<()> {
        if !is_enabled {
            *lock(&self.waiting) = Waiting::default();
        }
        lock(&self.settings).change(|settings| settings.is_enabled = is_enabled)
    }

    pub fn browsers(&self) -> Vec<KnownBrowser> {
        lock(&self.settings).get().browsers.clone()
    }

    pub fn waiting_browsers(&self) -> Vec<WaitingBrowser> {
        let waiting = lock(&self.waiting);
        let browsers = waiting.browsers.iter();
        browsers
            .filter(|request| is_waiting(request.asked_at))
            .map(|request| WaitingBrowser {
                id: to_id(&request.key),
                name: request.name.clone(),
                code: request.code.clone(),
            })
            .collect()
    }

    /// Ends the waiting of a browser. Tells if it was waiting.
    pub fn answer_browser(&self, id: &str, is_accepted: bool) -> io::Result<bool> {
        let Some(key) = from_id(id) else {
            return Ok(false);
        };
        let mut waiting = lock(&self.waiting);
        waiting
            .browsers
            .retain(|request| is_waiting(request.asked_at));
        let Some(position) = waiting.browsers.iter().position(|r| r.key == key) else {
            return Ok(false);
        };
        if is_accepted {
            let name = waiting.browsers[position].name.clone();
            let time = now();
            lock(&self.settings).change(|settings| {
                settings.browsers.retain(|known| known.key != key);
                settings.browsers.push(KnownBrowser {
                    name,
                    key,
                    paired_at: time,
                    used_at: time,
                });
            })?;
        }
        waiting.browsers.remove(position);
        Ok(true)
    }

    /// Forgets a paired browser. Also a connection that is open stops working.
    pub fn remove_browser(&self, id: &str) -> io::Result<()> {
        let key = from_id(id);
        lock(&self.settings).change(|settings| {
            settings.browsers.retain(|known| Some(known.key) != key);
        })
    }

    /// Gives the login that waits for saving, but only once and to the same user.
    pub fn take_login(&self) -> Option<SavedLogin> {
        let status = self.vault.status();
        let waiting = lock(&self.waiting).login.take()?;
        let is_same = status.state == State::Unlocked && status.user_id == waiting.user_id;
        (is_same && is_waiting(waiting.asked_at)).then_some(waiting.login)
    }

    /// Gives the passkey that waits for saving, but only once and to the same user.
    pub fn take_passkey(&self) -> Option<SavedPasskey> {
        let status = self.vault.status();
        let mut waiting = lock(&self.waiting);
        let passkey = waiting.passkey.as_mut()?;
        let is_same = status.state == State::Unlocked && status.user_id == passkey.user_id;
        if !is_same || passkey.answer.is_closed() {
            waiting.passkey = None;
            return None;
        }
        passkey.passkey.take()
    }

    /// Tells if the page still waits for the passkey. If it doesn't, saving would leave one that the site doesn't know.
    pub fn is_passkey_waited(&self, id: &str) -> bool {
        lock(&self.waiting)
            .passkey
            .as_ref()
            .is_some_and(|waiting| waiting.id == id && !waiting.answer.is_closed())
    }

    /// Ends the waiting of a page. Tells if the page still waited for the passkey.
    pub fn answer_passkey(&self, id: &str, is_saved: bool) -> bool {
        let waiting = lock(&self.waiting).passkey.take_if(|p| p.id == id);
        waiting.is_some_and(|waiting| waiting.answer.send(is_saved).is_ok())
    }

    /// Forgets the login and the passkey that wait for saving. Nothing else of the vault is kept here.
    pub fn forget(&self) {
        let mut waiting = lock(&self.waiting);
        waiting.login = None;
        waiting.passkey = None;
    }

    /// Answers the messages of a connection until it closes.
    pub async fn serve(&self, mut stream: impl AsyncRead + AsyncWrite + Unpin) -> io::Result<()> {
        let Ok(_permit) = self.connections.try_acquire() else {
            return Ok(());
        };
        let mut connection = Connection::default();
        loop {
            let mut header = [0; 4];
            timeout(IDLE_TIME, stream.read_exact(&mut header)).await??;
            let len = message_len(header)?;
            if len > MAX_REQUEST_LEN {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut message = Zeroizing::new(vec![0; len]);
            timeout(IDLE_TIME, stream.read_exact(&mut message)).await??;
            // The extension sends nothing before it has got the answer, so this notices when it stops waiting
            let mut next = [0];
            let answer = tokio::select! {
                biased;
                answer = self.answer(&mut connection, &message) => answer,
                _ = stream.read(&mut next) => return Ok(()),
            };
            let answer = match answer {
                Ok(answer) => answer,
                Err(error) => to_answer(&ErrorAnswer { error }).map_err(io::Error::other)?,
            };
            stream.write_all(&Zeroizing::new(frame(&answer)?)).await?;
            stream.flush().await?;
        }
    }

    async fn answer(&self, connection: &mut Connection, message: &[u8]) -> Answer {
        if !self.is_enabled() {
            return Err("disabled");
        }
        let request = serde_json::from_slice(message).map_err(|_| "invalid_message")?;
        match request {
            Request::Hello { protocol, key } => return hello(connection, protocol, &key),
            Request::Prove { signature } => return self.prove(connection, &signature),
            _ => {}
        }
        if !connection.is_proven {
            return Err("not_paired");
        }
        let key = connection.key;
        if let Request::Pair { name } = &request {
            return self.pair(key, name);
        }
        // Checked each time, as the user can remove the browser
        let browser = lock(&self.settings).find(&key).cloned();
        let browser = browser.ok_or("not_paired")?;
        match self.vault.status().state {
            State::Unlocked => {}
            State::Locked => return Err("locked"),
            State::SignedOut => return Err("signed_out"),
        }
        match request {
            Request::Find { address } => self.find(key, &address).await,
            Request::Get { id, address } => self.get(&browser, id, &address).await,
            Request::Code { id, address } => self.code(&browser, id, &address).await,
            Request::Save {
                address,
                user_name,
                password,
            } => self.save(key, &address, user_name, password).await,
            Request::FindPasskeys {
                address,
                rp_id,
                allowed,
            } => self.find_passkeys(key, &address, rp_id, &allowed).await,
            Request::UsePasskey {
                address,
                rp_id,
                id,
                passkey_id,
                challenge,
            } => {
                let (page, site) = passkey_page(&address, rp_id)?;
                self.use_passkey(&browser, &page, &site, id, &passkey_id, &challenge)
                    .await
            }
            Request::CreatePasskey {
                address,
                rp_id,
                user_id,
                user_name,
                challenge,
                excluded,
                wait_time,
            } => {
                let (page, site) = passkey_page(&address, rp_id)?;
                self.check_limit(key, Limited::Passkeys)?;
                self.check_new_passkey(&site, &excluded).await?;
                let (passkey, created) = passkey::create(
                    &site,
                    &user_id,
                    &to_listed(&user_name),
                    &challenge,
                    &page.origin(),
                    now(),
                )
                .ok_or("invalid_message")?;
                let wait_time = wait_time.map_or(WAITING_TIME, Duration::from_millis);
                self.save_passkey(&page, passkey, &created, wait_time.min(WAITING_TIME))
                    .await
            }
            _ => Err("invalid_message"),
        }
    }

    fn prove(&self, connection: &mut Connection, signature: &str) -> Answer {
        // Good for only one try
        let challenge = connection.challenge.take().ok_or("invalid_message")?;
        let signed = [SIGNED_PREFIX, &challenge].concat();
        let signature = STANDARD.decode(signature).ok();
        let signature = signature.and_then(|bytes| Signature::from_slice(&bytes).ok());
        let is_right = VerifyingKey::from_bytes(&connection.key)
            .ok()
            .zip(signature)
            .is_some_and(|(key, signature)| key.verify_strict(&signed, &signature).is_ok());
        if !is_right {
            return Err("wrong_signature");
        }
        connection.is_proven = true;
        let key = connection.key;
        let mut settings = lock(&self.settings);
        let is_paired = settings.find(&key).is_some();
        if is_paired {
            // Only for displaying, so failing doesn't matter
            let _ = settings.change(|settings| {
                for known in settings.browsers.iter_mut().filter(|b| b.key == key) {
                    known.used_at = now();
                }
            });
        }
        drop(settings);
        let waiting = lock(&self.waiting);
        let request = waiting
            .browsers
            .iter()
            .find(|request| request.key == key && is_waiting(request.asked_at));
        to_answer(&ProveAnswer {
            is_paired,
            state: is_paired.then(|| self.vault.status().state),
            has_passkeys: is_paired,
            code: request.map(|request| request.code.clone()),
        })
    }

    fn pair(&self, key: BrowserKey, name: &str) -> Answer {
        let code = {
            let mut waiting = lock(&self.waiting);
            waiting
                .browsers
                .retain(|request| is_waiting(request.asked_at));
            match waiting.browsers.iter().find(|r| r.key == key) {
                Some(request) => request.code.clone(),
                None if waiting.browsers.len() >= MAX_WAITING => return Err("too_many_requests"),
                None => {
                    // Random, so that another program asking at the same time gets another code than what the user sees
                    // in the browser
                    let code = new_code()?;
                    waiting.browsers.push(PairRequest {
                        key,
                        name: to_listed(name).chars().take(50).collect(),
                        code: code.clone(),
                        asked_at: Instant::now(),
                    });
                    code
                }
            }
        };
        self.vault.notify(Event::Changed);
        to_answer(&PairAnswer { code })
    }

    /// Limits how much a harmful extension could get before the user notices.
    fn check_limit(&self, key: BrowserKey, action: Limited) -> Result<(), Refusal> {
        let max = match action {
            Limited::Finding => MAX_FOUND,
            Limited::Giving | Limited::Passkeys => MAX_GIVEN,
        };
        let mut waiting = lock(&self.waiting);
        let times = waiting.used.entry((key, action)).or_default();
        while times.front().is_some_and(|t| t.elapsed() >= LIMIT_TIME) {
            times.pop_front();
        }
        if times.len() >= max {
            return Err("too_many_requests");
        }
        times.push_back(Instant::now());
        Ok(())
    }

    /// Reads the logins of the page: all of them, or the one with the ID.
    async fn read_logins(&self, page: &Page, id: Option<String>) -> Result<Vec<Login>, Refusal> {
        let mut logins = self.read_all(id).await?;
        logins.retain(|login| login.is_for(page));
        Ok(logins)
    }

    /// Reads the logins of all sites, or the one with the ID. The caller must check that the page may get them.
    async fn read_all(&self, id: Option<String>) -> Result<Vec<Login>, Refusal> {
        let before = self.vault.status();
        let entries = self.vault.read(id).await;
        // Reading takes a while, so the user may have locked the vault
        if before.state != State::Unlocked || self.vault.status() != before {
            return Err("locked");
        }
        let logins = entries.unwrap_or_default();
        Ok(logins.iter().filter_map(Login::read).collect())
    }

    /// Reads the login the user chose. The reason isn't told if it isn't for the page.
    async fn read_login(&self, page: &Page, id: String) -> Result<Login, Refusal> {
        let logins = self.read_logins(page, Some(id.clone())).await?;
        let login = logins.into_iter().find(|login| login.id == id);
        login.ok_or("not_found")
    }

    async fn find(&self, key: BrowserKey, address: &str) -> Answer {
        let page = Page::parse(address).ok_or("not_a_site")?;
        self.check_limit(key, Limited::Finding)?;
        let mut logins: Vec<_> = self
            .read_logins(&page, None)
            .await?
            .iter()
            .map(|login| FoundLogin {
                id: login.id.clone(),
                name: to_listed(&login.name),
                user_name: to_listed(&login.user_name),
                is_shared: login.is_shared,
                has_code: !login.otp_auth_key.is_empty(),
            })
            .collect();
        logins.sort_by_cached_key(|login| (login.name.to_lowercase(), login.user_name.clone()));
        logins.truncate(MAX_LISTED);
        to_answer(&FindAnswer { logins })
    }

    async fn get(&self, browser: &KnownBrowser, id: String, address: &str) -> Answer {
        let page = Page::parse(address).ok_or("not_a_site")?;
        self.check_limit(browser.key, Limited::Giving)?;
        let login = self.read_login(&page, id).await?;
        if login.user_name.len() > MAX_VALUE_LEN || login.password.len() > MAX_VALUE_LEN {
            return Err("too_long");
        }
        let answer = to_answer(&GetAnswer {
            user_name: &login.user_name,
            password: &login.password,
        });
        self.tell_given(browser, &page, Given::Login);
        answer
    }

    async fn code(&self, browser: &KnownBrowser, id: String, address: &str) -> Answer {
        let page = Page::parse(address).ok_or("not_a_site")?;
        self.check_limit(browser.key, Limited::Giving)?;
        let login = self.read_login(&page, id).await?;
        let result = gen_secret_otpauth(login.otp_auth_key.to_string());
        if !result.success {
            return Err("no_code");
        }
        self.tell_given(browser, &page, Given::Code);
        to_answer(&CodeAnswer {
            code: result.key,
            valid_until: result.valid_until,
        })
    }

    fn tell_given(&self, browser: &KnownBrowser, page: &Page, what: Given) {
        self.vault.notify(Event::Given {
            browser: browser.name.clone(),
            site: page.name(),
            what,
        });
    }

    async fn save(
        &self,
        key: BrowserKey,
        address: &str,
        user_name: String,
        password: Zeroizing<String>,
    ) -> Answer {
        let page = Page::parse(address).ok_or("not_a_site")?;
        self.check_limit(key, Limited::Giving)?;
        if self.vault.status().is_offline {
            return Err("offline");
        }
        if user_name.len() > MAX_VALUE_LEN || password.len() > MAX_VALUE_LEN {
            return Err("too_long");
        }
        let user_id = self.vault.status().user_id;
        let logins = self.read_logins(&page, None).await?;
        let mut same = logins.into_iter().filter(|l| l.user_name == user_name);
        let entry_id = match (same.next(), same.next()) {
            (Some(login), None) => Some(login.id),
            _ => None,
        };
        lock(&self.waiting).login = Some(WaitingLogin {
            login: SavedLogin {
                name: page.name(),
                site: page.site(),
                user_name,
                password,
                entry_id,
            },
            user_id,
            asked_at: Instant::now(),
        });
        self.vault.notify(Event::Saved);
        to_answer(&SaveAnswer { is_received: true })
    }

    async fn find_passkeys(
        &self,
        key: BrowserKey,
        address: &str,
        rp_id: Option<String>,
        allowed: &[String],
    ) -> Answer {
        let (_, site) = passkey_page(address, rp_id)?;
        self.check_limit(key, Limited::Finding)?;
        let mut passkeys = Vec::new();
        for login in self.read_all(None).await? {
            let suitable = login.passkeys.iter().filter(|passkey| {
                passkey.rp_id == site && (allowed.is_empty() || allowed.contains(&passkey.id))
            });
            passkeys.extend(suitable.map(|passkey| FoundPasskey {
                id: login.id.clone(),
                passkey_id: passkey.id.clone(),
                name: to_listed(&login.name),
                user_name: to_listed(&passkey.user_name),
                is_shared: login.is_shared,
                created_at: passkey.created_at,
            }));
        }
        // The newest one first, as the site may not know the older ones any more
        passkeys.sort_by_cached_key(|found| {
            let newest = Reverse(found.created_at);
            (found.name.to_lowercase(), found.user_name.clone(), newest)
        });
        passkeys.truncate(MAX_LISTED);
        to_answer(&FindPasskeysAnswer { passkeys })
    }

    async fn use_passkey(
        &self,
        browser: &KnownBrowser,
        page: &Page,
        site: &str,
        id: String,
        passkey_id: &str,
        challenge: &str,
    ) -> Answer {
        self.check_limit(browser.key, Limited::Passkeys)?;
        let logins = self.read_all(Some(id.clone())).await?;
        let passkey = logins
            .iter()
            .filter(|login| login.id == id)
            .flat_map(|login| &login.passkeys)
            .find(|passkey| passkey.id == passkey_id && passkey.rp_id == site)
            .ok_or("not_found")?;
        let used = passkey
            .sign_in(challenge, &page.origin())
            .ok_or("passkey_failed")?;
        self.tell_given(browser, page, Given::Passkey);
        to_answer(&used)
    }

    /// Checks that a new passkey can be saved and that the user doesn't already have one for the account.
    async fn check_new_passkey(&self, site: &str, excluded: &[String]) -> Result<(), Refusal> {
        if self.vault.status().is_offline {
            return Err("offline");
        }
        let logins = self.read_all(None).await?;
        let mut passkeys = logins.iter().flat_map(|login| &login.passkeys);
        if passkeys.any(|passkey| passkey.rp_id == site && excluded.contains(&passkey.id)) {
            return Err("passkey_exists");
        }
        Ok(())
    }

    /// Gives a new passkey to the page only after the user has saved it.
    async fn save_passkey(
        &self,
        page: &Page,
        passkey: Passkey,
        created: &Created,
        wait_time: Duration,
    ) -> Answer {
        let user_id = self.vault.status().user_id;
        let logins = self.read_logins(page, None).await?;
        let mut same = logins
            .into_iter()
            .filter(|login| login.user_name == passkey.user_name);
        let entry_id = match (same.next(), same.next()) {
            (Some(login), None) => Some(login.id),
            _ => None,
        };
        let (answer, answered) = oneshot::channel();
        lock(&self.waiting).passkey = Some(WaitingPasskey {
            id: passkey.id.clone(),
            passkey: Some(SavedPasskey {
                name: page.name(),
                site: page.site(),
                passkey,
                entry_id,
                ends_at: now() + wait_time.as_millis() as u64,
            }),
            user_id,
            answer,
        });
        self.vault.notify(Event::Passkey);
        match timeout(wait_time, answered).await {
            Ok(Ok(true)) => to_answer(created),
            _ if self.vault.status().state != State::Unlocked => Err("locked"),
            _ => Err("passkey_refused"),
        }
    }
}

/// Reads the page and the site of its passkeys.
fn passkey_page(address: &str, rp_id: Option<String>) -> Result<(Page, String), Refusal> {
    let page = Page::parse(address).ok_or("not_a_site")?;
    let site = page.passkey_site(rp_id.as_deref()).ok_or("wrong_site")?;
    Ok((page, site))
}

fn hello(connection: &mut Connection, protocol: u32, key: &str) -> Answer {
    *connection = Connection::default();
    if protocol != PROTOCOL {
        return Err("unsupported_protocol");
    }
    connection.key = from_id(key).ok_or("invalid_message")?;
    let mut challenge = [0; 32];
    getrandom::fill(&mut challenge).map_err(|_| "failed")?;
    connection.challenge = Some(challenge);
    to_answer(&HelloAnswer {
        protocol: PROTOCOL,
        challenge: STANDARD.encode(challenge),
    })
}

#[cfg(test)]
mod tests;
