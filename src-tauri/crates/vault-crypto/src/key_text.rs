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

//! Shows a 256-bit key as text that can be written down and typed back.
//!
//! The key and a 24-bit checksum are written in Crockford's Base32, which leaves out letters that
//! look like digits: `PKR-XXXXXXXX-...` with seven groups of eight characters.

use crate::{
    message::Message,
    secret::{Secret, KEY_LEN},
    Error, Result,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CHECKSUM_LEN: usize = 3;
const DATA_LEN: usize = KEY_LEN + CHECKSUM_LEN;
const CHAR_COUNT: usize = DATA_LEN * 8 / 5;
const GROUP_LEN: usize = 8;

fn checksum(prefix: &str, key: &[u8]) -> [u8; CHECKSUM_LEN] {
    let message = Zeroizing::new(
        Message::new("key text")
            .bytes(prefix.as_bytes())
            .bytes(key)
            .finish(),
    );
    let digest = Sha256::digest(message.as_slice());
    [digest[0], digest[1], digest[2]]
}

pub(crate) fn encode(prefix: &str, key: &Secret) -> Zeroizing<String> {
    let mut data = Zeroizing::new([0u8; DATA_LEN]);
    data[..KEY_LEN].copy_from_slice(key.as_bytes());
    data[KEY_LEN..].copy_from_slice(&checksum(prefix, key.as_bytes()));

    let mut text = Zeroizing::new(String::with_capacity(
        prefix.len() + CHAR_COUNT + CHAR_COUNT / GROUP_LEN,
    ));
    text.push_str(prefix);
    let (mut buffer, mut bits, mut count) = (0u32, 0, 0);
    for byte in data.iter() {
        buffer = ((buffer << 8) | u32::from(*byte)) & 0xFFFF;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            if count % GROUP_LEN == 0 {
                text.push('-');
            }
            text.push(char::from(ALPHABET[((buffer >> bits) & 31) as usize]));
            count += 1;
        }
    }
    text
}

fn value_of(character: char) -> Option<u32> {
    let character = match character.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|item| char::from(*item) == character)
        .map(|position| position as u32)
}

/// Reads the text back. Accepts lower case, missing or extra separators and the usual mix-ups of
/// `O` with `0`, and `I` or `L` with `1`.
pub(crate) fn decode(prefix: &str, text: &str) -> Result<Secret> {
    let mut characters = text.chars().filter(|c| !c.is_whitespace() && *c != '-');
    for expected in prefix.chars() {
        if characters.next().map(|c| c.to_ascii_uppercase()) != Some(expected) {
            return Err(Error::InvalidKeyText);
        }
    }

    let mut data = Zeroizing::new([0u8; DATA_LEN]);
    let (mut buffer, mut bits, mut position, mut count) = (0u32, 0, 0, 0);
    for character in characters {
        let value = value_of(character).ok_or(Error::InvalidKeyText)?;
        count += 1;
        if count > CHAR_COUNT {
            return Err(Error::InvalidKeyText);
        }
        buffer = ((buffer << 5) | value) & 0xFFFF;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            data[position] = ((buffer >> bits) & 0xFF) as u8;
            position += 1;
        }
    }

    let (key, sum) = data.split_at(KEY_LEN);
    if count != CHAR_COUNT || checksum(prefix, key) != sum {
        return Err(Error::InvalidKeyText);
    }
    Secret::from_slice(key)
}
