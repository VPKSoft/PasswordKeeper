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

//! Locks the app when the user locks the system or switches to another user, or when the computer goes to sleep.
//!
//! The keys are erased here and not only when the page asks for it, as the page may not run any more before the computer
//! sleeps.

use crate::{browser::Browsers, server};
use server_client::ServerClient;
use tauri::{AppHandle, Emitter, Manager};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// The event for the frontend, which hides what it shows. It has no payload.
const EVENT: &str = "system-locked";

/// Starts to wait for the signals of the system. If they aren't available, the app is still locked after a while.
///
/// # Arguments
/// * `app_handle` - The Tauri application handle.
///
/// # Remarks
/// Must be called in the main thread, which is where macOS gives the signals.
pub fn start(app_handle: &AppHandle) {
    let app_handle = app_handle.clone();
    let on_lock = move || {
        server::lock(
            &app_handle.state::<ServerClient>(),
            &app_handle.state::<Browsers>(),
        );
        let _ = app_handle.emit(EVENT, ());
    };
    #[cfg(target_os = "linux")]
    linux::listen(on_lock);
    #[cfg(target_os = "macos")]
    macos::listen(on_lock);
    #[cfg(windows)]
    windows::listen(on_lock);
}
