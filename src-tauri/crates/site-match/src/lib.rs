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

//! Decides whether a login may be given to a web page, by comparing the address of the page with the saved sites.
//!
//! When in doubt, the answer is no: a login that isn't offered can still be copied from the app, but one given to a wrong
//! page can't be taken back.

#![forbid(unsafe_code)]

use std::net::IpAddr;
use url::{Host, Url};

/// The longest address that is read. A host name has at most 253 characters.
const MAX_ADDRESS_LEN: usize = 2048;

/// Where something is on the web: the scheme, the host and the port.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Origin {
    is_https: bool,
    /// In lower case, and international names in their ASCII form.
    host: String,
    is_ip_address: bool,
    /// Missing if it is the usual one of the scheme.
    port: Option<u16>,
}

impl Origin {
    fn new(url: &Url) -> Option<Self> {
        let is_https = match url.scheme() {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        // An address like https://bank.example@other.example is made to mislead
        if !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let (host, is_ip_address) = match url.host()? {
            Host::Domain(name) => (name.to_owned(), false),
            Host::Ipv4(address) => (address.to_string(), true),
            Host::Ipv6(address) => (address.to_string(), true),
        };
        Some(Self {
            is_https,
            host,
            is_ip_address,
            port: url.port(),
        })
    }
}

/// The page that the browser displays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page(Origin);

impl Page {
    /// Reads the address of a page. Gives nothing if it isn't an ordinary web page.
    pub fn parse(address: &str) -> Option<Self> {
        if address.len() > MAX_ADDRESS_LEN {
            return None;
        }
        Origin::new(&Url::parse(address).ok()?).map(Self)
    }

    /// The host and a possible port, for displaying. International names are in their ASCII form, so that a letter that
    /// only looks the same can be noticed.
    pub fn name(&self) -> String {
        let Origin { host, port, .. } = &self.0;
        let host = if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv6()) {
            format!("[{host}]")
        } else {
            host.clone()
        };
        match port {
            Some(port) => format!("{host}:{port}"),
            None => host,
        }
    }

    /// The address to save for the page. Only an unencrypted page has the scheme, as it must be allowed on purpose.
    pub fn site(&self) -> String {
        if self.0.is_https {
            self.name()
        } else {
            format!("http://{}", self.name())
        }
    }

    /// The address as the browsers write it for the site to check.
    pub fn origin(&self) -> String {
        let scheme = if self.0.is_https { "https" } else { "http" };
        format!("{scheme}://{}", self.name())
    }

    /// Gets the site that a passkey of the page is for: the host, or a part of it that the page asks for. Gives nothing if
    /// the page may not use passkeys of that site.
    ///
    /// The sites saved in a login don't matter here, as the passkey itself tells its site.
    pub fn passkey_site(&self, asked: Option<&str>) -> Option<String> {
        let Origin {
            is_https,
            host,
            is_ip_address,
            ..
        } = &self.0;
        if !is_https || *is_ip_address {
            return None;
        }
        let site = asked.unwrap_or(host);
        let is_allowed = site == host
            || belongs_to_someone(site)
                && host
                    .strip_suffix(site)
                    .is_some_and(|rest| rest.ends_with('.'));
        is_allowed.then(|| site.to_owned())
    }
}

/// A site saved in a login.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    origin: Origin,
    includes_subdomains: bool,
}

impl Site {
    /// Reads what the user has typed: `example.com`, `example.com:8443` or a whole address.
    ///
    /// Without a scheme the site is an encrypted one.
    pub fn parse(address: &str, includes_subdomains: bool) -> Option<Self> {
        let address = address.trim();
        // The URL parser would remove or change these
        let has_strange = address
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\');
        if address.is_empty() || address.len() > MAX_ADDRESS_LEN || has_strange {
            return None;
        }
        let url = if address.contains("://") {
            Url::parse(address)
        } else {
            Url::parse(&format!("https://{address}"))
        };
        Some(Self {
            origin: Origin::new(&url.ok()?)?,
            includes_subdomains,
        })
    }

    /// Tells if the login of this site may be given to a page.
    pub fn matches(&self, page: &Page) -> bool {
        let (site, page) = (&self.origin, &page.0);
        // An unencrypted page is filled only if the user has saved it as one. The encrypted one of the same site is better
        if site.is_https && !page.is_https {
            return false;
        }
        if site.port != page.port {
            return false;
        }
        if site.host == page.host {
            return true;
        }
        if site.is_ip_address || page.is_ip_address {
            return false;
        }
        let host = without_www(&site.host);
        host == without_www(&page.host)
            || self.includes_subdomains
                && belongs_to_someone(host)
                && page
                    .host
                    .strip_suffix(host)
                    .is_some_and(|rest| rest.ends_with('.'))
    }
}

/// Tells if a host belongs to one owner with its subdomains. Those of names like `co.uk` and `github.io` belong to
/// different people, as do those of a name without a dot.
fn belongs_to_someone(host: &str) -> bool {
    psl::domain_str(host).is_some()
}

/// Removes `www.` from the beginning, unless the rest is something under which anyone can have a site.
fn without_www(host: &str) -> &str {
    match host.strip_prefix("www.") {
        Some(rest) if belongs_to_someone(rest) => rest,
        _ => host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(site: &str, page: &str) -> bool {
        is_match(site, false, page)
    }

    fn with_subdomains(site: &str, page: &str) -> bool {
        is_match(site, true, page)
    }

    fn is_match(site: &str, includes_subdomains: bool, page: &str) -> bool {
        let page = Page::parse(page).expect("the page");
        Site::parse(site, includes_subdomains).is_some_and(|site| site.matches(&page))
    }

    #[test]
    fn the_host_must_be_the_same() {
        for site in [
            "example.com",
            " EXAMPLE.com ",
            "https://example.com",
            "https://example.com/login?from=home#top",
        ] {
            assert!(matches(site, "https://example.com/"), "{site}");
        }
        for page in [
            "https://example.org/",
            "https://example.co/",
            "https://example.com.evil.org/",
            "https://evilexample.com/",
            "https://evil-example.com/",
            "https://login.example.com/",
            "https://evil.org/example.com",
            "https://evil.org/?https://example.com",
            "https://example.com./",
            "https://examp1e.com/",
        ] {
            assert!(!matches("example.com", page), "{page}");
        }
        // And not the other way either
        assert!(!matches("login.example.com", "https://example.com/"));
    }

    #[test]
    fn passkeys_only_for_the_host_and_its_owner() {
        let site = |page, asked| Page::parse(page).unwrap().passkey_site(asked);
        let page = "https://login.example.com:8443/a?b";
        assert_eq!(site(page, None).unwrap(), "login.example.com");
        for asked in ["login.example.com", "example.com"] {
            assert_eq!(site(page, Some(asked)).unwrap(), asked);
        }
        for asked in [
            "",
            "com",
            ".example.com",
            "example.org",
            "ample.com",
            "a.login.example.com",
            "EXAMPLE.com",
            "https://example.com",
            "example.com:8443",
        ] {
            assert!(site(page, Some(asked)).is_none(), "{asked}");
        }
        assert!(site("https://me.github.io/", Some("github.io")).is_none());
        assert!(site("https://bank.co.uk/", Some("co.uk")).is_none());
        assert!(site("http://example.com/", None).is_none());
        assert!(site("https://127.0.0.1/", None).is_none());
        assert!(site("https://127.0.0.1/", Some("0.0.1")).is_none());
    }

    #[test]
    fn the_origin_is_like_in_the_browsers() {
        let origin = |page| Page::parse(page).unwrap().origin();
        assert_eq!(origin("https://Example.com:443/a"), "https://example.com");
        assert_eq!(
            origin("https://example.com:8443/"),
            "https://example.com:8443"
        );
        assert_eq!(
            origin("https://sähkö.example/"),
            "https://xn--shk-qla6g.example"
        );
    }

    #[test]
    fn www_is_the_same_site() {
        assert!(matches("example.com", "https://www.example.com/"));
        assert!(matches("www.example.com", "https://example.com/"));
        assert!(!matches("example.com", "https://www2.example.com/"));
        assert!(!matches("example.com", "https://www.www.example.com/"));
        // These belong to different people
        assert!(!matches("github.io", "https://www.github.io/"));
        assert!(!matches("www.github.io", "https://github.io/"));
        assert!(!matches("www.co.uk", "https://co.uk/"));
        assert!(!matches("intranet", "https://www.intranet/"));
    }

    #[test]
    fn subdomains_only_when_allowed() {
        let page = "https://login.example.com/";
        assert!(!matches("example.com", page));
        assert!(with_subdomains("example.com", page));
        assert!(with_subdomains("www.example.com", page));
        assert!(with_subdomains("example.com", "https://a.b.example.com/"));
        assert!(with_subdomains("example.com", "https://example.com/"));
        for page in [
            "https://evilexample.com/",
            "https://example.com.evil.org/",
            "https://example.org/",
        ] {
            assert!(!with_subdomains("example.com", page), "{page}");
        }
        assert!(!with_subdomains(
            "login.example.com",
            "https://example.com/"
        ));
        assert!(!with_subdomains(
            "login.example.com",
            "https://mail.example.com/"
        ));
    }

    #[test]
    fn hosting_domains_have_no_subdomains_of_their_own() {
        for (site, page) in [
            ("github.io", "https://someone.github.io/"),
            ("co.uk", "https://bank.co.uk/"),
            ("com", "https://example.com/"),
            ("localhost", "https://app.localhost/"),
            ("nas", "https://other.nas/"),
        ] {
            assert!(!with_subdomains(site, page), "{site} {page}");
        }
        assert!(matches("me.github.io", "https://me.github.io/"));
        assert!(!matches("me.github.io", "https://you.github.io/"));
        assert!(with_subdomains("me.github.io", "https://app.me.github.io/"));
    }

    #[test]
    fn unencrypted_pages_only_when_saved_as_such() {
        assert!(!matches("example.com", "http://example.com/"));
        assert!(!matches("https://example.com", "http://example.com/"));
        assert!(matches("http://example.com", "http://example.com/"));
        assert!(matches("http://example.com", "https://example.com/"));
        assert!(!with_subdomains("example.com", "http://login.example.com/"));
    }

    #[test]
    fn the_port_must_be_the_same() {
        assert!(matches("example.com:443", "https://example.com/"));
        assert!(matches("http://example.com:80", "http://example.com/"));
        assert!(matches("example.com:8443", "https://example.com:8443/"));
        assert!(matches("localhost:3000", "https://localhost:3000/"));
        assert!(!matches("example.com", "https://example.com:8443/"));
        assert!(!matches("example.com:8443", "https://example.com/"));
        assert!(!with_subdomains(
            "example.com",
            "https://login.example.com:8443/"
        ));
    }

    #[test]
    fn ip_addresses_must_be_exact() {
        assert!(matches("192.168.1.10", "https://192.168.1.10/"));
        assert!(matches("http://192.168.1.10", "http://192.168.1.10/"));
        assert!(matches("[::1]:8443", "https://[0:0::1]:8443/"));
        // Another way to write the same address
        assert!(matches("192.168.1.10", "https://0xc0a8010a/"));
        for site in ["192.168.1.1", "168.1.10", "1.10"] {
            assert!(!with_subdomains(site, "https://192.168.1.10/"), "{site}");
        }
        assert!(!with_subdomains(
            "192.168.1.10",
            "https://www.192.168.1.10.example.com/"
        ));
    }

    #[test]
    fn international_names() {
        assert!(matches("bücher.example", "https://xn--bcher-kva.example/"));
        assert!(matches("BÜCHER.example", "https://bücher.example/"));
        // The first letter is Cyrillic
        assert!(!matches("apple.com", "https://аpple.com/"));
        let fake = Page::parse("https://аpple.com/").unwrap();
        assert_eq!(fake.name(), "xn--pple-43d.com");
    }

    #[test]
    fn things_that_are_not_sites() {
        for address in [
            "",
            "   ",
            "my bank",
            "two\nlines",
            "https://",
            "ftp://example.com",
            "javascript://example.com",
            "file:///C:/page.html",
            "example.com@evil.org",
            "https://user:pass@example.com",
            "https:\\\\example.com",
            "*.example.com:x",
        ] {
            assert_eq!(Site::parse(address, false), None, "{address}");
        }
        assert_eq!(Site::parse(&"a".repeat(5000), false), None);
        for address in [
            "about:blank",
            "chrome://settings",
            "chrome-extension://abc/popup.html",
            "file:///C:/page.html",
            "data:text/html,page",
            "blob:https://example.com/1",
            "https://example.com@evil.org/",
            "example.com",
            "",
        ] {
            assert_eq!(Page::parse(address), None, "{address}");
        }
    }

    #[test]
    fn names_and_sites_of_pages() {
        for (address, name, site) in [
            ("https://Example.com/a?b#c", "example.com", "example.com"),
            (
                "https://example.com:8443/",
                "example.com:8443",
                "example.com:8443",
            ),
            ("http://nas/", "nas", "http://nas"),
            ("https://[::1]:1/", "[::1]:1", "[::1]:1"),
        ] {
            let page = Page::parse(address).unwrap();
            assert_eq!((page.name().as_str(), page.site().as_str()), (name, site));
            assert!(Site::parse(&page.site(), false).unwrap().matches(&page));
        }
    }
}
