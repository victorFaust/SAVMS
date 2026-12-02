//! TOTP (RFC 6238) and recovery codes.

use anyhow::{anyhow, Result};
use rand::Rng;
use totp_rs::{Algorithm, Secret, TOTP};

pub const ISSUER: &str = "SAVMS";

fn build(secret_b32: &str, account: &str) -> Result<TOTP> {
    let bytes = Secret::Encoded(secret_b32.to_string())
        .to_bytes()
        .map_err(|e| anyhow!("invalid TOTP secret: {e:?}"))?;
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        bytes,
        Some(ISSUER.into()),
        account.into(),
    )
    .map_err(|e| anyhow!("invalid TOTP parameters: {e}"))
}

/// New base32 secret.
pub fn new_secret() -> String {
    Secret::generate_secret().to_encoded().to_string()
}

pub fn otpauth_url(secret_b32: &str, account: &str) -> Result<String> {
    Ok(build(secret_b32, account)?.get_url())
}

/// Checks a code, allowing one 30s step of clock skew either way.
pub fn verify(secret_b32: &str, account: &str, code: &str) -> bool {
    let code = code.trim().replace(' ', "");
    build(secret_b32, account)
        .and_then(|t| t.check_current(&code).map_err(|e| anyhow!("{e}")))
        .unwrap_or(false)
}

/// Ten human-friendly one-time recovery codes, e.g. `k3f9-2mxq`.
pub fn recovery_codes() -> Vec<String> {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut rng = rand::thread_rng();
    (0..10)
        .map(|_| {
            let mut s: String = (0..8)
                .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
                .collect();
            s.insert(4, '-');
            s
        })
        .collect()
}

pub fn normalise_recovery_code(code: &str) -> String {
    code.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_code_verifies() {
        let secret = new_secret();
        let code = build(&secret, "a@b.c").unwrap().generate_current().unwrap();
        assert!(verify(&secret, "a@b.c", &code));
        assert!(!verify(&secret, "a@b.c", "000000") || code == "000000");
    }

    #[test]
    fn recovery_codes_shape() {
        let codes = recovery_codes();
        assert_eq!(codes.len(), 10);
        assert!(codes
            .iter()
            .all(|c| c.len() == 9 && c.as_bytes()[4] == b'-'));
    }
}
