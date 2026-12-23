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

use crate::{
    account_keys::AccountKeyStore,
    api::Api,
    data::SyncedData,
    error::codes,
    keys::{self, PasswordCheck, Vault},
    known_servers::{KnownServers, ServerCode},
    models::*,
    offline::{OfflineCopy, OfflineStore},
    Error, Result,
};
use reqwest::Method;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::json;
use std::{
    mem,
    sync::{atomic::AtomicBool, Arc, Mutex, MutexGuard, PoisonError},
};
use vault_crypto::{AccountKey, DerivedKeys, RecoveryKey, UserKey};
use zeroize::Zeroizing;

mod sharing;
mod vault;

/// The shortest accepted new master password, in characters.
pub const MIN_PASSWORD_LEN: usize = 12;

/// How much of the recovery key the user types to show that it has been written down.
const CONFIRMATION_LEN: usize = 8;

const NO_BODY: Option<&()> = None;

/// The keys for an account that is being created or recovered.
#[derive(Clone)]
struct PendingKeys {
    account_key: AccountKey,
    recovery_key: RecoveryKey,
}

struct Session {
    api: Api,
    user: UserInfo,
    tokens: tokio::sync::Mutex<Tokens>,
    account_key: AccountKey,
    is_account_key_saved: bool,
    secrets: Mutex<Secrets>,
    /// Still encrypted, so locking doesn't erase it.
    data: Mutex<SyncedData>,
    /// Held while synchronizing.
    sync: tokio::sync::Mutex<()>,
    has_synced: AtomicBool,
    /// Whether the vault was opened from the copy on this device. Then there are no tokens.
    is_offline: bool,
    /// Whether to keep a copy on this device. Held while saving or removing it.
    keeps_copy: Mutex<bool>,
}

struct Secrets {
    password: PasswordCheck,
    sealed: Option<VaultKeys>,
    /// Empty when locked.
    unlocked: Option<Unlocked>,
}

struct Unlocked {
    /// The admin has none.
    vault: Option<Vault>,
}

/// What the app had when it started signing in.
struct Login {
    account_key: AccountKey,
    password: PasswordCheck,
    vault: Option<Vault>,
    lock_count: u64,
}

#[derive(Default)]
struct Shared {
    session: Option<Arc<Session>>,
    pending: Option<PendingKeys>,
    /// Grows when the app is locked, so that a sign-in that was going on doesn't leave the keys in memory.
    lock_count: u64,
}

/// The connection to a server, and the keys of the signed-in user.
pub struct ServerClient {
    store: Arc<dyn AccountKeyStore>,
    offline: Arc<dyn OfflineStore>,
    known_servers: KnownServers,
    device_name: String,
    shared: Mutex<Shared>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing is left half changed if a thread panics
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn normalize_user_name(user_name: &str) -> String {
    user_name.trim().to_lowercase()
}

fn check_new_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(Error::new(
            codes::PASSWORD_TOO_SHORT,
            "The password is too short.",
        ));
    }
    Ok(())
}

pub(crate) fn normalize_key_text(text: &str) -> Zeroizing<String> {
    let mut normalized = Zeroizing::new(String::with_capacity(text.len()));
    normalized.extend(
        text.chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            }),
    );
    normalized
}

/// Checks the end of the recovery key, or the whole key.
fn check_confirmation(recovery_key: &RecoveryKey, typed: &str) -> Result<()> {
    let typed = normalize_key_text(typed);
    let key = normalize_key_text(&recovery_key.to_text());
    if typed.len() >= CONFIRMATION_LEN && key.ends_with(typed.as_str()) {
        Ok(())
    } else {
        Err(Error::new(
            codes::WRONG_CONFIRMATION,
            "The recovery key was not confirmed.",
        ))
    }
}

/// Reads an invitation: the address of the server, and the token and the server code, which browsers wouldn't send to
/// the server. There is no code if the certificate is from a certificate authority.
fn parse_invitation(text: &str) -> Result<(&str, &str, Option<ServerCode>)> {
    let invalid = || Error::new(codes::INVALID_INVITATION, "The invitation is not complete.");
    let (server, secret) = text.trim().split_once("/#").ok_or_else(invalid)?;
    let (token, code) = match secret.split_once('.') {
        Some((token, code)) => (token, Some(ServerCode::parse(code).map_err(|_| invalid())?)),
        None => (secret, None),
    };
    if token.is_empty() {
        return Err(invalid());
    }
    Ok((server, token, code))
}

impl ServerClient {
    /// Creates a client. The name tells the user which device a session belongs to.
    pub fn new(
        store: impl AccountKeyStore,
        offline: impl OfflineStore,
        known_servers: KnownServers,
        device_name: &str,
    ) -> Self {
        let device_name: String = device_name.trim().chars().take(100).collect();
        Self {
            store: Arc::new(store),
            offline: Arc::new(offline),
            known_servers,
            device_name: if device_name.is_empty() {
                "PasswordKeeper".to_owned()
            } else {
                device_name
            },
            shared: Mutex::default(),
        }
    }

    /// Tells if someone is signed in.
    pub fn status(&self) -> Status {
        let Some(session) = self.session() else {
            return Status {
                state: State::SignedOut,
                server: None,
                server_code: None,
                user: None,
                fingerprint: None,
                is_account_key_saved: false,
                is_offline: false,
                synced_at: None,
            };
        };
        let synced_at = lock(&session.data).synced_at;
        let secrets = lock(&session.secrets);
        let vault = secrets.unlocked.as_ref().and_then(|u| u.vault.as_ref());
        Status {
            state: if secrets.unlocked.is_some() {
                State::Unlocked
            } else {
                State::Locked
            },
            server: Some(session.api.address().to_owned()),
            server_code: session.api.code().map(ToString::to_string),
            user: Some(session.user.clone()),
            fingerprint: vault.and_then(Vault::fingerprint),
            is_account_key_saved: session.is_account_key_saved,
            is_offline: session.is_offline,
            synced_at,
        }
    }

    /// Tells if the server still needs its admin account.
    pub async fn is_setup_required(&self, server: &str) -> Result<bool> {
        let state: SetupState = self
            .connect(server)?
            .send(Method::GET, "/api/setup", NO_BODY, None)
            .await?;
        Ok(state.required)
    }

    /// Prepares the connection to a server, which must have the same key as before if this device knows it.
    fn connect(&self, server: &str) -> Result<Api> {
        let api = Api::new(server, None)?;
        match self.known_servers.get(api.address()) {
            Some(code) => Api::new(server, Some(code)),
            None => Ok(api),
        }
    }

    /// Checks that the server has the key of the code the user has got, and remembers it in place of an earlier one.
    pub async fn trust_server(&self, server: &str, code: &str) -> Result<()> {
        let code = ServerCode::parse(code)?;
        let api = Api::new(server, Some(code.clone()))?;
        let answer: Result<SetupState> = api.send(Method::GET, "/api/setup", NO_BODY, None).await;
        match answer {
            Ok(_) => {
                self.known_servers.set(api.address(), code);
                Ok(())
            }
            Err(error) if error.is(codes::SERVER_KEY_CHANGED) => {
                Err(Error::new(codes::WRONG_SERVER_CODE, error.message))
            }
            Err(error) => Err(error),
        }
    }

    /// Opens an invitation. Its server code is remembered if the server has the right key.
    ///
    /// An invitation can't replace a known code, as it may come from someone else than the admin.
    async fn connect_with_invitation<'a>(
        &self,
        invitation: &'a str,
    ) -> Result<(Api, &'a str, OpenedInvitation)> {
        let (server, token, code) = parse_invitation(invitation)?;
        let mut api = self.connect(server)?;
        if let Some(code) = code {
            match api.code() {
                Some(known) if *known != code => {
                    return Err(Error::new(
                        codes::SERVER_KEY_CHANGED,
                        "The invitation has another server code than before.",
                    ))
                }
                Some(_) => {}
                None => api = Api::new(server, Some(code))?,
            }
        }
        let body = json!({ "token": token });
        let opened = api
            .send(Method::POST, "/api/invitations/open", Some(&body), None)
            .await?;
        if let Some(code) = api.code() {
            self.known_servers.set(api.address(), code.clone());
        }
        Ok((api, token, opened))
    }

    /// Tells who an invitation is for.
    pub async fn open_invitation(&self, invitation: &str) -> Result<Invitee> {
        let (api, _, opened) = self.connect_with_invitation(invitation).await?;
        Ok(Invitee {
            server: api.address().to_owned(),
            user_name: opened.user_name,
            display_name: opened.display_name,
            is_admin: opened.is_admin,
        })
    }

    /// Creates the keys for an account, to be written down before the account is created or recovered.
    ///
    /// They stay the same until they are used or discarded, so correcting a mistake doesn't change them.
    pub fn create_keys(&self) -> Result<NewKeys> {
        let mut shared = lock(&self.shared);
        let pending = match shared.pending.take() {
            Some(pending) => pending,
            None => PendingKeys {
                account_key: AccountKey::generate()?,
                recovery_key: RecoveryKey::generate()?,
            },
        };
        let pending = shared.pending.insert(pending);
        Ok(NewKeys {
            account_key: pending.account_key.to_text().to_string(),
            recovery_key: pending.recovery_key.to_text().to_string(),
        })
    }

    /// Forgets the keys that were not used.
    pub fn discard_keys(&self) {
        lock(&self.shared).pending = None;
    }

    fn confirmed_keys(&self, confirmation: &str) -> Result<PendingKeys> {
        let pending = lock(&self.shared).pending.clone().ok_or_else(|| {
            Error::new(
                codes::WRONG_CONFIRMATION,
                "The keys have not been created yet.",
            )
        })?;
        check_confirmation(&pending.recovery_key, confirmation)?;
        Ok(pending)
    }

    /// Creates the admin account with the code from the log of the server, and signs in.
    pub async fn create_admin(
        &self,
        server: &str,
        code: &str,
        user_name: &str,
        display_name: &str,
        password: Zeroizing<String>,
        confirmation: &str,
    ) -> Result<Status> {
        check_new_password(&password)?;
        let pending = self.confirmed_keys(confirmation)?;
        let lock_count = self.lock_count();
        let api = self.connect(server)?;
        let kdf = keys::new_kdf_settings()?;
        let derived = keys::derive(password, pending.account_key.clone(), &kdf).await?;
        let body = json!({
            "code": code.trim(),
            "userName": normalize_user_name(user_name),
            "displayName": display_name.trim(),
            "password": keys::seal_password(kdf.clone(), &derived, None)?,
            "recovery": keys::seal_recovery(&pending.recovery_key, None)?,
            "deviceName": self.device_name,
        });
        let signed_in = api
            .send(Method::POST, "/api/setup/admin", Some(&body), None)
            .await?;
        let login = Login {
            account_key: pending.account_key,
            password: PasswordCheck::new(kdf, &derived),
            vault: None,
            lock_count,
        };
        Ok(self.start_session(api, signed_in, login).await)
    }

    /// Creates the account an invitation is for, and signs in.
    pub async fn accept_invitation(
        &self,
        invitation: &str,
        password: Zeroizing<String>,
        confirmation: &str,
    ) -> Result<Status> {
        check_new_password(&password)?;
        let pending = self.confirmed_keys(confirmation)?;
        let lock_count = self.lock_count();
        let (api, token, opened) = self.connect_with_invitation(invitation).await?;
        let vault = if opened.is_admin {
            None
        } else {
            Some(Vault::create(keys::parse_user_id(&opened.user_id)?)?)
        };
        let user_key = vault.as_ref().map(|vault| &vault.user_key);
        let sealed_keys = match &vault {
            Some(vault) => vault.sealed_keys()?,
            None => None,
        };
        let kdf = keys::new_kdf_settings()?;
        let derived = keys::derive(password, pending.account_key.clone(), &kdf).await?;
        let body = json!({
            "token": token,
            "password": keys::seal_password(kdf.clone(), &derived, user_key)?,
            "recovery": keys::seal_recovery(&pending.recovery_key, user_key)?,
            "keys": sealed_keys,
            "deviceName": self.device_name,
        });
        let signed_in = api
            .send(Method::POST, "/api/invitations/accept", Some(&body), None)
            .await?;
        let login = Login {
            account_key: pending.account_key,
            password: PasswordCheck::new(kdf, &derived),
            vault,
            lock_count,
        };
        Ok(self.start_session(api, signed_in, login).await)
    }

    /// Signs in. The account key is needed only if this device doesn't have it.
    ///
    /// If the server doesn't answer, the copy of the vault on this device is opened for reading.
    pub async fn sign_in(
        &self,
        server: &str,
        user_name: &str,
        password: Zeroizing<String>,
        account_key: Option<Zeroizing<String>>,
    ) -> Result<Status> {
        let lock_count = self.lock_count();
        let api = self.connect(server)?;
        let user_name = normalize_user_name(user_name);
        // First, so that a wrong address is noticed before asking for the account key
        let body = json!({ "userName": user_name });
        let answer: Result<KdfSettings> = api
            .send(Method::POST, "/api/auth/prelogin", Some(&body), None)
            .await;
        let (kdf, copy) = match answer {
            Ok(kdf) => (kdf, None),
            // A proxy in front of the server answers with an error if the server is down
            Err(error) if error.is(codes::CONNECTION_FAILED) || error.is(codes::SERVER_ERROR) => {
                let copy = self.load_copy(api.address(), &user_name).await;
                let copy = copy.ok_or(error)?;
                (copy.kdf.clone(), Some(copy))
            }
            Err(error) => return Err(error),
        };
        let account_key = match account_key {
            Some(text) => AccountKey::from_text(&text)
                .map_err(|error| Error::new(codes::INVALID_ACCOUNT_KEY, error.to_string()))?,
            None => self
                .load_account_key(api.address(), &user_name)
                .await
                .ok_or_else(|| {
                    Error::new(
                        codes::ACCOUNT_KEY_NEEDED,
                        "This device doesn't have the account key.",
                    )
                })?,
        };
        if let Some(copy) = copy {
            return self
                .open_copy(api, copy, password, account_key, lock_count)
                .await;
        }
        let derived = keys::derive(password, account_key.clone(), &kdf).await?;
        let body = json!({
            "userName": user_name,
            "authKey": keys::auth_key_bytes(&derived),
            "deviceName": self.device_name,
        });
        let signed_in = api
            .send(Method::POST, "/api/auth/login", Some(&body), None)
            .await?;
        let login = Login {
            account_key,
            vault: open_vault(&signed_in, &derived)?,
            password: PasswordCheck::new(kdf, &derived),
            lock_count,
        };
        Ok(self.start_session(api, signed_in, login).await)
    }

    /// Sets a new password with the recovery key, changes the account key and the recovery key, and signs in.
    pub async fn recover(
        &self,
        server: &str,
        user_name: &str,
        recovery_key: Zeroizing<String>,
        password: Zeroizing<String>,
        confirmation: &str,
    ) -> Result<Status> {
        check_new_password(&password)?;
        let old_keys = RecoveryKey::from_text(&recovery_key)
            .map_err(|error| Error::new(codes::INVALID_RECOVERY_KEY, error.to_string()))?
            .derive_keys()?;
        let pending = self.confirmed_keys(confirmation)?;
        let lock_count = self.lock_count();
        let api = self.connect(server)?;
        let user_name = normalize_user_name(user_name);
        let recovery_auth_key = keys::auth_key_bytes(&old_keys);
        let body = json!({ "userName": user_name, "recoveryAuthKey": recovery_auth_key });
        let info: RecoveryInfo = api
            .send(Method::POST, "/api/auth/recover/open", Some(&body), None)
            .await?;
        let user_id = keys::parse_user_id(&info.user_id)?;
        let user_key = info
            .recovery_wrapped_user_key
            .map(|wrapped| UserKey::unwrap(user_id, &old_keys.wrapping_key, &wrapped.0))
            .transpose()?;

        let kdf = keys::new_kdf_settings()?;
        let derived = keys::derive(password, pending.account_key.clone(), &kdf).await?;
        let body = json!({
            "userName": user_name,
            "recoveryAuthKey": recovery_auth_key,
            "password": keys::seal_password(kdf.clone(), &derived, user_key.as_ref())?,
            "recovery": keys::seal_recovery(&pending.recovery_key, user_key.as_ref())?,
            "deviceName": self.device_name,
        });
        let signed_in = api
            .send(Method::POST, "/api/auth/recover", Some(&body), None)
            .await?;
        let login = Login {
            account_key: pending.account_key,
            vault: open_vault(&signed_in, &derived)?,
            password: PasswordCheck::new(kdf, &derived),
            lock_count,
        };
        Ok(self.start_session(api, signed_in, login).await)
    }

    async fn start_session(&self, api: Api, signed_in: SignedIn, login: Login) -> Status {
        let is_account_key_saved = self
            .save_account_key(api.address(), &signed_in.user.user_name, &login.account_key)
            .await;
        // Synchronizing continues from the copy on this device
        let data = self
            .load_copy(api.address(), &signed_in.user.user_name)
            .await
            .filter(|copy| signed_in.vault.is_some() && copy.user.id == signed_in.user.id)
            .map(|copy| copy.data)
            .unwrap_or_default();
        self.set_session(api, signed_in, login, is_account_key_saved, data, false)
    }

    /// Opens the vault from the copy on this device.
    async fn open_copy(
        &self,
        api: Api,
        copy: OfflineCopy,
        password: Zeroizing<String>,
        account_key: AccountKey,
        lock_count: u64,
    ) -> Result<Status> {
        let derived = keys::derive(password, account_key.clone(), &copy.kdf).await?;
        let user_id = keys::parse_user_id(&copy.user.id)?;
        let vault = Vault::open(user_id, &derived.wrapping_key, &copy.keys).map_err(|_| {
            Error::new(
                codes::WRONG_PASSWORD,
                "The master password or the account key is wrong.",
            )
        })?;
        let is_account_key_saved = self
            .save_account_key(api.address(), &copy.user.user_name, &account_key)
            .await;
        let login = Login {
            account_key,
            password: PasswordCheck::new(copy.kdf, &derived),
            vault: Some(vault),
            lock_count,
        };
        let signed_in = SignedIn {
            user: copy.user,
            tokens: Tokens {
                access_token: String::new(),
                refresh_token: String::new(),
            },
            vault: Some(copy.keys),
        };
        Ok(self.set_session(api, signed_in, login, is_account_key_saved, copy.data, true))
    }

    fn set_session(
        &self,
        api: Api,
        signed_in: SignedIn,
        login: Login,
        is_account_key_saved: bool,
        data: SyncedData,
        is_offline: bool,
    ) -> Status {
        let mut secrets = Secrets {
            password: login.password,
            sealed: signed_in.vault,
            unlocked: Some(Unlocked { vault: login.vault }),
        };
        {
            let mut shared = lock(&self.shared);
            if shared.lock_count != login.lock_count {
                secrets.unlocked = None;
            }
            shared.pending = None;
            shared.session = Some(Arc::new(Session {
                api,
                user: signed_in.user,
                tokens: tokio::sync::Mutex::new(signed_in.tokens),
                account_key: login.account_key,
                is_account_key_saved,
                secrets: Mutex::new(secrets),
                data: Mutex::new(data),
                sync: tokio::sync::Mutex::default(),
                has_synced: AtomicBool::new(false),
                is_offline,
                keeps_copy: Mutex::new(!is_offline),
            }));
        }
        self.status()
    }

    async fn load_account_key(&self, server: &str, user_name: &str) -> Option<AccountKey> {
        let store = self.store.clone();
        let (server, user_name) = (server.to_owned(), user_name.to_owned());
        tokio::task::spawn_blocking(move || store.load(&server, &user_name))
            .await
            .ok()
            .flatten()
    }

    async fn save_account_key(&self, server: &str, user_name: &str, key: &AccountKey) -> bool {
        let store = self.store.clone();
        let (server, user_name, key) = (server.to_owned(), user_name.to_owned(), key.clone());
        tokio::task::spawn_blocking(move || store.save(&server, &user_name, &key))
            .await
            .unwrap_or(false)
    }

    async fn load_copy(&self, server: &str, user_name: &str) -> Option<OfflineCopy> {
        let offline = self.offline.clone();
        let (server, user_name) = (server.to_owned(), normalize_user_name(user_name));
        tokio::task::spawn_blocking(move || OfflineCopy::read(&offline.load(&server, &user_name)?))
            .await
            .ok()
            .flatten()
    }

    /// Saves the encrypted vault on this device. Nothing else depends on it, so a failure is not an error.
    async fn save_copy(&self, session: &Arc<Session>) {
        let (offline, session) = (self.offline.clone(), session.clone());
        let _ = tokio::task::spawn_blocking(move || {
            let keeps_copy = lock(&session.keeps_copy);
            if !*keeps_copy {
                return;
            }
            let copy = {
                let secrets = lock(&session.secrets);
                secrets.sealed.as_ref().and_then(|keys| {
                    let data = lock(&session.data);
                    OfflineCopy::write(&session.user, &secrets.password.kdf, keys, &data)
                })
            };
            if let Some(copy) = copy {
                let user_name = normalize_user_name(&session.user.user_name);
                offline.save(session.api.address(), &user_name, &copy);
            }
        })
        .await;
    }

    fn lock_count(&self) -> u64 {
        lock(&self.shared).lock_count
    }

    /// Erases the keys from memory. The session stays, but can't be used before unlocking.
    pub fn lock(&self) {
        let mut shared = lock(&self.shared);
        shared.lock_count += 1;
        shared.pending = None;
        if let Some(session) = &shared.session {
            lock(&session.secrets).unlocked = None;
        }
    }

    /// Opens the keys again with the master password. Doesn't need the server.
    pub async fn unlock(&self, password: Zeroizing<String>) -> Result<Status> {
        let lock_count = self.lock_count();
        let session = self.session().ok_or_else(signed_out)?;
        let derived = self.check_password(&session, password).await?;
        let sealed = lock(&session.secrets).sealed.clone();
        let vault = match sealed {
            Some(sealed) => {
                let user_id = keys::parse_user_id(&session.user.id)?;
                Some(Vault::open(user_id, &derived.wrapping_key, &sealed)?)
            }
            None => None,
        };
        {
            let shared = lock(&self.shared);
            if shared.lock_count == lock_count {
                lock(&session.secrets).unlocked = Some(Unlocked { vault });
            }
        }
        Ok(self.status())
    }

    /// Ends the session, also if the server can't be reached.
    pub async fn sign_out(&self) {
        let session = lock(&self.shared).session.take();
        if let Some(session) = session {
            lock(&session.secrets).unlocked = None;
            if session.is_offline {
                return;
            }
            let _: Result<()> = self
                .send_authorized(&session, Method::POST, "/api/auth/logout", NO_BODY)
                .await;
        }
    }

    /// Removes the copy of the vault from this device and ends the session. The next sign-in gets everything again.
    ///
    /// This is also the way to continue if the server has been restored from a backup and its data is therefore older.
    pub async fn remove_copy(&self) -> Result<()> {
        let session = self.session().ok_or_else(signed_out)?;
        let is_removed = {
            let mut keeps_copy = lock(&session.keeps_copy);
            let kept = mem::replace(&mut *keeps_copy, false);
            let user_name = normalize_user_name(&session.user.user_name);
            let is_removed = self.offline.remove(session.api.address(), &user_name);
            if !is_removed {
                *keeps_copy = kept;
            }
            is_removed
        };
        if !is_removed {
            return Err(Error::new(
                codes::COPY_NOT_REMOVED,
                "The copy could not be removed.",
            ));
        }
        self.sign_out().await;
        Ok(())
    }

    /// Changes the master password. Other devices are signed out.
    pub async fn change_password(
        &self,
        current: Zeroizing<String>,
        new: Zeroizing<String>,
    ) -> Result<()> {
        check_new_password(&new)?;
        let session = self.unlocked_session()?;
        let current = self.check_password(&session, current).await?;
        let kdf = keys::new_kdf_settings()?;
        let derived = keys::derive(new, session.account_key.clone(), &kdf).await?;
        let password = {
            let secrets = lock(&session.secrets);
            let unlocked = secrets.unlocked.as_ref().ok_or_else(locked)?;
            let user_key = unlocked.vault.as_ref().map(|vault| &vault.user_key);
            keys::seal_password(kdf.clone(), &derived, user_key)?
        };
        let body = json!({
            "currentAuthKey": keys::auth_key_bytes(&current),
            "password": password,
        });
        let _: () = self
            .send_authorized(&session, Method::POST, "/api/auth/password", Some(&body))
            .await?;
        {
            let mut secrets = lock(&session.secrets);
            secrets.password = PasswordCheck::new(kdf, &derived);
            if let (Some(sealed), Some(wrapped)) = (&mut secrets.sealed, password.wrapped_user_key)
            {
                sealed.wrapped_user_key = wrapped;
            }
        }
        // So that the new password also opens the copy
        self.save_copy(&session).await;
        Ok(())
    }

    /// Gets the account key, for signing in on another device.
    pub async fn account_key(&self, password: Zeroizing<String>) -> Result<Zeroizing<String>> {
        let session = self.unlocked_session()?;
        self.check_password(&session, password).await?;
        Ok(session.account_key.to_text())
    }

    /// Gets the places where the user is signed in.
    pub async fn sessions(&self) -> Result<Vec<SessionInfo>> {
        self.send(Method::GET, "/api/me/sessions", NO_BODY).await
    }

    /// Signs out another device.
    pub async fn revoke_session(&self, id: &str) -> Result<()> {
        self.send(Method::DELETE, &id_path("/api/me/sessions", id)?, NO_BODY)
            .await
    }

    /// Gets all users. Only for the admin, like everything below.
    pub async fn users(&self) -> Result<Vec<ManagedUser>> {
        self.send(Method::GET, "/api/admin/users", NO_BODY).await
    }

    /// Creates a user, who gets the account by accepting the invitation.
    pub async fn invite_user(
        &self,
        user_name: &str,
        display_name: &str,
        role: &str,
    ) -> Result<Invitation> {
        let body = json!({
            "userName": normalize_user_name(user_name),
            "displayName": display_name.trim(),
            "role": role,
        });
        self.send_for_invitation("/api/admin/users", Some(&body))
            .await
    }

    /// Creates a new invitation. The earlier one stops working.
    pub async fn renew_invitation(&self, user_id: &str) -> Result<Invitation> {
        let path = id_path("/api/admin/users", user_id)? + "/invitation";
        self.send_for_invitation(&path, NO_BODY).await
    }

    /// Changes the name or role of a user, or disables or enables them.
    pub async fn update_user(&self, user_id: &str, changes: &UserChanges) -> Result<()> {
        let path = id_path("/api/admin/users", user_id)?;
        self.send(Method::PATCH, &path, Some(changes)).await
    }

    /// Deletes a user and their data.
    pub async fn delete_user(&self, user_id: &str) -> Result<()> {
        let path = id_path("/api/admin/users", user_id)?;
        self.send(Method::DELETE, &path, NO_BODY).await
    }

    /// Invites the next admin, who replaces the current one by accepting.
    pub async fn transfer_admin(
        &self,
        password: Zeroizing<String>,
        user_name: &str,
        display_name: &str,
    ) -> Result<Invitation> {
        let session = self.unlocked_session()?;
        let current = self.check_password(&session, password).await?;
        let body = json!({
            "currentAuthKey": keys::auth_key_bytes(&current),
            "userName": normalize_user_name(user_name),
            "displayName": display_name.trim(),
        });
        self.send_for_invitation("/api/admin/transfer", Some(&body))
            .await
    }

    /// Gets the latest hundred events, or those before the given one.
    pub async fn audit_log(&self, before: Option<i64>) -> Result<Vec<AuditEvent>> {
        let path = match before {
            Some(id) => format!("/api/admin/audit-log?before={id}"),
            None => "/api/admin/audit-log".to_owned(),
        };
        self.send(Method::GET, &path, NO_BODY).await
    }

    async fn send_for_invitation(
        &self,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<Invitation> {
        let session = self.unlocked_session()?;
        let created: CreatedInvitation = self
            .send_authorized(&session, Method::POST, path, body)
            .await?;
        let code = session.api.code();
        let code = code.map(|code| format!(".{code}")).unwrap_or_default();
        Ok(Invitation {
            text: format!("{}/#{}{code}", session.api.address(), created.token),
            expires_at: created.expires_at,
        })
    }

    async fn check_password(
        &self,
        session: &Session,
        password: Zeroizing<String>,
    ) -> Result<DerivedKeys> {
        let check = lock(&session.secrets).password.clone();
        let derived = keys::derive(password, session.account_key.clone(), &check.kdf).await?;
        if check.matches(&derived) {
            Ok(derived)
        } else {
            Err(Error::new(
                codes::WRONG_PASSWORD,
                "The master password is wrong.",
            ))
        }
    }

    fn session(&self) -> Option<Arc<Session>> {
        lock(&self.shared).session.clone()
    }

    fn unlocked_session(&self) -> Result<Arc<Session>> {
        let session = self.session().ok_or_else(signed_out)?;
        if lock(&session.secrets).unlocked.is_none() {
            return Err(locked());
        }
        Ok(session)
    }

    async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        let session = self.unlocked_session()?;
        self.send_authorized(&session, method, path, body).await
    }

    /// Sends a request with the access token, and gets new tokens if it is too old.
    async fn send_authorized<T: DeserializeOwned>(
        &self,
        session: &Arc<Session>,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
    ) -> Result<T> {
        if session.is_offline {
            return Err(Error::new(
                codes::OFFLINE,
                "The vault was opened without a connection.",
            ));
        }
        let token = session.tokens.lock().await.access_token.clone();
        let mut result = session
            .api
            .send(method.clone(), path, body, Some(&token))
            .await;
        if matches!(&result, Err(error) if error.is(codes::UNAUTHORIZED)) {
            result = match self.refresh(session, &token).await {
                Ok(token) => session.api.send(method, path, body, Some(&token)).await,
                Err(error) => Err(error),
            };
        }
        match result {
            Err(error) if error.is(codes::UNAUTHORIZED) || error.is(codes::SESSION_ENDED) => {
                self.forget_session(session);
                Err(Error::new(
                    codes::SESSION_ENDED,
                    "The session has ended. Sign in again.",
                ))
            }
            result => result,
        }
    }

    async fn refresh(&self, session: &Session, old_access_token: &str) -> Result<String> {
        // Held during the request, as using the same refresh token twice would end the session
        let mut tokens = session.tokens.lock().await;
        if tokens.access_token == old_access_token {
            let body = json!({ "refreshToken": tokens.refresh_token });
            *tokens = session
                .api
                .send(Method::POST, "/api/auth/refresh", Some(&body), None)
                .await?;
        }
        Ok(tokens.access_token.clone())
    }

    fn forget_session(&self, session: &Arc<Session>) {
        lock(&session.secrets).unlocked = None;
        let mut shared = lock(&self.shared);
        if shared
            .session
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, session))
        {
            shared.session = None;
        }
    }

    /// Replaces the access token with a wrong one, as if it was too old.
    #[doc(hidden)]
    pub async fn break_access_token_for_test(&self) {
        if let Some(session) = self.session() {
            session.tokens.lock().await.access_token = "too-old".to_owned();
        }
    }
}

fn open_vault(signed_in: &SignedIn, derived: &DerivedKeys) -> Result<Option<Vault>> {
    let Some(sealed) = &signed_in.vault else {
        return Ok(None);
    };
    let user_id = keys::parse_user_id(&signed_in.user.id)?;
    Vault::open(user_id, &derived.wrapping_key, sealed).map(Some)
}

/// Makes a path with an ID, which can't contain anything that would change the path.
fn id_path(path: &str, id: &str) -> Result<String> {
    Ok(format!("{path}/{}", keys::parse_user_id(id)?))
}

fn signed_out() -> Error {
    Error::new(codes::SIGNED_OUT, "Nobody is signed in.")
}

fn locked() -> Error {
    Error::new(codes::LOCKED, "The master password is needed.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MemoryStore, NoOfflineStore};

    #[test]
    fn confirmation_needs_the_end_of_the_recovery_key() {
        let key = RecoveryKey::generate().unwrap();
        let text = key.to_text();
        let end = &text[text.len() - 8..];
        for typed in [
            end.to_owned(),
            end.to_lowercase(),
            format!(" {end} "),
            text.to_string(),
        ] {
            assert!(check_confirmation(&key, &typed).is_ok());
        }
        for typed in ["", &end[1..], &text[..12], "????????"] {
            assert!(check_confirmation(&key, typed).is_err());
        }
    }

    #[test]
    fn new_keys_stay_the_same_until_discarded_or_locked() {
        let client = ServerClient::new(
            MemoryStore::default(),
            NoOfflineStore,
            KnownServers::default(),
            "test",
        );
        let first = client.create_keys().unwrap().recovery_key;
        assert_eq!(client.create_keys().unwrap().recovery_key, first);
        client.discard_keys();
        let second = client.create_keys().unwrap().recovery_key;
        assert_ne!(second, first);
        client.lock();
        assert_ne!(client.create_keys().unwrap().recovery_key, second);
    }

    #[test]
    fn invitations_need_a_server_and_a_token() {
        let (server, token, code) =
            parse_invitation(" https://passwords.example.com/#abc_-1 ").unwrap();
        assert_eq!(server, "https://passwords.example.com");
        assert_eq!(token, "abc_-1");
        assert!(code.is_none());
        let text = "https://nas:8443/#abc.1DSMHY-G3H5RC-93P0FK-BKPRJQ-YEFCG4";
        let (server, token, code) = parse_invitation(text).unwrap();
        assert_eq!((server, token), ("https://nas:8443", "abc"));
        assert_eq!(code.unwrap().to_string(), &text[text.len() - 34..]);
        for text in [
            "",
            "abc",
            "https://passwords.example.com/",
            "https://passwords.example.com/#",
            // Without a part of the code, the certificate would be checked in another way
            "https://passwords.example.com/#abc.",
            "https://passwords.example.com/#abc.1DSMHY",
            "https://passwords.example.com/#.1DSMHY-G3H5RC-93P0FK-BKPRJQ-YEFCG4",
        ] {
            assert!(parse_invitation(text).is_err(), "{text}");
        }
    }

    #[test]
    fn ids_cannot_change_the_path() {
        assert!(id_path("/api/admin/users", "../audit-log").is_err());
        assert!(id_path("/api/admin/users", "0193f0a0-0000-7000-8000-000000000001").is_ok());
    }
}
