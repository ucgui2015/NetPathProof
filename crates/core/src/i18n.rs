//! Message catalogs and locale negotiation.
//!
//! The catalogs are the files in `i18n/locales`, embedded at compile time. The client UI reads the same
//! files, so a translation is written once. Rules are in `docs/i18n.md`.

use std::collections::HashMap;
use std::sync::OnceLock;

macro_rules! locale_file {
    ($code:literal) => {
        (
            $code,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../i18n/locales/",
                $code,
                ".json"
            )),
        )
    };
}

/// Keep in step with `i18n/locales.json`. A test checks this.
const EMBEDDED: &[(&str, &str)] = &[
    locale_file!("en"),
    locale_file!("zh-Hans"),
    locale_file!("zh-Hant"),
    locale_file!("ja"),
    locale_file!("ru"),
    locale_file!("fa"),
    locale_file!("ar"),
    locale_file!("tr"),
];

pub const DEFAULT_LOCALE: &str = "en";
const RTL_LOCALES: &[&str] = &["fa", "ar"];

type Messages = HashMap<String, String>;

fn catalogs() -> &'static HashMap<&'static str, Messages> {
    static CATALOGS: OnceLock<HashMap<&'static str, Messages>> = OnceLock::new();
    CATALOGS.get_or_init(|| {
        EMBEDDED
            .iter()
            .map(|(code, json)| {
                // The files are checked in CI, so a parse failure here is a build defect, not a runtime condition.
                let messages: Messages = serde_json::from_str(json).unwrap_or_default();
                (*code, messages)
            })
            .collect()
    })
}

pub fn supported() -> Vec<&'static str> {
    EMBEDDED.iter().map(|(code, _)| *code).collect()
}

pub fn is_rtl(locale: &str) -> bool {
    RTL_LOCALES.contains(&locale)
}

/// Maps preferred language tags to a supported locale. Mirrors `negotiate` in the client UI.
pub fn negotiate(preferred: &[&str]) -> &'static str {
    for &raw in preferred {
        // Accept POSIX forms such as "zh_CN.UTF-8" as well as BCP 47 tags.
        let tag = raw.split('.').next().unwrap_or(raw).to_ascii_lowercase();
        let parts: Vec<&str> = tag.split(['-', '_']).collect();
        let lang = parts.first().copied().unwrap_or("");
        if lang == "zh" {
            let traditional = parts.contains(&"hant")
                || (!parts.contains(&"hans")
                    && ["tw", "hk", "mo"].iter().any(|r| parts.contains(r)));
            return if traditional { "zh-Hant" } else { "zh-Hans" };
        }
        let normalized = parts.join("-");
        if let Some((code, _)) = EMBEDDED
            .iter()
            .find(|(code, _)| code.to_ascii_lowercase() == normalized)
        {
            return code;
        }
        if let Some((code, _)) = EMBEDDED
            .iter()
            .find(|(code, _)| code.to_ascii_lowercase() == lang)
        {
            return code;
        }
    }
    DEFAULT_LOCALE
}

/// Messages for one locale, with English as the fallback.
#[derive(Clone, Copy)]
pub struct Catalog {
    locale: &'static str,
}

pub fn catalog(locale: &str) -> Catalog {
    Catalog {
        locale: negotiate(&[locale]),
    }
}

impl Catalog {
    pub fn locale(&self) -> &'static str {
        self.locale
    }

    fn lookup(&self, key: &str) -> Option<&'static str> {
        let all = catalogs();
        all.get(self.locale)
            .and_then(|m| m.get(key))
            .or_else(|| all.get(DEFAULT_LOCALE).and_then(|m| m.get(key)))
            .map(String::as_str)
    }

    /// The message for a key. Falls back to English, then to the key itself.
    pub fn t(&self, key: &str) -> String {
        self.lookup(key).unwrap_or(key).to_string()
    }

    /// Like `t`, replacing `{name}` placeholders.
    pub fn format(&self, key: &str, params: &[(&str, &str)]) -> String {
        let mut message = self.t(key);
        for (name, value) in params {
            message = message.replace(&format!("{{{}}}", name), value);
        }
        message
    }

    /// The message for an error code. Unknown codes get the generic message.
    pub fn error(&self, code: &str) -> String {
        self.lookup(&format!("error.{}", code))
            .map(str::to_string)
            .unwrap_or_else(|| self.t("error.unknown"))
    }

    /// The name of a task kind. Kinds this build does not know get a generic name.
    pub fn task_name(&self, kind: &str) -> String {
        self.lookup(&format!("task.{}", kind))
            .map(str::to_string)
            .unwrap_or_else(|| self.t("task.unknown"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::codes;

    #[test]
    fn negotiation() {
        assert_eq!(negotiate(&["zh-TW"]), "zh-Hant");
        assert_eq!(negotiate(&["zh-Hant-HK"]), "zh-Hant");
        assert_eq!(negotiate(&["zh-HK"]), "zh-Hant");
        assert_eq!(negotiate(&["zh-Hans-HK"]), "zh-Hans");
        assert_eq!(negotiate(&["zh-CN"]), "zh-Hans");
        assert_eq!(negotiate(&["zh"]), "zh-Hans");
        assert_eq!(negotiate(&["zh_CN.UTF-8"]), "zh-Hans");
        assert_eq!(negotiate(&["ru-KZ"]), "ru");
        assert_eq!(negotiate(&["fa_IR"]), "fa");
        assert_eq!(negotiate(&["pt-BR", "tr-TR"]), "tr");
        assert_eq!(negotiate(&["pt-BR"]), "en");
        assert_eq!(negotiate(&[]), "en");
        assert!(is_rtl("ar") && is_rtl("fa") && !is_rtl("ru"));
    }

    #[test]
    fn embedded_list_matches_the_index_file() {
        let index: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../i18n/locales.json"
        )))
        .unwrap();
        let listed: Vec<(String, bool)> = index["locales"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["code"].as_str().unwrap().to_string(), l["dir"] == "rtl"))
            .collect();
        let embedded: Vec<(String, bool)> = supported()
            .iter()
            .map(|c| (c.to_string(), is_rtl(c)))
            .collect();
        assert_eq!(listed, embedded);
        assert_eq!(index["default"], DEFAULT_LOCALE);
    }

    #[test]
    fn every_locale_has_every_key() {
        let all = catalogs();
        let base = &all[DEFAULT_LOCALE];
        assert!(base.len() > 50);
        for code in supported() {
            let messages = &all[code];
            for key in base.keys() {
                assert!(
                    messages
                        .get(key)
                        .map(|m| !m.trim().is_empty())
                        .unwrap_or(false),
                    "{} lacks {}",
                    code,
                    key
                );
            }
            assert_eq!(messages.len(), base.len(), "{} has extra keys", code);
        }
    }

    #[test]
    fn lookups() {
        let zh = catalog("zh-CN");
        assert_eq!(zh.locale(), "zh-Hans");
        assert_eq!(zh.t("status.ok"), "正常");
        assert_eq!(
            zh.format("run.step", &[("current", "2"), ("total", "5")]),
            "第 2 步，共 5 步"
        );
        assert_eq!(zh.error(codes::TCP_TIMEOUT), "连接超时。");
        assert_eq!(zh.error("something.new"), zh.t("error.unknown"));
        assert_eq!(zh.task_name("dns"), "域名解析");
        assert_eq!(zh.task_name("from_the_future"), zh.t("task.unknown"));
        assert_eq!(zh.t("no.such.key"), "no.such.key");
    }

    #[test]
    fn every_error_code_has_a_message() {
        let en = catalog("en");
        for code in [
            codes::CODE_INVALID_FORMAT,
            codes::CODE_DECRYPT_FAILED,
            codes::CODE_UNKNOWN_KEY,
            codes::CODE_BAD_SIGNATURE,
            codes::CODE_EXPIRED,
            codes::CODE_NOT_FOUND,
            codes::CODE_ALREADY_USED,
            codes::CODE_PLATFORM_UNAVAILABLE,
            codes::CONFIG_INVALID,
            codes::POLICY_FORBIDDEN_TARGET,
            codes::TASK_UNKNOWN_KIND,
            codes::TASK_NOT_IMPLEMENTED,
            codes::TASK_UNSUPPORTED_PLATFORM,
            codes::TASK_CANCELLED,
            codes::DNS_NO_RECORDS,
            codes::DNS_FAILED,
            codes::TCP_TIMEOUT,
            codes::TCP_REFUSED,
            codes::TCP_UNREACHABLE,
            codes::TCP_FAILED,
        ] {
            assert!(
                en.lookup(&format!("error.{}", code)).is_some(),
                "no message for {}",
                code
            );
        }
    }
}
