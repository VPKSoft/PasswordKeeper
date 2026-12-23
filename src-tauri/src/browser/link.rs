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
};
use crate::auth2fa::gen_secret_otpauth;
use base64::{engine::general_purpose::STANDARD, Engine};
use browser_host::{frame, message_len};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use server_client::{ReadEntry, State};
use site_match::Page;
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    io,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::Semaphore,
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

/// How long a request to be paired and a login to save wait for the user.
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

/// Something the user should see.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Event {
    /// The list of browsers or requests has changed.
    Changed,
    /// A login or a one-time code was given to a browser.
    #[serde(rename_all = "camelCase")]
    Given {
        browser: String,
        site: String,
        is_code: bool,
    },
    /// There is a login to save.
    Saved,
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Limited {
    Finding,
    Giving,
}

#[derive(Default)]
struct Waiting {
    browsers: Vec<PairRequest>,
    login: Option<WaitingLogin>,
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

    /// Forgets the login that waits for saving. Nothing else of the vault is kept here.
    pub fn forget(&self) {
        lock(&self.waiting).login = None;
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
            let answer = match self.answer(&mut connection, &message).await {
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
            Limited::Giving => MAX_GIVEN,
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
        let before = self.vault.status();
        let entries = self.vault.read(id).await;
        // Reading takes a while, so the user may have locked the vault
        if before.state != State::Unlocked || self.vault.status() != before {
            return Err("locked");
        }
        let logins = entries.unwrap_or_default();
        Ok(logins
            .iter()
            .filter_map(Login::read)
            .filter(|login| login.is_for(page))
            .collect())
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
        self.tell_given(browser, &page, false);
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
        self.tell_given(browser, &page, true);
        to_answer(&CodeAnswer {
            code: result.key,
            valid_until: result.valid_until,
        })
    }

    fn tell_given(&self, browser: &KnownBrowser, page: &Page, is_code: bool) {
        self.vault.notify(Event::Given {
            browser: browser.name.clone(),
            site: page.name(),
            is_code,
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
