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

//! The connection between the host program, which a browser starts, and the running app.
//!
//! The app listens to a named pipe on Windows and to a socket elsewhere. Only the same user of the computer can open it.
//! It has a new random name each time, which is in a file next to the host program.

use std::io::{self, Read, Write};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as system;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as system;

#[cfg(feature = "listen")]
mod listen;
#[cfg(feature = "listen")]
pub use listen::Listener;

pub use system::connect;

/// The longest message in either direction. Browsers accept at most this much from a host program.
pub const MAX_MESSAGE_LEN: usize = 1024 * 1024;

/// The file with the name of the pipe or the socket.
const ENDPOINT_FILE: &str = "endpoint";

fn too_long() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "The message is too long.")
}

/// Checks the length in front of a message.
pub fn message_len(header: [u8; 4]) -> io::Result<usize> {
    match u32::from_ne_bytes(header).try_into() {
        Ok(len) if len <= MAX_MESSAGE_LEN => Ok(len),
        _ => Err(too_long()),
    }
}

/// Makes a message ready for sending, in the format the browsers use: the length in the byte order of the computer, and
/// the message.
pub fn frame(message: &[u8]) -> io::Result<Vec<u8>> {
    if message.len() > MAX_MESSAGE_LEN {
        return Err(too_long());
    }
    let len = u32::try_from(message.len()).map_err(|_| too_long())?;
    Ok([&len.to_ne_bytes(), message].concat())
}

/// Reads a message, or nothing if the other end has closed.
pub fn read_message(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0; 4];
    if from.read(&mut header[..1])? == 0 {
        return Ok(None);
    }
    from.read_exact(&mut header[1..])?;
    let mut message = vec![0; message_len(header)?];
    from.read_exact(&mut message)?;
    Ok(Some(message))
}

/// Sends a message.
pub fn write_message(to: &mut impl Write, message: &[u8]) -> io::Result<()> {
    to.write_all(&frame(message)?)?;
    to.flush()
}

/// Reads the name of the pipe or the socket. It can't lead to anywhere else.
fn read_endpoint(folder: &std::path::Path) -> io::Result<String> {
    let name = std::fs::read_to_string(folder.join(ENDPOINT_FILE))?;
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The name is not valid.",
        ));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_trip() {
        let mut sent = Vec::new();
        for message in ["{}", "", "ä"] {
            write_message(&mut sent, message.as_bytes()).unwrap();
        }
        let mut received = sent.as_slice();
        for message in ["{}", "", "ä"] {
            assert_eq!(
                read_message(&mut received).unwrap().as_deref(),
                Some(message.as_bytes())
            );
        }
        assert_eq!(read_message(&mut received).unwrap(), None);
    }

    #[test]
    fn broken_messages_fail() {
        assert!(read_message(&mut u32::MAX.to_ne_bytes().as_slice()).is_err());
        assert!(read_message(&mut [1, 0].as_slice()).is_err());
        assert!(
            read_message(&mut [5u32.to_ne_bytes().as_slice(), b"abc"].concat().as_slice()).is_err()
        );
        assert!(frame(&vec![0; MAX_MESSAGE_LEN + 1]).is_err());
    }

    #[test]
    fn the_name_cannot_lead_elsewhere() {
        let folder = tempfile::tempdir().unwrap();
        assert!(connect(folder.path()).is_err());
        for name in ["", "../other", "a\\b", "a b", "name\n"] {
            std::fs::write(folder.path().join(ENDPOINT_FILE), name).unwrap();
            assert!(read_endpoint(folder.path()).is_err(), "{name}");
        }
    }
}
