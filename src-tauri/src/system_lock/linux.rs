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

//! The signals of Linux. Sleeping is told by systemd, and locking by the desktop or by systemd.

use futures_util::StreamExt;
use std::sync::Arc;
use tauri::async_runtime::spawn;
use zbus::{
    message::Type,
    zvariant::{OwnedFd, OwnedObjectPath},
    Connection, MatchRule, Message, MessageStream, Proxy, Result,
};

const LOGIN: &str = "org.freedesktop.login1";

/// Calls the function each time the system is locked or goes to sleep.
pub fn listen(on_lock: impl Fn() + Send + Sync + 'static) {
    let on_lock = Arc::new(on_lock);
    // Any of these can be missing, and the others work without it
    spawn(listen_sleep(on_lock.clone()));
    spawn(listen_session(on_lock.clone()));
    spawn(listen_desktop(on_lock));
}

async fn login_manager(connection: &Connection) -> Result<Proxy<'static>> {
    Proxy::new(
        connection,
        LOGIN,
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await
}

/// Asks the system to wait before going to sleep, until the returned value is dropped.
async fn delay_sleep(manager: &Proxy<'_>) -> Option<OwnedFd> {
    let reason = ("sleep", "PasswordKeeper", "Locks the passwords", "delay");
    manager.call("Inhibit", &reason).await.ok()
}

async fn listen_sleep(on_lock: Arc<impl Fn()>) -> Result<()> {
    let manager = login_manager(&Connection::system().await?).await?;
    let mut signals = manager.receive_signal("PrepareForSleep").await?;
    let mut delay = delay_sleep(&manager).await;
    while let Some(signal) = signals.next().await {
        if signal.body().deserialize::<bool>()? {
            on_lock();
            drop(delay.take());
        } else {
            // The computer has woken up
            delay = delay_sleep(&manager).await;
        }
    }
    Ok(())
}

/// Listens to `loginctl lock-session`, which the desktops without a signal of their own often use.
async fn listen_session(on_lock: Arc<impl Fn()>) -> Result<()> {
    let connection = Connection::system().await?;
    let manager = login_manager(&connection).await?;
    let path: OwnedObjectPath = manager.call("GetSession", &("auto",)).await?;
    let session = Proxy::new(&connection, LOGIN, path, "org.freedesktop.login1.Session").await?;
    let mut signals = session.receive_signal("Lock").await?;
    while signals.next().await.is_some() {
        on_lock();
    }
    Ok(())
}

/// Listens to the screen savers of the desktops, which also lock the screen.
async fn listen_desktop(on_lock: Arc<impl Fn()>) -> Result<()> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .member("ActiveChanged")?
        .build();
    let connection = Connection::session().await?;
    let mut signals = MessageStream::for_match_rule(rule, &connection, None).await?;
    while let Some(signal) = signals.next().await {
        if is_screen_locked(&signal?) {
            on_lock();
        }
    }
    Ok(())
}

/// Tells if a signal is from a screen saver that has started, such as `org.gnome.ScreenSaver` or
/// `org.freedesktop.ScreenSaver`, which KDE has.
fn is_screen_locked(signal: &Message) -> bool {
    let header = signal.header();
    let is_screen_saver = header
        .interface()
        .is_some_and(|name| name.as_str().ends_with(".ScreenSaver"));
    is_screen_saver && signal.body().deserialize::<bool>().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::is_screen_locked;
    use zbus::Message;

    #[test]
    fn only_a_started_screen_saver_locks() {
        let signal = |interface: &str, is_active: bool| {
            Message::signal("/ScreenSaver", interface, "ActiveChanged")
                .unwrap()
                .build(&(is_active,))
                .unwrap()
        };
        assert!(is_screen_locked(&signal("org.gnome.ScreenSaver", true)));
        assert!(is_screen_locked(&signal(
            "org.freedesktop.ScreenSaver",
            true
        )));
        assert!(!is_screen_locked(&signal("org.gnome.ScreenSaver", false)));
        assert!(!is_screen_locked(&signal("org.example.Player", true)));
    }
}
