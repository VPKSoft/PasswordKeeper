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
//! Makes and uses the passkeys of websites, like an authenticator of [WebAuthn](https://www.w3.org/TR/webauthn-3/). A
//! private key is only in the entry and here: the browser gets only signatures.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use p256::{
    ecdsa::{signature::Signer, Signature, SigningKey},
    pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// The user was present and verified, and the passkey can be and is synchronized. Opening the vault with the master
/// password is what verifies the user.
const FLAGS: u8 = 0x01 | 0x04 | 0x08 | 0x10;
const HAS_CREDENTIAL: u8 = 0x40;

/// The longest challenge that is signed, and the longest user ID that the standard allows.
const MAX_CHALLENGE_LEN: usize = 1024;
const MAX_USER_ID_LEN: usize = 64;

/// A passkey as it is saved in the entry. The binary values are in Base64 for addresses, without padding.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Passkey {
    pub id: String,
    /// The site that the passkey is for, such as `example.com`.
    pub rp_id: String,
    pub user_id: String,
    pub user_name: String,
    /// In the format PKCS #8.
    pub private_key: Zeroizing<String>,
    /// In milliseconds since 1970.
    pub created_at: u64,
}

/// What the page gets when a passkey has been created.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Created {
    pub id: String,
    #[serde(rename = "clientDataJSON")]
    client_data: String,
    attestation_object: String,
    authenticator_data: String,
    public_key: String,
}

/// What the page gets when a passkey has been used.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    id: String,
    #[serde(rename = "clientDataJSON")]
    client_data: String,
    authenticator_data: String,
    signature: String,
    user_handle: String,
}

/// What is signed together with the challenge. The order of the fields is a part of the standard.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClientData<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    challenge: &'a str,
    origin: &'a str,
    cross_origin: bool,
}

fn encode(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn is_base64(text: &str, max_len: usize) -> bool {
    URL_SAFE_NO_PAD
        .decode(text)
        .is_ok_and(|bytes| !bytes.is_empty() && bytes.len() <= max_len)
}

fn client_data(kind: &str, challenge: &str, origin: &str) -> Option<Vec<u8>> {
    if !is_base64(challenge, MAX_CHALLENGE_LEN) {
        return None;
    }
    serde_json::to_vec(&ClientData {
        kind,
        challenge,
        origin,
        cross_origin: false,
    })
    .ok()
}

/// The beginning of the data that is signed. The number of uses is always 0, as a synchronized passkey can't count them.
fn authenticator_data(rp_id: &str, flags: u8) -> Vec<u8> {
    let mut data = Sha256::digest(rp_id).to_vec();
    data.extend([flags, 0, 0, 0, 0]);
    data
}

/// Writes the bytes in CBOR. Everything here is shorter than 65536 bytes.
fn cbor_bytes(target: &mut Vec<u8>, bytes: &[u8]) {
    match u8::try_from(bytes.len()) {
        Ok(len @ 0..=23) => target.push(0x40 | len),
        Ok(len) => target.extend([0x58, len]),
        Err(_) => {
            target.push(0x59);
            target.extend(&bytes.len().to_be_bytes()[size_of::<usize>() - 2..]);
        }
    }
    target.extend(bytes);
}

fn new_key() -> Option<SigningKey> {
    // Almost all values are good keys, so one try is enough in practice
    (0..10).find_map(|_| {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *bytes).ok()?;
        SigningKey::from_slice(&*bytes).ok()
    })
}

/// Creates a passkey. Gives nothing if the request isn't a proper one.
///
/// # Arguments
/// * `rp_id` - The site of the passkey, which must already be known to suit the page.
/// * `user_id` - The identifier that the site has given to the user.
/// * `origin` - The address of the site that the user has open.
pub fn create(
    rp_id: &str,
    user_id: &str,
    user_name: &str,
    challenge: &str,
    origin: &str,
    created_at: u64,
) -> Option<(Passkey, Created)> {
    if !is_base64(user_id, MAX_USER_ID_LEN) {
        return None;
    }
    let client_data = client_data("webauthn.create", challenge, origin)?;
    let key = new_key()?;
    let mut id = [0; 32];
    getrandom::fill(&mut id).ok()?;

    let point = key.verifying_key().to_sec1_point(false);
    let (x, y) = point.as_bytes()[1..].split_at(32);
    let mut data = authenticator_data(rp_id, FLAGS | HAS_CREDENTIAL);
    // No model of the authenticator, and the length of the ID
    data.extend([0; 16]);
    data.extend([0, 32]);
    data.extend(id);
    // The public key as a map with { 1: 2, 3: -7, -1: 1, -2: x, -3: y }
    data.extend([0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21]);
    cbor_bytes(&mut data, x);
    data.push(0x22);
    cbor_bytes(&mut data, y);

    // { "fmt": "none", "attStmt": {}, "authData": data }
    let mut attestation = b"\xa3\x63fmt\x64none\x67attStmt\xa0\x68authData".to_vec();
    cbor_bytes(&mut attestation, &data);

    let created = Created {
        id: encode(id),
        client_data: encode(client_data),
        attestation_object: encode(attestation),
        authenticator_data: encode(data),
        public_key: encode(key.verifying_key().to_public_key_der().ok()?.as_bytes()),
    };
    let passkey = Passkey {
        id: created.id.clone(),
        rp_id: rp_id.to_owned(),
        user_id: user_id.to_owned(),
        user_name: user_name.to_owned(),
        private_key: encode(key.to_pkcs8_der().ok()?.as_bytes()).into(),
        created_at,
    };
    Some((passkey, created))
}

impl Passkey {
    /// Signs in with the passkey. Gives nothing if the passkey is damaged or the request isn't a proper one.
    pub fn sign_in(&self, challenge: &str, origin: &str) -> Option<Used> {
        let client_data = client_data("webauthn.get", challenge, origin)?;
        let private_key = Zeroizing::new(URL_SAFE_NO_PAD.decode(&*self.private_key).ok()?);
        let key = SigningKey::from_pkcs8_der(&private_key).ok()?;
        let data = authenticator_data(&self.rp_id, FLAGS);
        let signed = [&data[..], &Sha256::digest(&client_data)].concat();
        let signature: Signature = key.sign(&signed);
        Some(Used {
            id: self.id.clone(),
            client_data: encode(client_data),
            authenticator_data: encode(data),
            signature: encode(signature.to_der()),
            user_handle: self.user_id.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::{
        ecdsa::{signature::Verifier, VerifyingKey},
        pkcs8::DecodePublicKey,
    };
    use serde_json::{json, Value};

    const ORIGIN: &str = "https://login.example.com";
    const CHALLENGE: &str = "Y2hhbGxlbmdl";

    fn new() -> (Passkey, Created) {
        create("example.com", "dXNlcg", "maria", CHALLENGE, ORIGIN, 1).unwrap()
    }

    fn decode(text: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(text).unwrap()
    }

    #[test]
    fn a_created_passkey_signs_in() {
        let (passkey, created) = new();
        let key = VerifyingKey::from_public_key_der(&decode(&created.public_key)).unwrap();
        let used = passkey.sign_in(CHALLENGE, ORIGIN).unwrap();
        let data = decode(&used.authenticator_data);
        assert_eq!(data[..32], Sha256::digest("example.com")[..]);
        assert_eq!(data[32..], [0x1d, 0, 0, 0, 0]);
        let signed = [data, Sha256::digest(decode(&used.client_data)).to_vec()].concat();
        let signature = Signature::from_der(&decode(&used.signature)).unwrap();
        key.verify(&signed, &signature).unwrap();
        assert_eq!((used.id, used.user_handle), (created.id, passkey.user_id));
        let client_data: Value = serde_json::from_slice(&decode(&used.client_data)).unwrap();
        assert_eq!(
            client_data,
            json!({ "type": "webauthn.get", "challenge": CHALLENGE, "origin": ORIGIN, "crossOrigin": false })
        );
    }

    #[test]
    fn the_data_of_a_created_passkey_has_the_right_form() {
        let (passkey, created) = new();
        let data = decode(&created.authenticator_data);
        // The hash, the flags and the counter, the model, the length, the ID and the key
        assert_eq!(data.len(), 32 + 5 + 16 + 2 + 32 + 77);
        assert_eq!(data[32], 0x5d);
        assert_eq!(data[55..87], decode(&passkey.id)[..]);
        let key = VerifyingKey::from_public_key_der(&decode(&created.public_key)).unwrap();
        let point = key.to_sec1_point(false);
        assert_eq!(data[97..129], point.as_bytes()[1..33]);
        assert_eq!(data[132..], point.as_bytes()[33..]);
        let attestation = decode(&created.attestation_object);
        assert!(attestation.ends_with(&[&[0x58, 164][..], &data].concat()));
        assert!(decode(&created.client_data).starts_with(br#"{"type":"webauthn.create","#));
        // Each one is different
        assert_ne!(passkey.id, new().0.id);
    }

    #[test]
    fn strange_requests_and_damaged_passkeys_give_nothing() {
        let (mut passkey, _) = new();
        for challenge in ["", "?", "a+b/", &encode([1; MAX_CHALLENGE_LEN + 1])] {
            assert!(passkey.sign_in(challenge, ORIGIN).is_none(), "{challenge}");
            assert!(create("example.com", "dXNlcg", "", challenge, ORIGIN, 1).is_none());
        }
        for user_id in ["", "?", &encode([1; MAX_USER_ID_LEN + 1])] {
            assert!(create("example.com", user_id, "", CHALLENGE, ORIGIN, 1).is_none());
        }
        for private_key in ["", "?", "AAAA"] {
            passkey.private_key = private_key.to_owned().into();
            assert!(passkey.sign_in(CHALLENGE, ORIGIN).is_none());
        }
    }
}
