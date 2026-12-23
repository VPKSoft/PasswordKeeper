/*
MIT License

Copyright (c) 2023 Petteri Kautonen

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

use serde_derive::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use totp_rs::TOTP;

/// A `struct` for response of the OTPAuth one time key generation.
#[derive(Debug, Serialize, Deserialize)]
pub struct Auth2FAResult {
    /// The name of the OTPAuth data for which the key was generated for.
    name: String,
    /// The issuer of the OTPAuth data for which the key was generated for.
    issuer: String,
    /// The one time key for the OTPAuth data.
    pub key: String,
    /// The time in seconds a key is valid for.
    period: u64,
    /// The time when the next key replaces this one, as seconds since the Unix epoch.
    pub valid_until: u64,
    /// A value indicating whether the key was successfully generated.
    pub success: bool,
    /// An error message if an error occurred in key generation.
    error_message: String,
}

// The default value for the Auth2FAResult struct.

/// The default implementation for the `Auth2FAResult` `struct`.
impl ::std::default::Default for Auth2FAResult {
    /// The default value for the `Auth2FAResult` `struct`.
    /// # Arguments
    ///
    /// # Returns
    /// The default value for the `Auth2FAResult` `struct`.    
    fn default() -> Self {
        Self {
            name: "".to_string(),
            issuer: "".to_string(),
            key: "".to_string(),
            period: 0,
            valid_until: 0,
            success: true,
            error_message: "".to_string(),
        }
    }
}

///  Returns a default error value for the `Auth2FAResult` `struct`.
///
/// # Arguments
/// * `error_message` - Error message for the error which occurred during the TOTP generation.
///
/// # Returns
/// a default error value for the `Auth2FAResult` `struct`.
fn aut_error(error_message: String) -> Auth2FAResult {
    let result = Auth2FAResult {
        name: "".to_string(),
        issuer: "".to_string(),
        key: "".to_string(),
        period: 0,
        valid_until: 0,
        success: false,
        error_message: error_message,
    };

    result
}

/// Generates a `Auth2FAResult` value from the specified OTPAuth URL for the current time.
/// # Arguments
///
/// * `otpauth` - The OTPAuth URL.
///
/// # Returns
/// An `Auth2FAResult` `struct` value.
///
/// # Remarks
/// * In case of error the the `Auth2FAResult.success` value is set to `false`.
pub fn gen_secret_otpauth(otpauth: String) -> Auth2FAResult {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(time) => gen_secret_otpauth_at(otpauth, time.as_secs()),
        Err(e) => aut_error(e.to_string()),
    }
}

/// Generates a `Auth2FAResult` value from the specified OTPAuth URL for the specified time.
/// # Arguments
///
/// * `otpauth` - The OTPAuth URL.
/// * `time` - The time as seconds since the Unix epoch.
///
/// # Returns
/// An `Auth2FAResult` `struct` value.
fn gen_secret_otpauth_at(otpauth: String, time: u64) -> Auth2FAResult {
    // The unchecked version accepts other than minimum of 128-bit secrets,
    // which is a requirement of the RFC6238 standard.
    match TOTP::from_url_unchecked(otpauth) {
        // The time is divided by the period.
        Ok(totp) if totp.step == 0 => aut_error("The period can not be zero.".to_string()),
        Ok(totp) => Auth2FAResult {
            key: totp.generate(time),
            period: totp.step,
            valid_until: totp.next_step(time),
            name: totp.account_name,
            // Check if there is an issuer defined, otherwise set the issuer into an empty string.
            issuer: totp.issuer.unwrap_or_default(),
            success: true,
            error_message: "".to_string(),
        },
        // The TOTP creation failed.
        Err(e) => aut_error(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The secret of the test values in the RFC 6238, "12345678901234567890"
    const SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    fn generate(parameters: &str, time: u64) -> Auth2FAResult {
        gen_secret_otpauth_at(
            format!("otpauth://totp/Issuer:name?secret={SECRET}&issuer=Issuer{parameters}"),
            time,
        )
    }

    #[test]
    fn gives_the_rfc_codes_and_their_validity() {
        for (time, key, valid_until) in [
            (59, "94287082", 60),
            (1_111_111_109, "07081804", 1_111_111_110),
            (1_111_111_111, "14050471", 1_111_111_140),
        ] {
            let result = generate("&digits=8", time);
            assert!(result.success);
            assert_eq!(result.key, key);
            assert_eq!(result.period, 30);
            assert_eq!(result.valid_until, valid_until);
        }
    }

    #[test]
    fn follows_the_period_of_the_url() {
        let result = generate("&period=60", 60);
        assert_eq!((result.period, result.valid_until), (60, 120));
        assert_eq!(result.key, generate("&period=60", 119).key);
        assert_ne!(result.key, generate("&period=60", 120).key);
    }

    #[test]
    fn fails_with_urls_that_give_no_codes() {
        assert!(!generate("&period=0", 60).success);
        assert!(!generate("&algorithm=MD5", 60).success);
        assert!(
            !gen_secret_otpauth_at(format!("otpauth://hotp/name?secret={SECRET}&counter=0"), 60)
                .success
        );
        assert!(!gen_secret_otpauth_at("not a url".to_string(), 60).success);
    }
}
