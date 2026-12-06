//! Check codes: text form, normalization and key derivation.
//! See `spec/check-code-v1.md` sections 1 and 2.

use crate::error::{codes, CoreError};
use hkdf::Hkdf;
use sha2::Sha256;

pub const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const CODE_BYTES: usize = 10;
pub const CODE_CHARS: usize = 16;

const SALT: &[u8] = b"NPP-CODE-V1";

/// An 80-bit check code.
#[derive(Clone, PartialEq, Eq)]
pub struct CheckCode([u8; CODE_BYTES]);

/// Values derived from a check code. The platform only ever sees `lookup_id`.
pub struct Derived {
    /// 32 lowercase hex characters.
    pub lookup_id: String,
    pub enc_key: [u8; 32],
    pub nonce: [u8; 12],
}

/// Strips separators, uppercases, maps O to 0 and I/L to 1. `None` when the result is not a code.
pub fn normalize(input: &str) -> Option<String> {
    let mut out = String::with_capacity(CODE_CHARS);
    for ch in input.chars() {
        if ch.is_whitespace() || ch == '-' {
            continue;
        }
        let c = match ch.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !c.is_ascii() || !ALPHABET.contains(&(c as u8)) {
            return None;
        }
        out.push(c);
    }
    if out.len() == CODE_CHARS {
        Some(out)
    } else {
        None
    }
}

impl CheckCode {
    pub fn from_bytes(bytes: [u8; CODE_BYTES]) -> Self {
        CheckCode(bytes)
    }

    /// Parses a code as typed by a user.
    pub fn parse(input: &str) -> Result<Self, CoreError> {
        let text = normalize(input).ok_or_else(|| CoreError::new(codes::CODE_INVALID_FORMAT))?;
        let mut acc: u128 = 0;
        for c in text.bytes() {
            // `normalize` guarantees every character is in the alphabet.
            let v = ALPHABET.iter().position(|&a| a == c).unwrap_or(0) as u128;
            acc = (acc << 5) | v;
        }
        let be = acc.to_be_bytes();
        let mut bytes = [0u8; CODE_BYTES];
        bytes.copy_from_slice(&be[16 - CODE_BYTES..]);
        Ok(CheckCode(bytes))
    }

    pub fn bytes(&self) -> &[u8; CODE_BYTES] {
        &self.0
    }

    /// 16 characters without separators.
    pub fn text(&self) -> String {
        let mut acc: u128 = 0;
        for b in self.0 {
            acc = (acc << 8) | b as u128;
        }
        (0..CODE_CHARS)
            .rev()
            .map(|i| ALPHABET[((acc >> (i * 5)) & 31) as usize] as char)
            .collect()
    }

    /// `XXXX-XXXX-XXXX-XXXX`
    pub fn display(&self) -> String {
        let text = self.text();
        let groups: Vec<&str> = (0..4).map(|i| &text[i * 4..i * 4 + 4]).collect();
        groups.join("-")
    }

    pub fn derive(&self) -> Derived {
        let hk = Hkdf::<Sha256>::new(Some(SALT), &self.0);
        let mut lookup = [0u8; 16];
        let mut enc_key = [0u8; 32];
        let mut nonce = [0u8; 12];
        // HKDF-SHA256 only fails for outputs longer than 255 * 32 bytes.
        hk.expand(b"lookup", &mut lookup)
            .expect("hkdf output length");
        hk.expand(b"enc", &mut enc_key).expect("hkdf output length");
        hk.expand(b"nonce", &mut nonce).expect("hkdf output length");
        Derived {
            lookup_id: to_hex(&lookup),
            enc_key,
            nonce,
        }
    }
}

// A code is a secret. Keep it out of logs.
impl std::fmt::Debug for CheckCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CheckCode(..)")
    }
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let code =
            CheckCode::from_bytes([0x00, 0x44, 0x32, 0x14, 0xc7, 0x42, 0x54, 0xb6, 0x35, 0xcf]);
        assert_eq!(code.text(), "0123456789ABCDEF");
        assert_eq!(code.display(), "0123-4567-89AB-CDEF");
        assert_eq!(CheckCode::parse(&code.display()).unwrap(), code);
        assert_eq!(CheckCode::from_bytes([0xff; 10]).text(), "ZZZZZZZZZZZZZZZZ");
    }

    #[test]
    fn normalization() {
        assert_eq!(
            normalize("oOiIlL0011223344").as_deref(),
            Some("0011110011223344")
        );
        assert_eq!(
            normalize(" 0123 4567-89ab cdef "),
            Some("0123456789ABCDEF".to_string())
        );
        assert_eq!(normalize("ABCD"), None);
        assert_eq!(normalize("UUUUUUUUUUUUUUUU"), None);
        assert_eq!(normalize("０１２３456789ABCDEF"), None);
    }

    #[test]
    fn hex() {
        assert_eq!(from_hex("00ff10"), Some(vec![0, 255, 16]));
        assert_eq!(from_hex("0"), None);
        assert_eq!(from_hex("zz"), None);
        assert_eq!(to_hex(&[0, 255, 16]), "00ff10");
    }
}
