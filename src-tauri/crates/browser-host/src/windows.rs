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

//! The named pipe used on Windows.

use crate::read_endpoint;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    ptr,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, ERROR_PIPE_BUSY, HANDLE},
    Security::{
        Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT},
        EqualSid, GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSID, TOKEN_QUERY,
        TOKEN_USER,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// Lets the app at the other end know who the user is, but not act as them.
const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;

fn pipe_path(name: &str) -> String {
    format!(r"\\.\pipe\{name}")
}

/// Connects to the running app. The folder is the one of the host program.
pub fn connect(folder: &Path) -> io::Result<File> {
    let path = pipe_path(&read_endpoint(folder)?);
    let mut attempts = 0;
    let pipe = loop {
        let result = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(&path);
        match result {
            // The app is just making the pipe ready for the next one
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && attempts < 20 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            result => break result?,
        }
    };
    // After the app has closed, another user of the computer could create a pipe with the same name
    if is_owned_by_user(&pipe)? {
        Ok(pipe)
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

fn check(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The user who runs this program. The buffer has a `TOKEN_USER`, whose pointer is to the same buffer.
struct CurrentUser(Vec<u64>);

impl CurrentUser {
    fn new() -> io::Result<Self> {
        let mut token: HANDLE = ptr::null_mut();
        // SAFETY: the handle of the current process needs no closing, and `token` is a valid place for the result.
        check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
        // The structure and the longest SID take less than 100 bytes. `u64` makes the alignment right
        let mut buffer = vec![0u64; 32];
        let mut len = 0;
        // SAFETY: the size is that of the buffer, and the token was just opened.
        let result = check(unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * size_of::<u64>()) as u32,
                &mut len,
            )
        });
        // SAFETY: the token was opened above and isn't used after this.
        unsafe { CloseHandle(token) };
        result.map(|()| Self(buffer))
    }

    fn sid(&self) -> PSID {
        // SAFETY: `new` has filled the buffer with this structure.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }
}

fn is_owned_by_user(pipe: &File) -> io::Result<bool> {
    let user = CurrentUser::new()?;
    let mut owner: PSID = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    // SAFETY: the handle is open, and the pointers are valid places for the results.
    let error = unsafe {
        GetSecurityInfo(
            pipe.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    // SAFETY: both are valid SIDs. The owner is a part of the descriptor, which is freed only after this.
    let is_same = !owner.is_null() && unsafe { EqualSid(owner, user.sid()) } != 0;
    // SAFETY: `GetSecurityInfo` allocated the descriptor for the caller to free.
    unsafe { LocalFree(descriptor) };
    Ok(is_same)
}

#[cfg(feature = "listen")]
pub(crate) use server::*;

#[cfg(feature = "listen")]
mod server {
    use super::*;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    use windows_sys::Win32::Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    };

    pub(crate) type Connection = NamedPipeServer;

    /// Makes a name for a pipe. All users of the computer have their pipes in the same place, so it is hard to guess.
    pub(crate) fn new_name() -> io::Result<String> {
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(io::Error::other)?;
        Ok(format!("pk-{:032x}", u128::from_ne_bytes(random)))
    }

    /// Allows only the user. Without this, everyone on the computer could read from the pipe.
    struct OnlyUser(PSECURITY_DESCRIPTOR);

    // SAFETY: the descriptor is only read after it has been created, and any thread can free it.
    unsafe impl Send for OnlyUser {}
    // SAFETY: as above.
    unsafe impl Sync for OnlyUser {}

    impl OnlyUser {
        fn new() -> io::Result<Self> {
            let user = CurrentUser::new()?;
            let mut text = ptr::null_mut();
            // SAFETY: the SID is valid as long as `user`, and `text` is a valid place for the result.
            check(unsafe { ConvertSidToStringSidW(user.sid(), &mut text) })?;
            let mut len = 0;
            // SAFETY: the text ends with a zero, and is freed only after it has been copied.
            let sid = unsafe {
                while *text.add(len) != 0 {
                    len += 1;
                }
                let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
                LocalFree(text.cast());
                sid
            };
            // The owner is also given, as it would be the administrators if the app is run as one
            let rules: Vec<u16> = format!("O:{sid}D:P(A;;GA;;;{sid})\0")
                .encode_utf16()
                .collect();
            let mut descriptor = ptr::null_mut();
            // SAFETY: the text ends with a zero, and `descriptor` is a valid place for the result.
            check(unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    rules.as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    ptr::null_mut(),
                )
            })?;
            Ok(Self(descriptor))
        }
    }

    impl Drop for OnlyUser {
        fn drop(&mut self) {
            // SAFETY: allocated in `new`, and nothing uses it any more.
            unsafe { LocalFree(self.0) };
        }
    }

    pub(crate) struct Server {
        path: String,
        rules: OnlyUser,
        /// The pipe for the next connection.
        next: Option<NamedPipeServer>,
    }

    impl Server {
        pub(crate) fn new(_folder: &Path, name: &str) -> io::Result<Self> {
            let mut server = Self {
                path: pipe_path(name),
                rules: OnlyUser::new()?,
                next: None,
            };
            server.next = Some(server.create(true)?);
            Ok(server)
        }

        fn create(&self, is_first: bool) -> io::Result<NamedPipeServer> {
            let mut attributes = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.rules.0,
                bInheritHandle: 0,
            };
            // SAFETY: the attributes and the descriptor in them are valid during the call.
            unsafe {
                ServerOptions::new()
                    .first_pipe_instance(is_first)
                    .reject_remote_clients(true)
                    .create_with_security_attributes_raw(
                        &self.path,
                        ptr::from_mut(&mut attributes).cast(),
                    )
            }
        }

        pub(crate) async fn accept(&mut self) -> io::Result<Connection> {
            let pipe = match self.next.take() {
                Some(pipe) => pipe,
                None => self.create(false)?,
            };
            let pipe = self.next.insert(pipe);
            pipe.connect().await?;
            let next = self.create(false).ok();
            std::mem::replace(&mut self.next, next)
                .ok_or_else(|| io::ErrorKind::NotConnected.into())
        }
    }

    /// A pipe disappears by itself.
    pub(crate) fn remove_old(_folder: &Path, _name: &str) {}
}
