use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;

use crate::models::User;

/// Locales users can pick. `ar` is a right-to-left pseudo-locale for layout checks.
pub const LOCALES: &[Locale] = &[
    Locale {
        code: "en",
        label: "English",
        dir: "ltr",
        machine_translated: false,
    },
    Locale {
        code: "es",
        label: "Español",
        dir: "ltr",
        machine_translated: true,
    },
    Locale {
        code: "ar",
        label: "العربية (pseudo-locale)",
        dir: "rtl",
        machine_translated: true,
    },
];

pub const DEFAULT: &str = "en";

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Locale {
    pub code: &'static str,
    pub label: &'static str,
    pub dir: &'static str,
    pub machine_translated: bool,
}

pub fn is_supported(code: &str) -> bool {
    LOCALES.iter().any(|locale| locale.code == code)
}

pub fn direction(code: &str) -> &'static str {
    LOCALES
        .iter()
        .find(|locale| locale.code == code)
        .map_or("ltr", |locale| locale.dir)
}

/// The user's own choice, if supported; organisation defaults are applied by [`resolve`].
pub fn locale_of(user: &User) -> String {
    user.locale
        .as_deref()
        .filter(|code| is_supported(code))
        .unwrap_or(DEFAULT)
        .to_owned()
}

/// The user's language, else their first organisation's default, else English.
pub async fn resolve(user: &User) -> laravel::Result<String> {
    if let Some(code) = user.locale.as_deref().filter(|code| is_supported(code)) {
        return Ok(code.to_owned());
    }

    let user_id = user.id;
    let organization_default = laravel::db::query!(
        "SELECT o.default_locale FROM organization_memberships m
           JOIN organizations o ON o.id = m.organization_id
          WHERE m.user_id = {user_id} AND o.default_locale IS NOT NULL
          ORDER BY m.created_at, m.id LIMIT 1"
    )
    .scalar::<String>()
    .await?;

    Ok(organization_default
        .filter(|code| is_supported(code))
        .unwrap_or_else(|| DEFAULT.to_owned()))
}

/// The best supported language from a browser's `Accept-Language` header, for guests.
pub fn from_accept_language(header: Option<&str>) -> String {
    header
        .unwrap_or_default()
        .split(',')
        .filter_map(|part| part.split(';').next())
        .map(|tag| tag.trim().split('-').next().unwrap_or_default().to_ascii_lowercase())
        .find(|code| code != "ar" && is_supported(code))
        .unwrap_or_else(|| DEFAULT.to_owned())
}

/// Translates a dotted catalog key, falling back to English, then to the key itself.
/// `{name}` placeholders are replaced from `replacements`.
pub fn t(locale: &str, key: &str, replacements: &[(&str, &str)]) -> String {
    let catalogs = catalogs();
    let text = catalogs
        .get(locale)
        .and_then(|catalog| catalog.get(key))
        .or_else(|| catalogs.get(DEFAULT).and_then(|catalog| catalog.get(key)))
        .cloned()
        .unwrap_or_else(|| key.to_owned());

    let filled = replacements
        .iter()
        .fold(text, |text, (name, value)| text.replace(&format!("{{{name}}}"), value));

    if locale == "ar" {
        format!("\u{200F}[{filled}]\u{200F}")
    } else {
        filled
    }
}

fn catalogs() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static CATALOGS: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();

    CATALOGS.get_or_init(|| {
        [
            ("en", include_str!("../../resources/js/i18n/en.json")),
            ("es", include_str!("../../resources/js/i18n/es.json")),
        ]
        .into_iter()
        .map(|(code, json)| (code, flatten(&serde_json::from_str(json).unwrap_or_default())))
        .collect()
    })
}

fn flatten(value: &serde_json::Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    walk(value, String::new(), &mut out);
    out
}

fn walk(value: &serde_json::Value, prefix: String, out: &mut HashMap<String, String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                walk(child, path, out);
            }
        }
        serde_json::Value::String(text) => {
            out.insert(prefix, text.clone());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_falls_back_to_english_and_fills_placeholders() {
        assert_eq!(t("es", "mail.greeting", &[("name", "Ana")]), "Hola, Ana:");
        assert_eq!(t("xx", "mail.greeting", &[("name", "Ana")]), "Hi Ana,");
        assert_eq!(t("en", "missing.key", &[]), "missing.key");
    }

    #[test]
    fn every_spanish_key_exists_in_english() {
        let catalogs = catalogs();
        let english = &catalogs["en"];
        for key in catalogs["es"].keys().filter(|key| !key.starts_with("_meta.")) {
            assert!(english.contains_key(key), "es has a key missing from en: {key}");
        }
    }
}
