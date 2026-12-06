//! Opening a check code: decrypt, verify the signature, parse.
//! See `spec/check-code-v1.md` sections 3 to 5, 7 and 9.

use crate::code::{from_hex, CheckCode};
use crate::config::{Config, MAX_PAYLOAD_BYTES};
use crate::error::{codes, CoreError};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

const MAGIC: &[u8; 4] = b"NPC1";
const SIGN_CONTEXT: &[u8] = b"NPP-CONFIG-V1\0";
const BLOB_AAD: &[u8] = b"NPP-BLOB-V1";
const BLOB_VERSION: u8 = 1;
const HEADER_LEN: usize = 4 + 1 + 4 + 64;
const GCM_TAG_LEN: usize = 16;

/// Platform public keys shipped in official builds. Empty until the platform has production keys.
/// Rotation: ship a build that lists the new key, then start signing with it.
const PRODUCTION_KEYS_HEX: &[&str] = &[];

/// Public half of the PUBLIC test key in `spec/test-vectors/checkcode-v1.json`.
#[cfg(any(test, feature = "dev-keys"))]
const DEV_TEST_KEY_HEX: &str = "03a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b8";

/// First 4 bytes of SHA-256 of the public key.
pub fn key_id(public_key: &[u8; 32]) -> [u8; 4] {
    let digest = Sha256::digest(public_key);
    [digest[0], digest[1], digest[2], digest[3]]
}

/// The public keys this build accepts signatures from.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeys(Vec<[u8; 32]>);

fn key_from_hex(hex: &str) -> Option<[u8; 32]> {
    from_hex(hex)?.try_into().ok()
}

impl TrustedKeys {
    pub fn new(keys: Vec<[u8; 32]>) -> Self {
        TrustedKeys(keys)
    }

    /// Keys compiled into this build. Includes the public test key only with the `dev-keys` feature.
    pub fn builtin() -> Self {
        #[allow(unused_mut)]
        let mut keys: Vec<[u8; 32]> = PRODUCTION_KEYS_HEX
            .iter()
            .filter_map(|h| key_from_hex(h))
            .collect();
        #[cfg(any(test, feature = "dev-keys"))]
        keys.extend(key_from_hex(DEV_TEST_KEY_HEX));
        TrustedKeys(keys)
    }

    /// True when this build trusts the public test key and must not be given to users.
    pub fn includes_dev_key() -> bool {
        cfg!(any(test, feature = "dev-keys"))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn find(&self, id: &[u8]) -> Option<&[u8; 32]> {
        self.0.iter().find(|k| key_id(k).as_slice() == id)
    }
}

/// What a user can give the client.
#[derive(Debug)]
pub enum Input {
    /// Link or QR form: everything needed is in the link. Works offline.
    Link { blob: Vec<u8>, code: CheckCode },
    /// Short-code form: the blob has to be fetched from the platform by lookup id.
    ShortCode(CheckCode),
}

/// Decides which form the input is. Anything with a `#` is treated as a link.
pub fn parse_input(input: &str) -> Result<Input, CoreError> {
    let trimmed = input.trim();
    if trimmed.contains('#') {
        let (blob, code) = parse_link(trimmed)?;
        Ok(Input::Link { blob, code })
    } else {
        Ok(Input::ShortCode(CheckCode::parse(trimmed)?))
    }
}

/// Splits `…/c/<base64url blob>#<code>`. The host is ignored so links work under any mirror domain.
pub fn parse_link(link: &str) -> Result<(Vec<u8>, CheckCode), CoreError> {
    let bad = || CoreError::new(codes::CODE_INVALID_FORMAT);
    let (before, fragment) = link.split_once('#').ok_or_else(bad)?;
    let path = before.split('?').next().unwrap_or(before);
    let marker = path.rfind("/c/").ok_or_else(bad)?;
    let blob = URL_SAFE_NO_PAD
        .decode(&path[marker + 3..])
        .map_err(|_| bad())?;
    Ok((blob, CheckCode::parse(fragment)?))
}

/// Runs steps 1 to 7 of the verification order. On success the configuration can be shown to the user.
pub fn open(
    blob: &[u8],
    code: &CheckCode,
    keys: &TrustedKeys,
    now_unix: u64,
) -> Result<Config, CoreError> {
    let decrypt_failed = || CoreError::new(codes::CODE_DECRYPT_FAILED);
    if blob.len() < 1 + GCM_TAG_LEN || blob[0] != BLOB_VERSION {
        return Err(decrypt_failed());
    }
    let derived = code.derive();
    let cipher = Aes256Gcm::new_from_slice(&derived.enc_key).map_err(|_| decrypt_failed())?;
    let container = cipher
        .decrypt(
            Nonce::from_slice(&derived.nonce),
            Payload {
                msg: &blob[1..],
                aad: BLOB_AAD,
            },
        )
        .map_err(|_| decrypt_failed())?;

    if container.len() < HEADER_LEN || &container[..4] != MAGIC || container[4] != 0 {
        return Err(CoreError::with_detail(
            codes::CONFIG_INVALID,
            "bad container header",
        ));
    }
    let flags_and_key_id = &container[4..9];
    let signature = &container[9..HEADER_LEN];
    let payload = &container[HEADER_LEN..];
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(CoreError::with_detail(
            codes::CONFIG_INVALID,
            "payload too large",
        ));
    }

    let public_key = keys
        .find(&container[5..9])
        .ok_or_else(|| CoreError::new(codes::CODE_UNKNOWN_KEY))?;
    let bad_signature = || CoreError::new(codes::CODE_BAD_SIGNATURE);
    let verifying_key = VerifyingKey::from_bytes(public_key).map_err(|_| bad_signature())?;
    let signature = Signature::from_slice(signature).map_err(|_| bad_signature())?;
    let mut message = Vec::with_capacity(SIGN_CONTEXT.len() + 5 + payload.len());
    message.extend_from_slice(SIGN_CONTEXT);
    message.extend_from_slice(flags_and_key_id);
    message.extend_from_slice(payload);
    verifying_key
        .verify_strict(&message, &signature)
        .map_err(|_| bad_signature())?;

    // Only now is the payload trusted enough to parse.
    let config: Config = serde_json::from_slice(payload)
        .map_err(|e| CoreError::with_detail(codes::CONFIG_INVALID, e.to_string()))?;
    config.validate(now_unix)?;
    Ok(config)
}
