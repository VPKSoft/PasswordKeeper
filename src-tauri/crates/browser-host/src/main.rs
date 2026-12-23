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

//! The program that a browser starts for the extension. It only passes messages to the running app and back.

use browser_host::{connect, read_message, write_message};
use std::{
    env,
    io::{self, Read, Write},
};

const NOT_RUNNING: &[u8] = br#"{"error":"app_not_running"}"#;

fn main() -> io::Result<()> {
    let program = env::current_exe()?;
    let folder = program.parent().ok_or(io::ErrorKind::NotFound)?;
    pass_messages(&mut io::stdin().lock(), &mut io::stdout().lock(), || {
        connect(folder)
    })
}

/// Sends each message to the app and its answer to the browser. Every message has exactly one answer.
fn pass_messages<A: Read + Write>(
    from: &mut impl Read,
    to: &mut impl Write,
    connect: impl Fn() -> io::Result<A>,
) -> io::Result<()> {
    let mut app = None;
    while let Some(message) = read_message(from)? {
        if app.is_none() {
            app = connect().ok();
        }
        let answer = app.as_mut().and_then(|app| {
            write_message(app, &message)
                .and_then(|()| read_message(app))
                .ok()?
        });
        match answer {
            Some(answer) => write_message(to, &answer)?,
            None => {
                write_message(to, NOT_RUNNING)?;
                // A new connection would need signing in again, so the browser must start from the beginning
                if app.is_some() {
                    break;
                }
            }
        }
    }
    Ok(())
}
