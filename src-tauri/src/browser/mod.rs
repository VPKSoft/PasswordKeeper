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

//! Gives logins to the browser extension. The design is in `docs/browser-extension-plan.md`.

use install::Installer;
use known::SettingsFile;
use link::{Event, Link, SavedLogin, SavedPasskey, Vault, VaultStatus, WaitingBrowser};
use serde::Serialize;
use server_client::{codes, Error, ReadEntry, Result, ServerClient, State as VaultState};
use std::{sync::Arc, time::Duration};
use tauri::{async_runtime::JoinHandle, AppHandle, Emitter, Manager, State, UserAttentionType};

mod install;
mod known;
mod link;
mod login;
mod passkey;

/// Whether the user can turn the feature on. `false` hides it.
const IS_AVAILABLE: bool = true;

/// The event for the frontend. Its payload is an [`Event`].
const EVENT: &str = "browser";

struct AppVault(AppHandle);

impl Vault for AppVault {
    fn status(&self) -> VaultStatus {
        let status = self.0.state::<ServerClient>().status();
        let user = status.user.filter(|user| user.role != "admin");
        VaultStatus {
            state: if user.is_some() {
                status.state
            } else {
                VaultState::SignedOut
            },
            user_id: user.map(|user| user.id),
            is_offline: status.is_offline,
        }
    }

    async fn read(&self, id: Option<String>) -> Option<Vec<ReadEntry>> {
        let client = self.0.state::<ServerClient>();
        client.read_entries(id.as_deref()).await.ok()
    }

    fn notify(&self, event: Event) {
        if matches!(event, Event::Changed | Event::Saved | Event::Passkey) {
            // The user must continue in the app, which is behind the browser
            if let Some(window) = self.0.get_webview_window("main") {
                let _ = window.request_user_attention(Some(UserAttentionType::Informational));
            }
        }
        let _ = self.0.emit(EVENT, event);
    }
}

/// The browsers and the task that waits for them.
pub struct Browsers {
    link: Arc<Link<AppVault>>,
    installer: Arc<Installer>,
    running: tokio::sync::Mutex<Option<JoinHandle<()>>>,
}

type AppBrowsers<'a> = State<'a, Browsers>;

/// A paired browser, for displaying.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairedBrowser {
    id: String,
    name: String,
    paired_at: u64,
    used_at: u64,
}

/// What the view of the browsers shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatus {
    is_available: bool,
    is_enabled: bool,
    browsers: Vec<PairedBrowser>,
    waiting: Vec<WaitingBrowser>,
}

fn setup_failed(error: impl ToString) -> Error {
    Error {
        code: "browser_setup_failed".to_owned(),
        message: error.to_string(),
    }
}

/// Creates the module, and starts it if the user has turned it on.
///
/// # Arguments
/// * `app_handle` - The Tauri application handle.
pub fn create(app_handle: &AppHandle) -> tauri::Result<Browsers> {
    let folder = app_handle.path().app_local_data_dir()?;
    let root = if cfg!(windows) {
        "Software".into()
    } else {
        app_handle.path().home_dir()?
    };
    let settings = SettingsFile::open(folder.join("browsers.json"));
    let is_enabled = IS_AVAILABLE && settings.get().is_enabled;
    if is_enabled {
        let app_handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            // If this fails, the extension tells that the app isn't running
            let _ = app_handle.state::<Browsers>().start().await;
        });
    }
    Ok(Browsers {
        link: Arc::new(Link::new(AppVault(app_handle.clone()), settings)),
        installer: Arc::new(Installer {
            host_name: install::host_name(&app_handle.config().identifier),
            folder: folder.join("browser"),
            root,
        }),
        running: tokio::sync::Mutex::default(),
    })
}

impl Browsers {
    /// Installs the host program and starts waiting for the browsers.
    async fn start(&self) -> Result<()> {
        let mut running = self.running.lock().await;
        let installer = self.installer.clone();
        tauri::async_runtime::spawn_blocking(move || installer.install())
            .await
            .map_err(setup_failed)?
            .map_err(setup_failed)?;
        if let Some(old) = running.take() {
            old.abort();
            let _ = old.await;
        }
        let mut listener =
            browser_host::Listener::new(&self.installer.folder).map_err(setup_failed)?;
        let link = self.link.clone();
        *running = Some(tauri::async_runtime::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok(stream) => {
                        let link = link.clone();
                        tauri::async_runtime::spawn(async move {
                            // Ends with an error when the browser closes the connection
                            let _ = link.serve(stream).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
                }
            }
        }));
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        if let Some(running) = self.running.lock().await.take() {
            running.abort();
            let _ = running.await;
        }
        self.installer.uninstall().map_err(setup_failed)
    }

    /// Forgets what a browser has sent for saving, as when the view is locked.
    pub fn forget(&self) {
        self.link.forget();
    }

    fn status(&self) -> BrowserStatus {
        BrowserStatus {
            is_available: IS_AVAILABLE,
            is_enabled: self.link.is_enabled(),
            browsers: self
                .link
                .browsers()
                .into_iter()
                .map(|known| PairedBrowser {
                    id: link::to_id(&known.key),
                    name: known.name,
                    paired_at: known.paired_at,
                    used_at: known.used_at,
                })
                .collect(),
            waiting: self.link.waiting_browsers(),
        }
    }
}

/// Gets the paired browsers and those that wait for the user.
#[tauri::command]
pub async fn browser_status(browsers: AppBrowsers<'_>) -> Result<BrowserStatus> {
    Ok(browsers.status())
}

/// Turns the feature on or off.
#[tauri::command]
pub async fn browser_set_enabled(
    browsers: AppBrowsers<'_>,
    is_enabled: bool,
) -> Result<BrowserStatus> {
    if is_enabled {
        if !IS_AVAILABLE {
            return Err(setup_failed("Not available in this version."));
        }
        browsers.start().await?;
        browsers.link.set_enabled(true).map_err(setup_failed)?;
    } else {
        // First, so that nothing is answered even if the rest fails
        browsers.link.set_enabled(false).map_err(setup_failed)?;
        browsers.stop().await?;
    }
    Ok(browsers.status())
}

/// Accepts or refuses a browser that waits. Accepting needs an opened vault, so that nobody else at the computer can do it.
#[tauri::command]
pub async fn browser_answer(
    browsers: AppBrowsers<'_>,
    id: String,
    is_accepted: bool,
) -> Result<BrowserStatus> {
    if is_accepted && browsers.link.vault.status().state != VaultState::Unlocked {
        return Err(Error {
            code: codes::LOCKED.to_owned(),
            message: "The vault is locked.".to_owned(),
        });
    }
    let was_waiting = browsers
        .link
        .answer_browser(&id, is_accepted)
        .map_err(setup_failed)?;
    if is_accepted && !was_waiting {
        return Err(Error {
            code: "browser_not_waiting".to_owned(),
            message: "The browser doesn't wait any more.".to_owned(),
        });
    }
    Ok(browsers.status())
}

/// Removes a paired browser.
#[tauri::command]
pub async fn browser_remove(browsers: AppBrowsers<'_>, id: String) -> Result<BrowserStatus> {
    browsers.link.remove_browser(&id).map_err(setup_failed)?;
    Ok(browsers.status())
}

/// Gets the login that a browser has sent for saving. It is given only once.
#[tauri::command]
pub async fn browser_take_login(browsers: AppBrowsers<'_>) -> Result<Option<SavedLogin>> {
    Ok(browsers.link.take_login())
}

/// Gets the passkey that waits for saving. It is given only once.
#[tauri::command]
pub async fn browser_take_passkey(browsers: AppBrowsers<'_>) -> Result<Option<SavedPasskey>> {
    Ok(browsers.link.take_passkey())
}

/// Tells if the page still waits for the passkey.
#[tauri::command]
pub async fn browser_is_passkey_waited(browsers: AppBrowsers<'_>, id: String) -> Result<bool> {
    Ok(browsers.link.is_passkey_waited(&id))
}

/// Tells the page whether the passkey was saved. Returns `false` if the page no longer waits for it.
#[tauri::command]
pub async fn browser_answer_passkey(
    browsers: AppBrowsers<'_>,
    id: String,
    is_saved: bool,
) -> Result<bool> {
    Ok(browsers.link.answer_passkey(&id, is_saved))
}
