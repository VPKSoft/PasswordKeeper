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

//! The servers this device recognizes by their own key.
//!
//! Most servers have a self-signed certificate, which proves nothing by itself. The user gets the code of the server's
//! key from someone who has it already, and the app then connects only to a server that has the same key. There is no
//! way to accept a server without the code, as the first connection is when a fake server could do the most harm.

use crate::{client::normalize_key_text, error::codes, Error, Result};
use rustls::{
    client::{
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        ClientConfig,
    },
    crypto::{aws_lc_rs, verify_tls13_signature, CryptoProvider},
    pki_types::{CertificateDer, ServerName, UnixTime},
    server::ParsedCertificate,
    version::TLS13,
    CertificateError, DigitallySignedStruct, SignatureScheme,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};
use tempfile::NamedTempFile;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CODE_LEN: usize = 30;

/// The first 150 bits of the SHA-256 hash of the server's public key. It isn't secret.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct ServerCode(String);

impl ServerCode {
    /// Calculates the code like `ServerKey.cs` of the server does.
    fn of_key(subject_public_key_info: &[u8]) -> Self {
        let hash = Sha256::digest(subject_public_key_info);
        let code = (0..CODE_LEN)
            .map(|i| {
                let bit = i * 5;
                let two_bytes = u16::from_be_bytes([hash[bit / 8], hash[bit / 8 + 1]]);
                ALPHABET[usize::from(two_bytes >> (11 - bit % 8)) & 31] as char
            })
            .collect();
        Self(code)
    }

    /// Reads a typed code.
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let code = normalize_key_text(text);
        if code.len() == CODE_LEN && code.bytes().all(|c| ALPHABET.contains(&c)) {
            Ok(Self(code.to_string()))
        } else {
            Err(Error::new(
                codes::WRONG_SERVER_CODE,
                "The server code is not complete.",
            ))
        }
    }
}

impl TryFrom<String> for ServerCode {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        Self::parse(&text)
    }
}

impl From<ServerCode> for String {
    fn from(code: ServerCode) -> Self {
        code.to_string()
    }
}

impl fmt::Display for ServerCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, character) in self.0.chars().enumerate() {
            if i > 0 && i % 6 == 0 {
                f.write_str("-")?;
            }
            write!(f, "{character}")?;
        }
        Ok(())
    }
}

/// Remembers the codes of the servers, by their addresses.
#[derive(Default)]
pub struct KnownServers {
    codes: Mutex<BTreeMap<String, ServerCode>>,
    file: Option<PathBuf>,
}

impl KnownServers {
    /// Keeps the codes also in a file. If it can't be read, the codes are asked for again.
    pub fn in_file(file: impl Into<PathBuf>) -> Self {
        let file = file.into();
        let codes = fs::read(&file)
            .ok()
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default();
        Self {
            codes: Mutex::new(codes),
            file: Some(file),
        }
    }

    pub(crate) fn get(&self, address: &str) -> Option<ServerCode> {
        let codes = self.codes.lock().unwrap_or_else(PoisonError::into_inner);
        codes.get(address).cloned()
    }

    /// Remembers a code in place of an earlier one. If saving fails, it is remembered until the app closes.
    pub(crate) fn set(&self, address: &str, code: ServerCode) {
        let mut codes = self.codes.lock().unwrap_or_else(PoisonError::into_inner);
        if codes.get(address) == Some(&code) {
            return;
        }
        codes.insert(address.to_owned(), code);
        if let Some(file) = &self.file {
            let _ = save(file, &codes);
        }
    }
}

fn save(file: &Path, codes: &BTreeMap<String, ServerCode>) -> io::Result<()> {
    let folder = file.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut new_file = NamedTempFile::new_in(folder)?;
    new_file.write_all(&serde_json::to_vec(codes)?)?;
    new_file.as_file().sync_all()?;
    new_file.persist(file)?;
    Ok(())
}

/// The settings for connecting only to the server that has the key of the code.
pub(crate) fn tls_config(code: ServerCode) -> Result<ClientConfig> {
    let provider = Arc::new(aws_lc_rs::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&TLS13])
        .map_err(|error| Error::new(codes::CONNECTION_FAILED, error.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(KeyVerifier { code, provider }))
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

/// Accepts only a certificate with the right key. The name and the dates in it don't matter, as the server has written
/// them itself.
#[derive(Debug)]
struct KeyVerifier {
    code: ServerCode,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for KeyVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        let certificate = ParsedCertificate::try_from(end_entity)?;
        if ServerCode::of_key(&certificate.subject_public_key_info()) == self.code {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(CertificateError::ApplicationVerificationFailure.into())
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not accepted".to_owned()))
    }

    /// Anyone can copy the certificate, but only the server can sign with its key.
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Api;
    use rcgen::{generate_simple_self_signed, CertifiedKey as NewCertificate, PublicKeyData};
    use reqwest::Method;
    use rustls::{
        pki_types::PrivatePkcs8KeyDer,
        server::{ClientHello, ResolvesServerCert},
        sign::CertifiedKey,
        ServerConfig, ServerConnection, StreamOwned,
    };
    use std::{io::Read, net::TcpListener, thread};

    fn certificate() -> NewCertificate<rcgen::KeyPair> {
        generate_simple_self_signed(["password-keeper".to_owned()]).unwrap()
    }

    fn code_of(certificate: &NewCertificate<rcgen::KeyPair>) -> ServerCode {
        ServerCode::of_key(&certificate.signing_key.subject_public_key_info())
    }

    #[derive(Debug)]
    struct Always(Arc<CertifiedKey>);

    impl ResolvesServerCert for Always {
        fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    /// Answers one request, showing one certificate but signing with the key of another.
    async fn connect(
        shown: &NewCertificate<rcgen::KeyPair>,
        used: &NewCertificate<rcgen::KeyPair>,
        code: Option<ServerCode>,
    ) -> Result<u32> {
        let provider = Arc::new(aws_lc_rs::default_provider());
        let key = PrivatePkcs8KeyDer::from(used.signing_key.serialize_der());
        let key = provider.key_provider.load_private_key(key.into()).unwrap();
        let key = CertifiedKey::new(vec![shown.cert.der().clone()], key);
        let config = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&TLS13])
            .unwrap()
            .with_no_client_auth()
            .with_cert_resolver(Arc::new(Always(Arc::new(key))));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("https://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let connection = ServerConnection::new(Arc::new(config)).unwrap();
            let mut stream = StreamOwned::new(connection, socket);
            // Fails when the client refuses the server
            if stream.read(&mut [0; 4096]).is_ok_and(|count| count > 0) {
                let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\n7";
                stream.write_all(answer).unwrap();
                stream.conn.send_close_notify();
                let _ = stream.flush();
            }
        });
        let answer = Api::new(&address, code)
            .unwrap()
            .send(Method::GET, "/", None::<&()>, None)
            .await;
        server.join().unwrap();
        answer
    }

    #[tokio::test]
    async fn connects_only_to_the_server_with_the_right_key() {
        let server = certificate();
        let other = certificate();

        assert_eq!(
            connect(&server, &server, Some(code_of(&server))).await,
            Ok(7)
        );

        let error = connect(&other, &other, Some(code_of(&server)))
            .await
            .unwrap_err();
        assert_eq!(error.code, codes::SERVER_KEY_CHANGED, "{error}");

        let error = connect(&server, &server, None).await.unwrap_err();
        assert_eq!(error.code, codes::SERVER_CODE_NEEDED, "{error}");
    }

    #[tokio::test]
    async fn a_copied_certificate_is_not_enough() {
        let server = certificate();
        let other = certificate();

        let error = connect(&server, &other, Some(code_of(&server)))
            .await
            .unwrap_err();
        assert_eq!(error.code, codes::SERVER_KEY_CHANGED, "{error}");
    }

    #[test]
    fn the_code_is_calculated_like_on_the_server() {
        // The same value is in ServerKeyTests.cs of the server
        let code = ServerCode::of_key(b"a public key");
        let text = "1DSMHY-G3H5RC-93P0FK-BKPRJQ-YEFCG4";
        assert_eq!(code.to_string(), text);
        assert_eq!(ServerCode::parse(text).unwrap(), code);
        let typed = " ldsmhy g3h5rc 93pofk bkprjq yefcg4 ";
        assert_eq!(ServerCode::parse(typed).unwrap(), code);
        for wrong in [
            "",
            "1DSMHY",
            "1DSMHY-G3H5RC-93P0FK-BKPRJQ-YEFCGU",
            &text.repeat(2),
        ] {
            let error = ServerCode::parse(wrong).unwrap_err();
            assert_eq!(error.code, codes::WRONG_SERVER_CODE);
        }
    }

    #[test]
    fn codes_are_remembered_for_each_address() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("new").join("known-servers.json");
        let (first, second) = (ServerCode::of_key(b"1"), ServerCode::of_key(b"2"));
        let servers = KnownServers::in_file(&file);
        assert!(servers.get("https://a").is_none());
        servers.set("https://a", first.clone());
        servers.set("https://b", first);
        servers.set("https://a", second.clone());

        let servers = KnownServers::in_file(&file);
        assert_eq!(servers.get("https://a"), Some(second));
        assert!(servers.get("https://b").is_some());

        fs::write(&file, "damaged").unwrap();
        assert!(KnownServers::in_file(&file).get("https://a").is_none());
    }
}
