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

//! Installs the host program and tells the browsers about it, for this user only.

use serde_json::json;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The program that the browsers start. `build.rs` builds it.
const HOST_PROGRAM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/browser-host-program"));

const HOST_FILE: &str = if cfg!(windows) {
    "password-keeper-browser-host.exe"
} else {
    "password-keeper-browser-host"
};

/// The extension that is loaded from the source code. Anyone can make an extension with this ID, so a released app must
/// not accept it.
const DEVELOPMENT_ID: &str = "mkoahdbfjbfgndmomalnkenlgabdiehp";

/// The IDs that the Chrome Web Store and Edge Add-ons have given. Add them here when the extension has been sent there.
const STORE_IDS: &[&str] = &["ogofnobcgamijlnolghaljnoafoaejlc"];

/// The ID in the Firefox manifest of the extension. Mozilla signs it, so nobody else can use the same one.
const FIREFOX_ID: &str = "password-keeper@vpksoft.github.io";

#[derive(Clone, Copy, PartialEq)]
enum Family {
    Chromium,
    Firefox,
}

/// A browser and where it looks for host programs.
struct Browser {
    name: &'static str,
    family: Family,
    /// Exists if the browser has been used on this computer.
    sign: &'static str,
    place: &'static str,
}

const fn browser(
    name: &'static str,
    family: Family,
    sign: &'static str,
    place: &'static str,
) -> Browser {
    Browser {
        name,
        family,
        sign,
        place,
    }
}

use Family::{Chromium, Firefox};

/// The keys in the registry, under `Software` of the user.
#[cfg(windows)]
const BROWSERS: &[Browser] = &[
    browser(
        "Chrome",
        Chromium,
        r"Google\Chrome",
        r"Google\Chrome\NativeMessagingHosts",
    ),
    browser(
        "Chromium",
        Chromium,
        "Chromium",
        r"Chromium\NativeMessagingHosts",
    ),
    browser(
        "Edge",
        Chromium,
        r"Microsoft\Edge",
        r"Microsoft\Edge\NativeMessagingHosts",
    ),
    browser(
        "Brave",
        Chromium,
        r"BraveSoftware\Brave-Browser",
        r"BraveSoftware\Brave-Browser\NativeMessagingHosts",
    ),
    browser(
        "Vivaldi",
        Chromium,
        "Vivaldi",
        r"Vivaldi\NativeMessagingHosts",
    ),
    browser(
        "Firefox",
        Firefox,
        "Mozilla",
        r"Mozilla\NativeMessagingHosts",
    ),
];

/// The folders under the home folder.
#[cfg(target_os = "macos")]
const BROWSERS: &[Browser] = &[
    browser(
        "Chrome",
        Chromium,
        "Library/Application Support/Google/Chrome",
        "Library/Application Support/Google/Chrome/NativeMessagingHosts",
    ),
    browser(
        "Chromium",
        Chromium,
        "Library/Application Support/Chromium",
        "Library/Application Support/Chromium/NativeMessagingHosts",
    ),
    browser(
        "Edge",
        Chromium,
        "Library/Application Support/Microsoft Edge",
        "Library/Application Support/Microsoft Edge/NativeMessagingHosts",
    ),
    browser(
        "Brave",
        Chromium,
        "Library/Application Support/BraveSoftware/Brave-Browser",
        "Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts",
    ),
    browser(
        "Vivaldi",
        Chromium,
        "Library/Application Support/Vivaldi",
        "Library/Application Support/Vivaldi/NativeMessagingHosts",
    ),
    browser(
        "Firefox",
        Firefox,
        "Library/Application Support/Firefox",
        "Library/Application Support/Mozilla/NativeMessagingHosts",
    ),
];

/// The folders under the home folder.
#[cfg(all(unix, not(target_os = "macos")))]
const BROWSERS: &[Browser] = &[
    browser(
        "Chrome",
        Chromium,
        ".config/google-chrome",
        ".config/google-chrome/NativeMessagingHosts",
    ),
    browser(
        "Chromium",
        Chromium,
        ".config/chromium",
        ".config/chromium/NativeMessagingHosts",
    ),
    browser(
        "Edge",
        Chromium,
        ".config/microsoft-edge",
        ".config/microsoft-edge/NativeMessagingHosts",
    ),
    browser(
        "Brave",
        Chromium,
        ".config/BraveSoftware/Brave-Browser",
        ".config/BraveSoftware/Brave-Browser/NativeMessagingHosts",
    ),
    browser(
        "Vivaldi",
        Chromium,
        ".config/vivaldi",
        ".config/vivaldi/NativeMessagingHosts",
    ),
    browser(
        "Firefox",
        Firefox,
        ".mozilla",
        ".mozilla/native-messaging-hosts",
    ),
    // Newer versions may keep the profiles here, if there is no .mozilla
    browser(
        "Firefox",
        Firefox,
        ".config/mozilla",
        ".mozilla/native-messaging-hosts",
    ),
];

/// Where to install, so that the tests can use other places.
pub struct Installer {
    /// The name the extension asks for. The copies of the app with another identifier have their own.
    pub host_name: String,
    /// The folder of the host program.
    pub folder: PathBuf,
    /// The home folder of the user, or the registry key under the user's own ones.
    pub root: PathBuf,
}

/// Gets the name of the host program from the identifier of the app.
pub fn host_name(identifier: &str) -> String {
    let name = identifier
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>();
    format!("io.github.vpksoft.{}", name.to_ascii_lowercase())
}

/// The extensions that the browsers let in.
fn extension_ids() -> impl Iterator<Item = &'static str> {
    let development = cfg!(debug_assertions).then_some(DEVELOPMENT_ID);
    STORE_IDS.iter().copied().chain(development)
}

impl Installer {
    /// Installs the program for the browsers that have been used on this computer. Returns their names.
    pub fn install(&self) -> io::Result<Vec<&'static str>> {
        fs::create_dir_all(&self.folder)?;
        let program = self.folder.join(HOST_FILE);
        replace_program(&program)?;
        let mut names = Vec::new();
        for browser in BROWSERS.iter().filter(|b| self.is_used(b)) {
            self.register(browser, &self.manifest(browser.family, &program))?;
            names.push(browser.name);
        }
        names.dedup();
        Ok(names)
    }

    /// Removes the program from the browsers.
    pub fn uninstall(&self) -> io::Result<()> {
        for browser in BROWSERS {
            self.unregister(browser)?;
        }
        // A browser may still be using it, and it does nothing by itself
        let _ = fs::remove_file(self.folder.join(HOST_FILE));
        Ok(())
    }

    fn manifest(&self, family: Family, program: &Path) -> Vec<u8> {
        let mut manifest = json!({
            "name": self.host_name,
            "description": "Connects the browser extension to PasswordKeeper",
            "path": program,
            "type": "stdio",
        });
        match family {
            Chromium => {
                let origins = extension_ids().map(|id| format!("chrome-extension://{id}/"));
                manifest["allowed_origins"] = origins.collect::<Vec<_>>().into();
            }
            Firefox => manifest["allowed_extensions"] = json!([FIREFOX_ID]),
        }
        manifest.to_string().into_bytes()
    }
}

#[cfg(windows)]
impl Installer {
    fn is_used(&self, browser: &Browser) -> bool {
        user_key().open_subkey(self.root.join(browser.sign)).is_ok()
    }

    fn register(&self, browser: &Browser, manifest: &[u8]) -> io::Result<()> {
        let file = self.folder.join(match browser.family {
            Chromium => "chromium.json",
            Firefox => "firefox.json",
        });
        fs::write(&file, manifest)?;
        let path = self.root.join(browser.place).join(&self.host_name);
        let (key, _) = user_key().create_subkey(path)?;
        key.set_value("", &file.as_os_str())
    }

    fn unregister(&self, browser: &Browser) -> io::Result<()> {
        let path = self.root.join(browser.place).join(&self.host_name);
        ignore_missing(user_key().delete_subkey(path))
    }
}

#[cfg(windows)]
fn user_key() -> winreg::RegKey {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
}

#[cfg(unix)]
impl Installer {
    fn is_used(&self, browser: &Browser) -> bool {
        self.root.join(browser.sign).is_dir()
    }

    fn register(&self, browser: &Browser, manifest: &[u8]) -> io::Result<()> {
        let folder = self.root.join(browser.place);
        fs::create_dir_all(&folder)?;
        fs::write(folder.join(format!("{}.json", self.host_name)), manifest)
    }

    fn unregister(&self, browser: &Browser) -> io::Result<()> {
        let folder = self.root.join(browser.place);
        ignore_missing(fs::remove_file(
            folder.join(format!("{}.json", self.host_name)),
        ))
    }
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Writes the program, unless it is already there.
fn replace_program(program: &Path) -> io::Result<()> {
    if fs::read(program).is_ok_and(|content| content == HOST_PROGRAM) {
        return Ok(());
    }
    // A program that is running can't be replaced on Windows, but it can be renamed
    let old = program.with_extension("old");
    let _ = fs::remove_file(&old);
    ignore_missing(fs::rename(program, &old))?;
    fs::write(program, HOST_PROGRAM)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(program, fs::Permissions::from_mode(0o700))?;
    }
    let _ = fs::remove_file(old);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_suits_the_browsers() {
        assert_eq!(
            host_name("PasswordKeeper"),
            "io.github.vpksoft.passwordkeeper"
        );
        assert_eq!(host_name("a-b.C"), "io.github.vpksoft.abc");
    }

    #[test]
    fn the_extension_ids_are_complete() {
        assert!(
            extension_ids().all(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_lowercase()))
        );
    }

    fn use_browser(installer: &Installer, sign: &str) {
        let path = installer.root.join(sign);
        #[cfg(windows)]
        user_key().create_subkey(path).unwrap();
        #[cfg(unix)]
        fs::create_dir_all(path).unwrap();
    }

    fn read_manifest(installer: &Installer, browser: &Browser) -> Option<serde_json::Value> {
        let place = installer.root.join(browser.place);
        #[cfg(windows)]
        let file: String = {
            let key = user_key().open_subkey(place.join(&installer.host_name));
            key.ok()?.get_value("").unwrap()
        };
        #[cfg(unix)]
        let file = place.join(format!("{}.json", installer.host_name));
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }

    #[test]
    fn installs_for_the_browsers_in_use() {
        let folder = tempfile::tempdir().unwrap();
        let test_key = format!(r"Software\PasswordKeeperTests-{}", std::process::id());
        let installer = Installer {
            host_name: host_name("Test"),
            folder: folder.path().join("host"),
            root: if cfg!(windows) {
                test_key.clone().into()
            } else {
                folder.path().to_owned()
            },
        };
        // Nothing to remove yet
        installer.uninstall().unwrap();
        for name in ["Chrome", "Firefox"] {
            let used = BROWSERS.iter().find(|b| b.name == name).unwrap();
            use_browser(&installer, used.sign);
        }
        // The second time as after an update
        for _ in 0..2 {
            assert_eq!(installer.install().unwrap(), ["Chrome", "Firefox"]);
            fs::write(installer.folder.join(HOST_FILE), "an earlier version").unwrap();
        }
        assert_eq!(installer.install().unwrap(), ["Chrome", "Firefox"]);
        let program = installer.folder.join(HOST_FILE);
        assert!(fs::read(&program).unwrap() == HOST_PROGRAM);

        let manifests: Vec<_> = BROWSERS
            .iter()
            .filter_map(|browser| {
                let manifest = read_manifest(&installer, browser)?;
                Some((browser.family, manifest))
            })
            .collect();
        assert!(manifests.len() >= 2);
        for (family, manifest) in manifests {
            assert_eq!(manifest["path"], json!(program));
            assert_eq!(manifest["name"], "io.github.vpksoft.test");
            let (allowed, other) = match family {
                Chromium => ("allowed_origins", "allowed_extensions"),
                Firefox => ("allowed_extensions", "allowed_origins"),
            };
            let expected: Vec<_> = match family {
                Chromium => extension_ids()
                    .map(|id| format!("chrome-extension://{id}/"))
                    .collect(),
                Firefox => vec![FIREFOX_ID.to_owned()],
            };
            assert_eq!(manifest[allowed], json!(expected));
            assert!(manifest[other].is_null());
        }

        installer.uninstall().unwrap();
        assert!(BROWSERS
            .iter()
            .all(|browser| read_manifest(&installer, browser).is_none()));
        assert!(!program.exists());
        #[cfg(windows)]
        user_key().delete_subkey_all(test_key).unwrap();
    }
}
