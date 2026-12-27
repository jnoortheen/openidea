use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct I18nCatalog {
    locale: String,
    locales_dir: Option<PathBuf>,
    english: HashMap<String, String>,
    active: HashMap<String, String>,
}

impl I18nCatalog {
    pub fn new() -> Self {
        let locales_dir = discover_locales_dir();
        let english = locales_dir.as_deref().and_then(|d| load_locale_file(d, "en")).unwrap_or_default();
        Self { locale: "en".to_owned(), locales_dir, english, active: HashMap::new() }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn set_locale(&mut self, locale: &str) -> bool {
        if locale == "en" {
            self.locale = "en".to_owned();
            self.active.clear();
            return true;
        }
        if let Some(dir) = self.locales_dir.as_deref()
            && let Some(map) = load_locale_file(dir, locale)
        {
            self.locale = locale.to_owned();
            self.active = map;
            return true;
        }
        false
    }

    pub fn translate(&self, key: &str, params: Option<&HashMap<String, String>>) -> String {
        let raw = self.active.get(key).or_else(|| self.english.get(key)).map(String::as_str).unwrap_or(key);

        let Some(params) = params else {
            return raw.to_owned();
        };
        if params.is_empty() || !raw.contains('{') {
            return raw.to_owned();
        }
        let mut out = raw.to_owned();
        for (k, v) in params {
            let needle = format!("{{{k}}}");
            if out.contains(&needle) {
                out = out.replace(&needle, v);
            }
        }
        out
    }
}

fn discover_locales_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("../Resources/locales");
        if bundled.is_dir() {
            return Some(bundled);
        }
    }
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/platform/locales/text");
    if manifest_dir.is_dir() {
        return Some(manifest_dir);
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cand = cwd.join("src/platform/locales/text");
        if cand.is_dir() {
            return Some(cand);
        }
    }
    None
}

fn load_locale_file(dir: &Path, locale: &str) -> Option<HashMap<String, String>> {
    let path = dir.join(format!("{locale}.json"));
    let src = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&src).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_en_and_zh_catalogs_with_interpolation() {
        let mut i18n = I18nCatalog::new();
        let mut params = HashMap::new();
        params.insert("time".into(), "2m ago".into());
        assert_eq!(i18n.translate("Last update: {time}", Some(&params)), "Last update: 2m ago");

        assert!(i18n.set_locale("zh"));
        let zh = i18n.translate("Copy Session ID", None);
        assert!(!zh.is_empty());
        // Missing key falls back to English/key cleanly.
        assert_eq!(i18n.translate("Nonexistent Key 123", None), "Nonexistent Key 123");
    }
}
