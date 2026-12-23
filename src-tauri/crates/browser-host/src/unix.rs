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

//! The socket used on Linux and macOS.

use crate::read_endpoint;
use std::{io, os::unix::net::UnixStream, path::Path};

/// Connects to the running app. The folder is the one of the host program, which only the user can open.
pub fn connect(folder: &Path) -> io::Result<UnixStream> {
    UnixStream::connect(folder.join(read_endpoint(folder)?))
}

#[cfg(feature = "listen")]
pub(crate) use server::*;

#[cfg(feature = "listen")]
mod server {
    use std::{
        fs, io,
        os::unix::fs::{MetadataExt, PermissionsExt},
        path::{Path, PathBuf},
    };
    use tokio::net::{UnixListener, UnixStream};

    pub(crate) type Connection = UnixStream;

    /// Makes a name for a socket. It is short, as the whole path can have only about 100 characters on macOS. Others can't
    /// open the folder, so the name doesn't have to be hard to guess.
    pub(crate) fn new_name() -> io::Result<String> {
        let random = getrandom::u32().map_err(io::Error::other)?;
        Ok(format!("pk-{random:08x}"))
    }

    pub(crate) struct Server {
        path: PathBuf,
        listener: UnixListener,
        user: u32,
    }

    impl Server {
        pub(crate) fn new(folder: &Path, name: &str) -> io::Result<Self> {
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
            let path = folder.join(name);
            let listener = UnixListener::bind(&path)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            let user = fs::metadata(&path)?.uid();
            Ok(Self {
                path,
                listener,
                user,
            })
        }

        pub(crate) async fn accept(&mut self) -> io::Result<Connection> {
            let (stream, _) = self.listener.accept().await?;
            if stream.peer_cred()?.uid() != self.user {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(stream)
        }
    }

    impl Drop for Server {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    /// Removes the socket of an app that didn't close properly, but not one that is in use.
    pub(crate) fn remove_old(folder: &Path, name: &str) {
        let path = folder.join(name);
        if std::os::unix::net::UnixStream::connect(&path).is_err() {
            let _ = fs::remove_file(path);
        }
    }
}
