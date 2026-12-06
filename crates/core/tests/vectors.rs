//! Checks the core against the shared test vectors in `spec/test-vectors`.
//! The issuing service (TypeScript) generates those files and is tested against them too,
//! so passing here means both implementations agree on the format.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use npp_core::check::Check;
use npp_core::code::{from_hex, to_hex, CheckCode};
use npp_core::config::ParsedTask;
use npp_core::envelope::{key_id, open, parse_input, parse_link, Input, TrustedKeys};
use npp_core::policy::check_host;
use npp_core::report::{ClientInfo, Environment, Status};
use npp_core::runner::{self, Progress};
use npp_core::summary;
use serde_json::Value;
use std::sync::atomic::AtomicBool;

const NOW: u64 = 1_796_553_600;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../spec/test-vectors/checkcode-v1.json")).unwrap()
}

fn test_key(v: &Value) -> [u8; 32] {
    from_hex(v["signing_key"]["public_key_hex"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap()
}

fn b64(v: &Value) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(v.as_str().unwrap()).unwrap()
}

fn encrypt(container: &[u8], code: &CheckCode) -> Vec<u8> {
    let d = code.derive();
    let cipher = Aes256Gcm::new_from_slice(&d.enc_key).unwrap();
    let mut blob = vec![1u8];
    blob.extend(
        cipher
            .encrypt(
                Nonce::from_slice(&d.nonce),
                Payload {
                    msg: container,
                    aad: b"NPP-BLOB-V1",
                },
            )
            .unwrap(),
    );
    blob
}

#[test]
fn code_text_and_derivation() {
    let v = vectors();
    let text = v["code"]["text"].as_str().unwrap();
    let code = CheckCode::parse(text).unwrap();
    assert_eq!(to_hex(code.bytes()), v["code"]["bytes_hex"]);
    assert_eq!(code.display(), v["code"]["display"]);
    for input in v["code"]["accepted_inputs"].as_array().unwrap() {
        assert_eq!(
            CheckCode::parse(input.as_str().unwrap()).unwrap().text(),
            text,
            "{}",
            input
        );
    }
    for input in v["code"]["rejected_inputs"].as_array().unwrap() {
        let err = CheckCode::parse(input.as_str().unwrap()).unwrap_err();
        assert_eq!(err.code, "code.invalid_format", "{}", input);
    }
    let d = code.derive();
    assert_eq!(d.lookup_id, v["code"]["lookup_id"]);
    assert_eq!(to_hex(&d.enc_key), v["code"]["enc_key_hex"]);
    assert_eq!(to_hex(&d.nonce), v["code"]["nonce_hex"]);
    assert_eq!(
        to_hex(&key_id(&test_key(&v))),
        v["signing_key"]["key_id_hex"]
    );
}

#[test]
fn open_cases() {
    let v = vectors();
    let keys = TrustedKeys::new(vec![test_key(&v)]);
    let code = CheckCode::parse(v["code"]["text"].as_str().unwrap()).unwrap();
    for case in v["cases"].as_array().unwrap() {
        let result = open(&b64(&case["blob_b64url"]), &code, &keys, NOW);
        match case["expect_error"].as_str() {
            Some(expected) => assert_eq!(result.unwrap_err().code, expected, "{}", case["name"]),
            None => {
                let config = result.unwrap();
                let payload: Value =
                    serde_json::from_str(case["payload_utf8"].as_str().unwrap()).unwrap();
                assert_eq!(
                    serde_json::to_value(&config).unwrap(),
                    payload,
                    "{}",
                    case["name"]
                );
            }
        }
    }
}

#[test]
fn link_form() {
    let v = vectors();
    let case = &v["cases"][0];
    let link = case["link"].as_str().unwrap();
    let (blob, code) = parse_link(link).unwrap();
    assert_eq!(blob, b64(&case["blob_b64url"]));
    assert_eq!(code.text(), v["code"]["text"]);

    // The host does not matter, and a custom scheme works too.
    let mirrored = link.replace("https://example.org/", "netpathproof://");
    assert_eq!(parse_link(&mirrored).unwrap().0, blob);

    assert!(matches!(parse_input(link).unwrap(), Input::Link { .. }));
    assert!(matches!(
        parse_input(" 0123-4567-89ab-cdef ").unwrap(),
        Input::ShortCode(_)
    ));
    assert_eq!(
        parse_input("hello").unwrap_err().code,
        "code.invalid_format"
    );
    assert_eq!(
        parse_input("https://example.org/x#0123-4567-89AB-CDEF")
            .unwrap_err()
            .code,
        "code.invalid_format"
    );
    assert_eq!(
        parse_input("https://example.org/c/!!!#0123-4567-89AB-CDEF")
            .unwrap_err()
            .code,
        "code.invalid_format"
    );
}

#[test]
fn rejections() {
    let v = vectors();
    let key = test_key(&v);
    let keys = TrustedKeys::new(vec![key]);
    let code = CheckCode::parse(v["code"]["text"].as_str().unwrap()).unwrap();
    let blob = b64(&v["cases"][0]["blob_b64url"]);

    let wrong_code = CheckCode::parse("0000-0000-0000-0000").unwrap();
    assert_eq!(
        open(&blob, &wrong_code, &keys, NOW).unwrap_err().code,
        "code.decrypt_failed"
    );

    let mut tampered = blob.clone();
    let n = tampered.len();
    tampered[n - 20] ^= 1;
    assert_eq!(
        open(&tampered, &code, &keys, NOW).unwrap_err().code,
        "code.decrypt_failed"
    );

    let mut wrong_version = blob.clone();
    wrong_version[0] = 2;
    assert_eq!(
        open(&wrong_version, &code, &keys, NOW).unwrap_err().code,
        "code.decrypt_failed"
    );
    assert_eq!(
        open(&[], &code, &keys, NOW).unwrap_err().code,
        "code.decrypt_failed"
    );

    assert_eq!(
        open(&blob, &code, &TrustedKeys::new(vec![]), NOW)
            .unwrap_err()
            .code,
        "code.unknown_key"
    );
    assert_eq!(
        open(&blob, &code, &TrustedKeys::new(vec![[7u8; 32]]), NOW)
            .unwrap_err()
            .code,
        "code.unknown_key"
    );

    // Valid encryption around a container whose signature or payload was altered.
    let container = b64(&v["cases"][0]["container_b64url"]);
    let mut bad_sig = container.clone();
    bad_sig[20] ^= 1;
    assert_eq!(
        open(&encrypt(&bad_sig, &code), &code, &keys, NOW)
            .unwrap_err()
            .code,
        "code.bad_signature"
    );
    let mut bad_payload = container.clone();
    let n = bad_payload.len();
    bad_payload[n - 3] ^= 1;
    assert_eq!(
        open(&encrypt(&bad_payload, &code), &code, &keys, NOW)
            .unwrap_err()
            .code,
        "code.bad_signature"
    );
    let mut bad_flags = container.clone();
    bad_flags[4] = 1;
    assert_eq!(
        open(&encrypt(&bad_flags, &code), &code, &keys, NOW)
            .unwrap_err()
            .code,
        "config.invalid"
    );
    assert_eq!(
        open(&encrypt(b"NPC1", &code), &code, &keys, NOW)
            .unwrap_err()
            .code,
        "config.invalid"
    );
}

#[test]
fn builtin_keys_in_test_builds_include_the_public_test_key() {
    let v = vectors();
    let code = CheckCode::parse(v["code"]["text"].as_str().unwrap()).unwrap();
    // Integration tests link the library without cfg(test), so this depends on the dev-keys feature.
    let expected_ok = cfg!(feature = "dev-keys");
    let result = open(
        &b64(&v["cases"][0]["blob_b64url"]),
        &code,
        &TrustedKeys::builtin(),
        NOW,
    );
    assert_eq!(result.is_ok(), expected_ok);
    if !expected_ok {
        assert_eq!(result.unwrap_err().code, "code.unknown_key");
    }
}

#[test]
fn policy_cases() {
    let v: Value =
        serde_json::from_str(include_str!("../../../spec/test-vectors/policy-v1.json")).unwrap();
    for case in v["hosts"].as_array().unwrap() {
        let host = case["host"].as_str().unwrap();
        assert_eq!(
            check_host(host).is_ok(),
            case["allowed"].as_bool().unwrap(),
            "host {:?}",
            host
        );
    }
}

/// End to end without touching the network: every task here is refused, unknown or not implemented.
#[test]
fn runner_reports_every_task() {
    let v = vectors();
    let keys = TrustedKeys::new(vec![test_key(&v)]);
    let code = CheckCode::parse(v["code"]["text"].as_str().unwrap()).unwrap();
    let mut config = open(&b64(&v["cases"][0]["blob_b64url"]), &code, &keys, NOW).unwrap();
    config.tasks = vec![
        serde_json::json!({ "kind": "tcp", "host": "127.0.0.1", "port": 80 }),
        serde_json::json!({ "kind": "dns", "host": "printer.local" }),
        serde_json::json!({ "kind": "trace", "host": "example.com" }),
        serde_json::json!({ "kind": "from_the_future", "host": "example.com" }),
    ];
    let check = Check::from_config(&config).unwrap();
    assert!(matches!(check.tasks[3], ParsedTask::Unknown { .. }));
    assert_eq!(
        check.preview.report_email.as_deref(),
        Some("netops@example.com")
    );

    let mut events = Vec::new();
    let report = runner::run(
        &check,
        ClientInfo::new("test", "0.0.0", "ru"),
        Environment::default(),
        &AtomicBool::new(false),
        &mut |p| match p {
            Progress::TaskStarted { index } => events.push(format!("start {}", index)),
            Progress::TaskFinished { result } => events.push(format!("end {}", result.index)),
        },
    );
    assert_eq!(
        events,
        ["start 0", "end 0", "start 1", "end 1", "start 2", "end 2", "start 3", "end 3"]
    );
    let got: Vec<(Status, &str)> = report
        .results
        .iter()
        .map(|r| (r.status, r.error.as_ref().unwrap().code.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (Status::Failed, "policy.forbidden_target"),
            (Status::Failed, "policy.forbidden_target"),
            (Status::Unsupported, "task.not_implemented"),
            (Status::Unsupported, "task.unknown_kind"),
        ]
    );
    assert_eq!(report.config_id.as_deref(), Some("c_3f9a1c0e7b2d4a68"));
    assert_eq!(report.issuer_id.as_deref(), Some("sp_demo"));

    // The report serializes with the field names of the specification.
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["v"], 1);
    assert!(json["preset_id"].is_null());
    assert_eq!(json["results"][0]["status"], "failed");
    assert_eq!(json["environment"]["proxy"], "unknown");

    // The summary uses the requested locale, and the issuer name in that locale.
    let text = summary::render(&report, Some(&check.preview), "ru");
    assert!(text.contains("Отчёт NetPathProof"));
    assert!(text.contains("Пример Геймс"));
    assert!(text.contains("127.0.0.1:80"));

    // A cancelled run reports every task as skipped.
    let cancelled = runner::run(
        &check,
        ClientInfo::new("test", "0.0.0", "en"),
        Environment::default(),
        &AtomicBool::new(true),
        &mut |_| {},
    );
    assert!(cancelled
        .results
        .iter()
        .all(|r| r.status == Status::Skipped));
}
