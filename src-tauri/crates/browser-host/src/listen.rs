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

//! The side of the app.

use crate::{read_endpoint, system, ENDPOINT_FILE};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tokio::io::{AsyncRead, AsyncWrite};

/// Waits for host programs to connect.
pub struct Listener {
    folder: PathBuf,
    name: String,
    server: system::Server,
}

impl Listener {
    /// Starts listening. The folder is the one of the host program, and only the user should be able to open it.
    ///
    /// Must be called in a Tokio runtime. If the app is running more than once, the browsers use the latest one.
    pub fn new(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        if let Ok(old) = read_endpoint(folder) {
            system::remove_old(folder, &old);
        }
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(io::Error::other)?;
        let name = format!("pk-{:032x}", u128::from_ne_bytes(random));
        let server = system::Server::new(folder, &name)?;
        fs::write(folder.join(ENDPOINT_FILE), &name)?;
        Ok(Self {
            folder: folder.to_owned(),
            name,
            server,
        })
    }

    /// Waits for the next connection. An error concerns only that connection.
    pub async fn accept(
        &mut self,
    ) -> io::Result<impl AsyncRead + AsyncWrite + Send + Unpin + 'static> {
        self.server.accept().await
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Not that of another copy of the app
        if read_endpoint(&self.folder).is_ok_and(|name| name == self.name) {
            let _ = fs::remove_file(self.folder.join(ENDPOINT_FILE));
        }
    }
}
