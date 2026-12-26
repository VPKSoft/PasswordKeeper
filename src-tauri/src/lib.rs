/*
MIT License

Copyright (c) 2023 Petteri Kautonen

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

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use arboard::Clipboard;
use auth2fa::{gen_secret_otpauth, Auth2FAResult};
use config::{get_app_config, get_config_path, set_app_config, AppConfig};
use encryption::{decrypt_small_file, encrypt_small_file};
use fonts::get_font_families;
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tokio::{fs::File, io::AsyncReadExt};

mod auth2fa;
mod browser;
mod config;
mod encryption;
mod export_file;
mod fonts;
mod server;
mod system_lock;

/// Keeps the window from moving to another page. The window has no address bar, so the page would look like the app.
fn stay_in_app<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("stay-in-app")
        .on_navigation(|_, url| is_app_url(url, tauri::is_dev()))
        .build()
}

/// Tells if an address belongs to the app itself. During development the pages come from the Vite server.
fn is_app_url(url: &tauri::Url, is_dev: bool) -> bool {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) => true,
        ("http" | "https", Some("tauri.localhost"), None) => true,
        ("http", Some(_), Some(1420)) => is_dev,
        _ => false,
    }
}

/// The arguments for WebView2. Only the Rust side connects to the server, so the page needs no network at all. The content
/// security policy doesn't cover opening pages, downloads and WebRTC, and WebView2 sends the request of a page before
/// `stay_in_app` stops it.
const BROWSER_ARGUMENTS: &str = concat!(
    // The defaults of wry, which these arguments replace
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
    " --autoplay-policy=no-user-gesture-required",
    // No address is found, not even an IP address. The pages and commands of the app don't use the network
    " --host-resolver-rules=\"MAP * ~NOTFOUND\"",
    // WebRTC could still send UDP packets to an IP address
    " --webrtc-ip-handling-policy=disable_non_proxied_udp",
);

/// Keeps the page from using the network. Works only on Windows, as the other systems don't have these arguments.
fn block_network(config: &mut tauri::Config) {
    for window in &mut config.app.windows {
        window.additional_browser_args = Some(BROWSER_ARGUMENTS.to_owned());
    }
}

/// Run the Tauri application.
#[tokio::main]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub async fn run() {
    let runtime = tokio::runtime::Handle::current();
    let mut context = tauri::generate_context!();
    // During development the pages come from the Vite server
    if !tauri::is_dev() {
        block_network(context.config_mut());
    }
    tauri::Builder::default()
        .setup(|app| {
            app.manage(server::create_client(app.handle()));
            app.manage(browser::create(app.handle())?);
            system_lock::start(app.handle());
            Ok(())
        })
        .plugin(stay_in_app())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            save_file,
            load_file,
            export_file::load_export_file,
            load_settings,
            get_font_families_data,
            save_settings,
            gen_otpauth,
            clear_clipboard,
            load_image_file,
            server::server_status,
            server::server_is_setup_required,
            server::server_trust,
            server::server_open_invitation,
            server::server_create_keys,
            server::server_discard_keys,
            server::server_create_admin,
            server::server_accept_invitation,
            server::server_sign_in,
            server::server_recover,
            server::server_lock,
            server::server_unlock,
            server::server_sign_out,
            server::server_change_password,
            server::server_account_key,
            server::server_sessions,
            server::server_revoke_session,
            server::server_users,
            server::server_invite_user,
            server::server_renew_invitation,
            server::server_update_user,
            server::server_delete_user,
            server::server_transfer_admin,
            server::server_audit_log,
            server::server_remove_copy,
            server::server_vault_sync,
            server::server_vault_contents,
            server::server_create_directory,
            server::server_create_shared_directory,
            server::server_share_targets,
            server::server_set_directory_access,
            server::server_create_group,
            server::server_set_group_members,
            server::server_groups,
            server::server_add_group,
            server::server_rename_group,
            server::server_delete_group,
            server::server_add_group_member,
            server::server_remove_group_member,
            server::server_update_directory,
            server::server_delete_directory,
            server::server_change_entries,
            server::server_entry_revisions,
            server::server_deleted_entries,
            server::server_settings,
            server::server_save_settings,
            browser::browser_status,
            browser::browser_set_enabled,
            browser::browser_answer,
            browser::browser_remove,
            browser::browser_take_login,
            browser::browser_take_passkey,
            browser::browser_is_passkey_waited,
            browser::browser_answer_passkey,
        ])
        .build(context)
        .expect("error while running tauri application")
        .run(move |app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                server::sign_out_on_exit(app_handle, &runtime);
            }
        });
}

/// Saves the specified JSON data into a file encrypted with the specified password.
///
/// # Arguments
/// * `json_data` - The JSON data to encrypt into the file contents.
/// * `file_name` - The file name to save the data into.
/// * `password` - The password to use for the data encryption.
///
/// # Returns
/// * `bool` value indicating whether the save operation was successful.
#[tauri::command]
async fn save_file(json_data: String, file_name: String, password: String) -> bool {
    let result = !encrypt_small_file(&file_name, &password, &json_data).is_err();
    result
}

/// Sets the clipboard text to an empty `String` if the specified `current_supposed_value` matches the current clipboard content as `String`.
///
/// # Arguments
/// * `current_supposed_value` - the `String` value the clipboard is supposed to contain in order to clear the clipboard value.
///
/// # Returns
/// `true` if the clipboard data was successfully reset; `false` otherwise.
#[tauri::command]
async fn clear_clipboard(current_supposed_value: String) -> bool {
    let mut clipboard = Clipboard::new().unwrap();

    let current_text = match clipboard.get_text() {
        Ok(text) => text,
        Err(_) => "".to_string(),
    };

    let mut result = false;

    if current_text == current_supposed_value {
        result = match clipboard.set_text("".to_string()) {
            Ok(_) => true,
            Err(_) => false,
        };
    }

    result
}

/// A result struct for the `load_file` function.
#[derive(Serialize, Deserialize)]
struct StringResult {
    /// The file contents as JSON if the result was successful.
    value: String,
    /// A value indicating whether the `load_file` function succeeded.
    error: bool,
}

#[derive(Serialize, Deserialize)]
struct StringListResult {
    value: Vec<String>,
    error: bool,
}

/// Loads the system font families for the frontend in alphabetic order.
///
/// # Returns
/// A `StringListResult` value with the font families and a flag indicating whether an error occurred.
#[tauri::command]
async fn get_font_families_data() -> StringListResult {
    let result = match get_font_families() {
        Ok(family_vec) => StringListResult {
            error: false,
            value: family_vec,
        },
        Err(_) => StringListResult {
            error: true,
            value: Vec::new(),
        },
    };

    result
}

/// Generates an OTPAuth key with the specified OTPAuth URL.
/// # Arguments
///
/// * `otpauth` - The OTPAuth URL.
///
/// # Returns
/// An `Auth2FAResult` `struct` value.
///
/// # Remarks
/// * In case of error the the `Auth2FAResult.success` value is set to `false`.
#[tauri::command]
async fn gen_otpauth(otpauth: String) -> Auth2FAResult {
    gen_secret_otpauth(otpauth)
}

/// Loads a file requested by the frontend.
/// # Arguments
///
/// * `file_name` - the file to load.
/// * `password` - the password to use for decryption.
///
/// # Returns
/// A `StringResult` indicating success or failure with the file contents decrypted.
#[tauri::command]
async fn load_file(file_name: String, password: String) -> StringResult {
    let result = match decrypt_small_file(&file_name, &password) {
        Ok(v) => StringResult {
            value: v,
            error: false,
        },
        Err(e) => StringResult {
            value: e.to_string(),
            error: true,
        },
    };
    result
}

/// Loads an image file requested by the frontend.
/// # Arguments
///
/// * `file_name` - the file to load.
///
/// # Returns
/// A `Result<Vec<u8>, String>` indicating success or failure with the file contents.
#[tauri::command(async)]
async fn load_image_file(file_name: String) -> Result<Vec<u8>, String> {
    let mut file = match File::open(file_name).await {
        Ok(v) => v,
        Err(e) => {
            return Err(e.to_string());
        }
    };

    let mut buffer = Vec::new();

    match file.read_to_end(&mut buffer).await {
        Ok(_) => Ok(buffer),
        Err(e) => {
            return Err(e.to_string());
        }
    }
}

/// Loads the application settings requested by the frontend.
///
/// # Returns
/// Application settings.
#[tauri::command(async)]
async fn load_settings(app_handle: tauri::AppHandle) -> AppConfig {
    let cfg_path: String = get_config_path(&app_handle).await;
    get_app_config(&cfg_path).await
}

/// Saves the settings passed from the frontend.
///
/// # Arguments
///
/// `config` - the application configuration.
///
/// # Returns
/// `true` if the settings were saved successfully; `false` otherwise.
#[tauri::command(async)]
async fn save_settings(config: AppConfig, app_handle: tauri::AppHandle) -> bool {
    let cfg_path = get_config_path(&app_handle).await;
    set_app_config(&cfg_path, config).await
}

#[cfg(test)]
mod tests {
    use super::is_app_url;

    #[test]
    fn the_window_stays_in_the_app() {
        let is_allowed = |url: &str, is_dev| is_app_url(&url.parse().unwrap(), is_dev);
        for url in ["tauri://localhost/", "http://tauri.localhost/index.html"] {
            assert!(is_allowed(url, false), "{url}");
        }
        for url in [
            "https://example.com/",
            "http://localhost:1420/",
            "http://tauri.localhost.example.com/",
            "http://tauri.localhost:8000/",
            "http://tauri.localhost@example.com/",
            "file:///C:/page.html",
            "data:text/html,page",
        ] {
            assert!(!is_allowed(url, false), "{url}");
        }
        assert!(is_allowed("http://localhost:1420/", true));
        assert!(!is_allowed("https://example.com/", true));
    }
}
