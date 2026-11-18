//! Minimal at-runtime gettext-style translation support.
//!
//! Translations are stored as `.po` files, embedded into the binary with
//! `include_str!`, and parsed once at startup. The same `.po` files are
//! shipped in `po/` so distributors can compile them into `.mo` files.

use std::collections::HashMap;
use std::env;

static DE: &str = include_str!("../po/de.po");
static FR: &str = include_str!("../po/fr.po");
static JA: &str = include_str!("../po/ja.po");
static KO: &str = include_str!("../po/ko.po");
static ZH_CN: &str = include_str!("../po/zh_CN.po");
static ZH_TW: &str = include_str!("../po/zh_TW.po");

pub struct I18n {
    messages: HashMap<String, String>,
}

impl I18n {
    /// Resolve the language to use. An explicit `--lang` value wins over
    /// `MIRYUDOT_LANG`, which wins over the usual POSIX locale variables.
    pub fn detect(explicit: Option<&str>) -> Self {
        let raw = explicit
            .map(str::to_owned)
            .or_else(|| env_value("MIRYUDOT_LANG"))
            .or_else(|| env_value("LC_ALL"))
            .or_else(|| env_value("LC_MESSAGES"))
            .or_else(|| env_value("LANG"));

        Self::for_code(normalize(raw.as_deref()))
    }

    pub fn for_code(code: &'static str) -> Self {
        let source = match code {
            "de" => DE,
            "fr" => FR,
            "ja" => JA,
            "ko" => KO,
            "zh_CN" => ZH_CN,
            "zh_TW" => ZH_TW,
            _ => "",
        };

        Self {
            messages: parse_po(source),
        }
    }

    /// Translate a message. Unknown messages are returned unchanged.
    pub fn t(&self, message: &str) -> String {
        match self.messages.get(message) {
            Some(translated) if !translated.is_empty() => translated.clone(),
            _ => message.to_string(),
        }
    }

    /// Translate a message and replace `{name}` placeholders.
    pub fn tf(&self, message: &str, args: &[(&str, &str)]) -> String {
        let mut text = self.t(message);
        for (name, value) in args {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }
}

fn env_value(name: &str) -> Option<String> {
    match env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

/// Map a POSIX locale such as `de_DE.UTF-8` or `zh_TW.Big5` to a supported code.
fn normalize(raw: Option<&str>) -> &'static str {
    let Some(raw) = raw else {
        return "en";
    };
    let lower = raw.to_ascii_lowercase();
    let base = lower.split(['.', '@']).next().unwrap_or("");

    if base.starts_with("de") {
        "de"
    } else if base.starts_with("fr") {
        "fr"
    } else if base.starts_with("ja") {
        "ja"
    } else if base.starts_with("ko") {
        "ko"
    } else if base.starts_with("zh") {
        if ["tw", "hk", "mo", "hant"].iter().any(|tag| base.contains(tag)) {
            "zh_TW"
        } else {
            "zh_CN"
        }
    } else {
        "en"
    }
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    let value = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(value);

    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn parse_po(source: &str) -> HashMap<String, String> {
    #[derive(Default)]
    struct Entry {
        msgid: String,
        msgstr: String,
        has_context: bool,
    }

    let mut map = HashMap::new();
    let mut entry = Entry::default();
    let mut in_msgstr = false;

    let flush = |entry: &mut Entry, map: &mut HashMap<String, String>| {
        if !entry.has_context && !entry.msgid.is_empty() && !entry.msgstr.is_empty() {
            map.insert(entry.msgid.clone(), entry.msgstr.clone());
        }
        *entry = Entry::default();
    };

    for raw_line in source.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            flush(&mut entry, &mut map);
            in_msgstr = false;
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgctxt ") {
            entry.has_context = true;
            let _ = unquote(rest);
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgid_plural ") {
            // Plurals are not used by miryudot; ignore the plural form.
            let _ = unquote(rest);
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgid ") {
            flush(&mut entry, &mut map);
            entry.msgid = unquote(rest);
            in_msgstr = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgstr ") {
            entry.msgstr = unquote(rest);
            in_msgstr = true;
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgstr[") {
            // Ignore indexed plural translations entirely.
            if let Some((_, value)) = rest.split_once(' ') {
                entry.msgstr = unquote(value);
            }
            in_msgstr = true;
            continue;
        }
        if line.starts_with('"') {
            let value = unquote(line);
            if in_msgstr {
                entry.msgstr.push_str(&value);
            } else {
                entry.msgid.push_str(&value);
            }
        }
    }
    flush(&mut entry, &mut map);

    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_are_loaded() {
        for code in ["de", "fr", "ja", "ko", "zh_CN", "zh_TW"] {
            let i18n = I18n::for_code(code);
            assert_ne!(
                i18n.t("Installation finished"),
                "Installation finished",
                "missing translation for {code}"
            );
        }
    }

    #[test]
    fn unknown_message_falls_back_to_english() {
        let i18n = I18n::for_code("de");
        assert_eq!(i18n.t("not translated"), "not translated");
    }

    #[test]
    fn placeholders_are_replaced() {
        let i18n = I18n::for_code("zh_CN");
        assert_eq!(
            i18n.tf("Removed {path}", &[("path", "/tmp/x")]),
            "已删除 /tmp/x"
        );
    }

    #[test]
    fn locale_names_are_normalized() {
        assert_eq!(normalize(Some("de_DE.UTF-8")), "de");
        assert_eq!(normalize(Some("fr_FR.UTF-8")), "fr");
        assert_eq!(normalize(Some("ja_JP.UTF-8")), "ja");
        assert_eq!(normalize(Some("ko_KR.UTF-8")), "ko");
        assert_eq!(normalize(Some("zh_CN.UTF-8")), "zh_CN");
        assert_eq!(normalize(Some("zh_TW.UTF-8")), "zh_TW");
        assert_eq!(normalize(Some("zh_HK.UTF-8")), "zh_TW");
        assert_eq!(normalize(Some("C")), "en");
        assert_eq!(normalize(None), "en");
    }
}
