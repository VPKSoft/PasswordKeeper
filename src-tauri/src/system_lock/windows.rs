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

//! The signals of Windows. Locking is told to a window, so there is one that is never displayed.

use std::{ffi::c_void, ptr, sync::OnceLock, thread};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Power::{PowerRegisterSuspendResumeNotification, DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS},
            RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
            DEVICE_NOTIFY_CALLBACK, HWND_MESSAGE, MSG, PBT_APMSUSPEND, WM_WTSSESSION_CHANGE,
            WNDCLASSW, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK,
        },
    },
};

/// The callbacks of Windows can't have anything of their own.
static ON_LOCK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

fn notify() {
    if let Some(on_lock) = ON_LOCK.get() {
        on_lock();
    }
}

/// Calls the function each time the system is locked or goes to sleep.
pub fn listen(on_lock: impl Fn() + Send + Sync + 'static) {
    if ON_LOCK.set(Box::new(on_lock)).is_err() {
        return;
    }
    listen_sleep();
    // The messages come to the thread that made the window
    thread::spawn(listen_session);
}

fn listen_sleep() {
    // Windows may read these later, so they are never freed
    let parameters = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
        Callback: Some(on_power),
        Context: ptr::null_mut(),
    }));
    let mut registration = ptr::null_mut();
    // SAFETY: the parameters live until the app closes, and so does the callback
    unsafe {
        PowerRegisterSuspendResumeNotification(
            DEVICE_NOTIFY_CALLBACK,
            ptr::from_mut(parameters).cast(),
            &mut registration,
        );
    }
}

/// The computer waits for this before it goes to sleep.
unsafe extern "system" fn on_power(_: *const c_void, event: u32, _: *const c_void) -> u32 {
    if event == PBT_APMSUSPEND {
        notify();
    }
    0
}

fn listen_session() {
    let class_name = w!("PasswordKeeperSystemLock");
    // SAFETY: the class and its name are static, and the window is used only in this thread
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: GetModuleHandleW(ptr::null()),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            0,
            class_name,
            ptr::null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            ptr::null_mut(),
            class.hInstance,
            ptr::null(),
        );
        if window.is_null() || WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) == 0
        {
            return;
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    event: WPARAM,
    session: LPARAM,
) -> LRESULT {
    if message == WM_WTSSESSION_CHANGE {
        // Another user or a remote connection may take the screen without locking it
        if [
            WTS_SESSION_LOCK,
            WTS_CONSOLE_DISCONNECT,
            WTS_REMOTE_DISCONNECT,
        ]
        .contains(&(event as u32))
        {
            notify();
        }
        return 0;
    }
    DefWindowProcW(window, message, event, session)
}
