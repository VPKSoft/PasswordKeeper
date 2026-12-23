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

//! What the tests with a real server share.

use server_client::{KnownServers, MemoryStore, NewKeys, NoOfflineStore, Result, ServerClient};
use zeroize::Zeroizing;

pub const PASSWORD: &str = "correct horse battery";

pub fn client(device: &str) -> ServerClient {
    ServerClient::new(
        MemoryStore::default(),
        NoOfflineStore,
        KnownServers::default(),
        device,
    )
}

/// Gives the client the server code from the environment, like a user who has got it from the admin.
pub async fn trust(client: &ServerClient, server: &str) {
    let code = std::env::var("PASSWORD_KEEPER_TEST_SERVER_CODE").expect("the server code");
    client.trust_server(server, &code).await.unwrap();
}

pub fn text(value: &str) -> Zeroizing<String> {
    Zeroizing::new(value.to_owned())
}

pub fn end_of(keys: &NewKeys) -> &str {
    &keys.recovery_key[keys.recovery_key.len() - 8..]
}

#[track_caller]
pub fn assert_fails<T>(result: Result<T>, code: &str) {
    match result {
        Ok(_) => panic!("expected {code}"),
        Err(error) => assert_eq!(error.code, code, "{error}"),
    }
}
