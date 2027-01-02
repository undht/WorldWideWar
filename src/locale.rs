//! Data-driven localization catalogs with deterministic English fallback
//! and `{placeholder}` verification (independent of rendering).
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const EN_JSON: &str = include_str!("../assets/locales/en.json");
const ES_JSON: &str = include_str!("../assets/locales/es.json");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocaleCatalog {
    pub code: String,
    pub name: String,
    pub strings: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locale {
    code: String,
    name: String,
    strings: BTreeMap<String, String>,
    fallback: BTreeMap<String, String>,
}

impl Locale {
    pub fn available_builtin() -> &'static [&'static str] {
        &["en", "es"]
    }

    pub fn builtin(code: &str) -> Result<Self, String> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Self::from_json(EN_JSON),
            "es" => {
                let en = Self::from_json(EN_JSON)?;
                Self::from_json_with_fallback(ES_JSON, en)
            }
            other => Err(format!(
                "unknown built-in locale '{other}' (available: en, es)"
            )),
        }
    }

    pub fn from_json(input: &str) -> Result<Self, String> {
        let cat: LocaleCatalog = serde_json::from_str(input).map_err(|e| e.to_string())?;
        if cat.code.trim().is_empty() || cat.name.trim().is_empty() {
            return Err("locale code and name cannot be empty".into());
        }
        Ok(Self {
            code: cat.code,
            name: cat.name,
            strings: cat.strings,
            fallback: BTreeMap::new(),
        })
    }

    pub fn from_json_with_fallback(input: &str, fallback: Locale) -> Result<Self, String> {
        let cat: LocaleCatalog = serde_json::from_str(input).map_err(|e| e.to_string())?;
        if cat.code.trim().is_empty() || cat.name.trim().is_empty() {
            return Err("locale code and name cannot be empty".into());
        }
        let mut merged_fallback = fallback.fallback;
        for (k, v) in fallback.strings {
            merged_fallback.insert(k, v);
        }
        Ok(Self {
            code: cat.code,
            name: cat.name,
            strings: cat.strings,
            fallback: merged_fallback,
        })
    }

    pub fn merge_overrides(&mut self, overrides: &LocaleCatalog) {
        for (k, v) in &overrides.strings {
            self.strings.insert(k.clone(), v.clone());
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn keys(&self) -> BTreeSet<&str> {
        self.strings
            .keys()
            .chain(self.fallback.keys())
            .map(String::as_str)
            .collect()
    }

    pub fn tr<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings
            .get(key)
            .or_else(|| self.fallback.get(key))
            .map(String::as_str)
            .unwrap_or(key)
    }

    pub fn fmt(&self, key: &str, args: &[(&str, &str)]) -> String {
        let mut out = self.tr(key).to_owned();
        for &(name, val) in args {
            out = out.replace(&format!("{{{name}}}"), val);
        }
        out
    }

    /// Extract `{name}` placeholders from a localization template.
    pub fn placeholders(template: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let bytes = template.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{'
                && let Some(rel) = template[i + 1..].find('}')
            {
                let name = &template[i + 1..i + 1 + rel];
                if !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    out.insert(name.to_owned());
                    i += rel + 2;
                    continue;
                }
            }
            i += 1;
        }
        out
    }
}
