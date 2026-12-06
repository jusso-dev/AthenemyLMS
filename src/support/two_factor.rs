//! Time-based one-time passwords (RFC 6238, HMAC-SHA1, 6 digits, 30-second steps) and recovery codes.

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

pub const ISSUER: &str = "Athenemy";
const STEP_SECONDS: i64 = 30;
const DIGITS: u32 = 6;
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A new random 160-bit secret, base32-encoded for authenticator apps.
pub fn generate_secret() -> String {
    let mut bytes = [0_u8; 20];
    getrandom::fill(&mut bytes).expect("the operating system couldn't provide random bytes");

    base32_encode(&bytes)
}

pub fn otpauth_uri(secret: &str, account: &str) -> String {
    let label: String = url::form_urlencoded::byte_serialize(format!("{ISSUER}:{account}").as_bytes()).collect();

    format!(
        "otpauth://totp/{label}?secret={secret}&issuer={ISSUER}&algorithm=SHA1&digits={DIGITS}&period={STEP_SECONDS}"
    )
}

/// The otpauth URI as a scannable QR code SVG.
pub fn qr_svg(uri: &str) -> laravel::Result<String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(code
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build())
}

pub fn current_step() -> i64 {
    laravel::now().timestamp().as_second().div_euclid(STEP_SECONDS)
}

pub fn code_at_step(secret: &str, step: i64) -> Option<String> {
    let key = base32_decode(secret)?;
    let mut mac = Hmac::<Sha1>::new_from_slice(&key).ok()?;
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();

    let offset = usize::from(hash[hash.len() - 1] & 0x0f);
    let binary = u32::from_be_bytes([hash[offset], hash[offset + 1], hash[offset + 2], hash[offset + 3]]) & 0x7fff_ffff;

    Some(format!(
        "{:0width$}",
        binary % 10_u32.pow(DIGITS),
        width = DIGITS as usize
    ))
}

pub fn current_code(secret: &str) -> Option<String> {
    code_at_step(secret, current_step())
}

/// The time step a code matches, allowing one step of clock drift either way. Steps at or before
/// `last_used` are rejected so a code can't be replayed...
pub fn verify(secret: &str, code: &str, last_used: Option<i64>) -> Option<i64> {
    let code = code.trim().replace(' ', "");
    if code.len() != DIGITS as usize || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let now = current_step();
    (now - 1..=now + 1)
        .filter(|step| last_used.is_none_or(|last| *step > last))
        .find(|step| code_at_step(secret, *step).is_some_and(|expected| constant_time_eq(&expected, &code)))
}

/// Ten single-use recovery codes, returned in plain text once and stored only as hashes.
pub fn generate_recovery_codes() -> Vec<String> {
    (0..10)
        .map(|_| {
            let raw = laravel::str::random(10).to_lowercase();
            format!("{}-{}", &raw[..5], &raw[5..])
        })
        .collect()
}

pub fn hash_recovery_code(code: &str) -> String {
    hex::encode(Sha256::digest(code.trim().to_lowercase().as_bytes()))
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0_u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn base32_encode(bytes: &[u8]) -> String {
    let mut output = String::new();
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for &byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            output.push(char::from(BASE32[((buffer >> bits) & 0x1f) as usize]));
        }
    }
    if bits > 0 {
        output.push(char::from(BASE32[((buffer << (5 - bits)) & 0x1f) as usize]));
    }

    output
}

fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for character in input.trim_end_matches('=').bytes() {
        let value = BASE32.iter().position(|&c| c == character.to_ascii_uppercase())? as u32;
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push((buffer >> bits) as u8);
        }
    }

    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_rfc_6238_sha1_vectors() {
        let secret = base32_encode(b"12345678901234567890");

        assert_eq!(code_at_step(&secret, 59 / 30).as_deref(), Some("287082"));
        assert_eq!(code_at_step(&secret, 1_111_111_109 / 30).as_deref(), Some("081804"));
        assert_eq!(code_at_step(&secret, 2_000_000_000 / 30).as_deref(), Some("279037"));
    }

    #[test]
    fn base32_round_trips() {
        let bytes = b"hello two factor";

        assert_eq!(base32_decode(&base32_encode(bytes)).as_deref(), Some(&bytes[..]));
    }
}
