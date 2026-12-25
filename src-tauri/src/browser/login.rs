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

//! Reading the logins of the vault. `EntryTypes.ts` does the same in the frontend, and both must understand the entries
//! in `test_data/browser_entries.json` the same way.

use super::passkey::Passkey;
use serde_json::{Map, Value};
use server_client::ReadEntry;
use site_match::{Page, Site};
use zeroize::Zeroizing;

/// The type of an ordinary entry, which usually isn't written in it.
const LOGIN_TYPE: &str = "login";

/// A login of the vault. Nothing else is ever given to a browser.
pub struct Login {
    pub id: String,
    pub is_shared: bool,
    pub name: String,
    pub user_name: String,
    pub password: Zeroizing<String>,
    pub otp_auth_key: Zeroizing<String>,
    pub passkeys: Vec<Passkey>,
    sites: Vec<(String, bool)>,
}

// Someone else may have written the entry, so the values are not always what they should be
fn text(content: &Map<String, Value>, key: &str) -> String {
    match content.get(key) {
        Some(Value::String(text)) => text.clone(),
        _ => String::new(),
    }
}

impl Login {
    /// Reads an entry. Gives nothing if it is of another type or damaged.
    pub fn read(entry: &ReadEntry) -> Option<Self> {
        let content: Map<String, Value> = serde_json::from_str(&entry.content).ok()?;
        let entry_type = text(&content, "type");
        if !entry_type.is_empty() && entry_type != LOGIN_TYPE {
            return None;
        }
        let sites = match content.get("sites") {
            Some(Value::Array(sites)) => sites.iter().filter_map(read_site).collect(),
            _ => Vec::new(),
        };
        Some(Self {
            id: entry.id.clone(),
            is_shared: entry.is_shared,
            name: content.get("name")?.as_str()?.to_owned(),
            user_name: text(&content, "userName"),
            password: text(&content, "password").into(),
            otp_auth_key: text(&content, "otpAuthKey").into(),
            passkeys: match content.get("passkeys") {
                Some(Value::Array(passkeys)) => passkeys.iter().filter_map(read_passkey).collect(),
                _ => Vec::new(),
            },
            sites,
        })
    }

    /// Tells if the login may be given to a page.
    pub fn is_for(&self, page: &Page) -> bool {
        self.sites.iter().any(|(address, includes_subdomains)| {
            Site::parse(address, *includes_subdomains).is_some_and(|site| site.matches(page))
        })
    }
}

fn read_passkey(passkey: &Value) -> Option<Passkey> {
    let passkey = passkey.as_object()?;
    let needed = |key| Some(text(passkey, key)).filter(|text| !text.is_empty());
    Some(Passkey {
        id: needed("id")?,
        rp_id: needed("rpId")?,
        user_id: text(passkey, "userId"),
        user_name: text(passkey, "userName"),
        private_key: needed("privateKey")?.into(),
        created_at: passkey
            .get("createdAt")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    })
}

fn read_site(site: &Value) -> Option<(String, bool)> {
    let address = site.get("address")?.as_str()?.to_owned();
    let includes_subdomains = site.get("includesSubdomains") == Some(&Value::Bool(true));
    Some((address, includes_subdomains))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(content: &Value) -> Option<Login> {
        Login::read(&ReadEntry {
            id: "1".to_owned(),
            is_shared: false,
            content: content.to_string().into(),
        })
    }

    #[test]
    fn entries_are_read_like_in_the_frontend() {
        let examples = include_str!("../../test_data/browser_entries.json");
        let examples: Vec<Value> = serde_json::from_str(examples).unwrap();
        assert!(!examples.is_empty());
        for example in examples {
            let login = read(&example["content"]).map(|login| {
                let sites: Vec<_> = login
                    .sites
                    .iter()
                    .map(|(address, includes)| json!({ "address": address, "includesSubdomains": includes }))
                    .collect();
                json!({
                    "name": login.name,
                    "userName": login.user_name,
                    "password": *login.password,
                    "otpAuthKey": *login.otp_auth_key,
                    "sites": sites,
                    "passkeys": login.passkeys,
                })
            });
            assert_eq!(
                login.unwrap_or_default(),
                example["login"],
                "{}",
                example["about"]
            );
        }
    }

    #[test]
    fn only_the_saved_sites_count() {
        let page = Page::parse("https://example.com/").unwrap();
        let is_for = |content| read(&content).unwrap().is_for(&page);
        assert!(is_for(
            json!({ "name": "", "sites": [{ "address": "example.com" }] })
        ));
        // The user hasn't said that these are sites
        assert!(!is_for(
            json!({ "name": "example.com", "domain": "example.com" })
        ));
        assert!(!is_for(
            json!({ "name": "", "sites": [{ "address": "my bank" }] })
        ));
        assert!(Login::read(&ReadEntry {
            id: String::new(),
            is_shared: false,
            content: "{".to_owned().into(),
        })
        .is_none());
    }
}
