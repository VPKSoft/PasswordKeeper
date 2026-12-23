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

//! Runs the real host program like a browser does.
#![cfg(feature = "listen")]

use browser_host::{frame, message_len, read_message, write_message, Listener};
use std::{
    fs,
    io::ErrorKind,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

fn start(folder: &Path) -> Child {
    // The program looks for the app in its own folder
    let program = folder.join("host.exe");
    if !program.exists() {
        fs::copy(env!("CARGO_BIN_EXE_password-keeper-browser-host"), &program).unwrap();
    }
    loop {
        let result = Command::new(&program)
            .arg("chrome-extension://example/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        match result {
            // On Linux, a program that another test starts at the same time holds the new copy open for a moment
            Err(error) if error.kind() == ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result.unwrap(),
        }
    }
}

fn ask(host: &mut Child, message: &str) -> Option<String> {
    write_message(host.stdin.as_mut().unwrap(), message.as_bytes()).unwrap();
    let answer = read_message(host.stdout.as_mut().unwrap()).unwrap();
    answer.map(|answer| String::from_utf8(answer).unwrap())
}

/// Answers with the message in capital letters.
async fn echo(mut stream: impl AsyncRead + AsyncWrite + Unpin, count: usize) {
    for _ in 0..count {
        let mut header = [0; 4];
        stream.read_exact(&mut header).await.unwrap();
        let mut message = vec![0; message_len(header).unwrap()];
        stream.read_exact(&mut message).await.unwrap();
        message.make_ascii_uppercase();
        stream.write_all(&frame(&message).unwrap()).await.unwrap();
        stream.flush().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn passes_messages_until_the_app_closes() {
    let folder = tempfile::tempdir().unwrap();
    let mut listener = Listener::new(folder.path()).unwrap();
    let app = tokio::spawn(async move {
        // Two browsers at the same time
        let first = tokio::spawn(echo(listener.accept().await.unwrap(), 2));
        let second = tokio::spawn(echo(listener.accept().await.unwrap(), 1));
        first.await.unwrap();
        second.await.unwrap();
    });
    let path = folder.path().to_owned();
    tokio::task::spawn_blocking(move || {
        let mut first = start(&path);
        assert_eq!(ask(&mut first, "one").as_deref(), Some("ONE"));
        let mut second = start(&path);
        assert_eq!(ask(&mut second, "two").as_deref(), Some("TWO"));
        assert_eq!(ask(&mut first, "three").as_deref(), Some("THREE"));
        // Closing the input ends the program, as when the popup is closed
        drop(first.stdin.take());
        assert!(first.wait().unwrap().success());
        // The app has stopped answering
        assert_eq!(
            ask(&mut second, "four").as_deref(),
            Some(r#"{"error":"app_not_running"}"#)
        );
        assert!(second.wait().unwrap().success());
    })
    .await
    .unwrap();
    app.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn tells_when_the_app_is_not_running() {
    let folder = tempfile::tempdir().unwrap();
    // One that has been closed leaves nothing behind
    drop(Listener::new(folder.path()).unwrap());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    let mut host = start(folder.path());
    for _ in 0..2 {
        assert_eq!(
            ask(&mut host, "{}").as_deref(),
            Some(r#"{"error":"app_not_running"}"#)
        );
    }
    drop(host.stdin.take());
    assert!(host.wait().unwrap().success());
}

#[tokio::test]
async fn the_latest_copy_of_the_app_is_used() {
    let folder = tempfile::tempdir().unwrap();
    let first = Listener::new(folder.path()).unwrap();
    let _second = Listener::new(folder.path()).unwrap();
    drop(first);
    assert!(browser_host::connect(folder.path()).is_ok());
}

#[cfg(unix)]
#[tokio::test]
async fn others_cannot_open_the_folder_or_the_socket() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let _listener = Listener::new(folder.path()).unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(folder.path()), 0o700);
    let name = fs::read_to_string(folder.path().join("endpoint")).unwrap();
    assert_eq!(mode(&folder.path().join(name)), 0o600);
}
