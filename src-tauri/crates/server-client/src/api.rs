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

//! Requests to the server.

use crate::{
    error::codes,
    known_servers::{tls_config, ServerCode},
    Error, Result,
};
use reqwest::{redirect::Policy, tls::Version, Client, Method, StatusCode, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{error::Error as _, time::Duration};

/// The address of a server and the connections to it.
pub(crate) struct Api {
    http: Client,
    base: Url,
    code: Option<ServerCode>,
}

#[derive(Deserialize)]
struct Problem {
    code: Option<String>,
    detail: Option<String>,
}

/// Reads a typed address. HTTPS is added if it is missing.
fn parse_address(address: &str) -> Result<Url> {
    let invalid = || Error::new(codes::INVALID_ADDRESS, "The address is not valid.");
    let address = address.trim();
    let url = if address.contains("://") {
        Url::parse(address)
    } else {
        Url::parse(&format!("https://{address}"))
    }
    .map_err(|_| invalid())?;
    if url.scheme() != "https"
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid());
    }
    // Only the scheme, the host and the port are used
    Url::parse(&url.origin().ascii_serialization()).map_err(|_| invalid())
}

fn is_this_computer(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

impl Api {
    /// Connects only to the server with the given code. Without one, the certificate must be from an authority that this
    /// computer trusts.
    pub(crate) fn new(address: &str, code: Option<ServerCode>) -> Result<Self> {
        let base = parse_address(address)?;
        let mut builder = Client::builder()
            .https_only(true)
            // A redirect could lead the sign-in key to another server
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .user_agent("PasswordKeeper");
        if is_this_computer(&base) {
            builder = builder.no_proxy();
        }
        builder = match &code {
            Some(code) => builder.tls_backend_preconfigured(tls_config(code.clone())?),
            None => builder.tls_version_min(Version::TLS_1_3),
        };
        let http = builder
            .build()
            .map_err(|error| Error::new(codes::CONNECTION_FAILED, error.to_string()))?;
        Ok(Self { http, base, code })
    }

    /// The address without a slash at the end.
    pub(crate) fn address(&self) -> &str {
        self.base.as_str().trim_end_matches('/')
    }

    /// The code the server was recognized by.
    pub(crate) fn code(&self) -> Option<&ServerCode> {
        self.code.as_ref()
    }

    /// Sends a request. An empty answer is read as `()`.
    pub(crate) async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&impl Serialize>,
        access_token: Option<&str>,
    ) -> Result<T> {
        let url = self
            .base
            .join(path)
            .map_err(|_| Error::new(codes::INVALID_ADDRESS, "The address is not valid."))?;
        let mut request = self.http.request(method, url);
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(token) = access_token {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| self.connection_error(error))?;
        let status = response.status();
        let content = response
            .bytes()
            .await
            .map_err(|error| self.connection_error(error))?;
        if !status.is_success() {
            return Err(status_error(status, &content));
        }
        let content: &[u8] = if content.is_empty() {
            b"null"
        } else {
            &content
        };
        serde_json::from_slice(content).map_err(|_| not_a_server())
    }

    fn connection_error(&self, error: reqwest::Error) -> Error {
        // The innermost error tells the actual reason
        let mut text = error.to_string();
        let mut source = error.source();
        while let Some(inner) = source {
            text = inner.to_string();
            source = inner.source();
        }
        let code = match (text.to_lowercase().contains("certificate"), &self.code) {
            (true, Some(_)) => codes::SERVER_KEY_CHANGED,
            (true, None) => codes::SERVER_CODE_NEEDED,
            (false, _) => codes::CONNECTION_FAILED,
        };
        Error::new(code, text)
    }
}

fn not_a_server() -> Error {
    Error::new(
        codes::NOT_A_SERVER,
        "The answer is not from a PasswordKeeper server.",
    )
}

fn status_error(status: StatusCode, content: &[u8]) -> Error {
    let problem = serde_json::from_slice::<Problem>(content).ok();
    if let Some(Problem {
        code: Some(code),
        detail,
    }) = problem
    {
        return Error::new(&code, detail.unwrap_or_default());
    }
    let code = match status {
        StatusCode::UNAUTHORIZED => codes::UNAUTHORIZED,
        StatusCode::FORBIDDEN => codes::NOT_ALLOWED,
        StatusCode::TOO_MANY_REQUESTS => codes::TOO_MANY_ATTEMPTS,
        StatusCode::BAD_REQUEST => codes::INVALID_REQUEST,
        _ if status.is_server_error() => codes::SERVER_ERROR,
        _ => return not_a_server(),
    };
    Error::new(code, format!("The server answered {status}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(text: &str) -> Option<String> {
        Api::new(text, None)
            .ok()
            .map(|api| api.address().to_owned())
    }

    #[test]
    fn adds_https_and_keeps_only_the_origin() {
        for text in [
            "passwords.example.com",
            " https://passwords.example.com/ ",
            "https://PASSWORDS.example.com:443/some/path?query#fragment",
        ] {
            assert_eq!(
                address(text).as_deref(),
                Some("https://passwords.example.com")
            );
        }
        assert_eq!(
            address("passwords.example.com:8443").as_deref(),
            Some("https://passwords.example.com:8443")
        );
    }

    #[test]
    fn refuses_unencrypted_connections() {
        for text in [
            "http://localhost:8080",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
            "http://passwords.example.com",
            "http://localhost.example.com",
            "http://192.168.1.2:8080",
        ] {
            assert_eq!(address(text), None, "{text}");
        }
    }

    #[test]
    fn refuses_malformed_addresses() {
        for text in [
            "",
            "   ",
            "https://",
            "ftp://example.com",
            "file:///c:/x",
            "https://user:pw@example.com",
        ] {
            assert_eq!(address(text), None, "{text}");
        }
    }
}
