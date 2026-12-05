//! Source-locale loading for `t!`. Mirrors `laravel_rust_lang`'s catalog flattening and
//! `format::placeholders`; `tests-shared/rules.json` keeps both crates in agreement.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const PLURAL_CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

#[derive(Debug, PartialEq)]
pub(crate) enum Entry {
    Text(String),
    Plural(Vec<String>),
}

impl Entry {
    /// Placeholder names across every form of the entry.
    pub(crate) fn placeholders(&self) -> BTreeSet<String> {
        match self {
            Self::Text(text) => placeholders(text),
            Self::Plural(forms) => forms.iter().flat_map(|form| placeholders(form)).collect(),
        }
    }
}

/// The calling crate's source-locale translations.
pub(crate) struct Source {
    pub locale: String,
    pub dir: PathBuf,
    pub entries: BTreeMap<String, Entry>,
    pub files: Vec<PathBuf>,
}

/// Reads `[package.metadata.lang]` from `manifest_dir/Cargo.toml` and loads
/// `{lang_dir}/{source_locale}.json` plus `{lang_dir}/{source_locale}/**/*.json`.
pub(crate) fn load(manifest_dir: &Path) -> Result<Source, String> {
    let manifest_path = manifest_dir.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read `{}`: {error}", manifest_path.display()))?;
    let manifest: toml::Table =
        toml::from_str(&manifest).map_err(|error| format!("cannot parse `{}`: {error}", manifest_path.display()))?;
    let metadata = manifest
        .get("package")
        .and_then(|package| package.get("metadata"))
        .and_then(|metadata| metadata.get("lang"));
    let setting = |name: &str, default: &str| {
        metadata
            .and_then(|lang| lang.get(name))
            .and_then(toml::Value::as_str)
            .unwrap_or(default)
            .to_owned()
    };
    let locale = setting("source_locale", "en");
    let dir = manifest_dir.join(setting("lang_dir", "lang"));

    let mut source = Source {
        locale,
        dir,
        entries: BTreeMap::new(),
        files: Vec::new(),
    };
    let flat = source.dir.join(format!("{}.json", source.locale));
    if flat.is_file() {
        source.add(&flat, "")?;
    }
    let nested = source.dir.join(&source.locale);
    if nested.is_dir() {
        let mut files = Vec::new();
        collect(&nested, &mut files).map_err(|error| format!("cannot read `{}`: {error}", nested.display()))?;
        files.sort();
        for file in files {
            let relative = file.strip_prefix(&nested).unwrap_or(&file).with_extension("");
            let prefix: Vec<_> = relative.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            source.add(&file, &format!("{}.", prefix.join(".")))?;
        }
    }
    Ok(source)
}

impl Source {
    fn add(&mut self, path: &Path, prefix: &str) -> Result<(), String> {
        let contents =
            fs::read_to_string(path).map_err(|error| format!("cannot read `{}`: {error}", path.display()))?;
        add_contents(&contents, prefix, &mut self.entries).map_err(|error| format!("{}: {error}", path.display()))?;
        self.files.push(path.to_owned());
        Ok(())
    }
}

fn add_contents(contents: &str, prefix: &str, entries: &mut BTreeMap<String, Entry>) -> Result<(), String> {
    let value: Value =
        serde_json::from_str(contents).map_err(|error| format!("invalid JSON at line {}: {error}", error.line()))?;
    let Value::Object(map) = value else {
        return Err("expected a JSON object".into());
    };
    for (key, value) in map {
        flatten(&format!("{prefix}{key}"), value, entries)?;
    }
    Ok(())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "json") {
            files.push(path);
        }
    }
    Ok(())
}

fn flatten(key: &str, value: Value, out: &mut BTreeMap<String, Entry>) -> Result<(), String> {
    match value {
        Value::String(text) => {
            out.insert(key.to_owned(), Entry::Text(text));
        }
        Value::Object(map) if is_plural(&map) => {
            let forms = map
                .into_values()
                .filter_map(|text| text.as_str().map(str::to_owned))
                .collect();
            out.insert(key.to_owned(), Entry::Plural(forms));
        }
        Value::Object(map) => {
            for (child, value) in map {
                flatten(&format!("{key}.{child}"), value, out)?;
            }
        }
        _ => return Err(format!("`{key}` must be a string or an object")),
    }
    Ok(())
}

fn is_plural(map: &serde_json::Map<String, Value>) -> bool {
    !map.is_empty()
        && map
            .iter()
            .all(|(category, value)| PLURAL_CATEGORIES.contains(&category.as_str()) && value.is_string())
}

/// Lower-cased names of every `:[A-Za-z_]+` token in `text`.
pub(crate) fn placeholders(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(':') {
        rest = &rest[at + 1..];
        let len = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphabetic() || *b == b'_')
            .count();
        if len > 0 {
            names.insert(rest[..len].to_ascii_lowercase());
            rest = &rest[len..];
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHARED_RULES: &str = include_str!("../tests-shared/rules.json");

    fn rules() -> Value {
        serde_json::from_str(SHARED_RULES).unwrap()
    }

    #[test]
    fn placeholders_match_the_shared_rules() {
        for case in rules()["placeholders"].as_array().unwrap() {
            let text = case[0].as_str().unwrap();
            let expected: Vec<&str> = case[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_str().unwrap())
                .collect();
            let found: Vec<String> = placeholders(text).into_iter().collect();
            assert_eq!(found, expected, "{text:?}");
        }
    }

    #[test]
    fn flattening_matches_the_shared_rules() {
        let dir = std::env::temp_dir().join(format!("laravel-rust-lang-macros-{}", std::process::id()));
        for case in rules()["flatten"].as_array().unwrap() {
            let _ = fs::remove_dir_all(&dir);
            let path = dir.join("lang").join(case["path"].as_str().unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, case["contents"].to_string()).unwrap();
            fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();

            let source = load(&dir).unwrap();
            let expected = case["expected"].as_object().unwrap();
            assert_eq!(source.entries.len(), expected.len(), "{path:?}");
            for (key, kind) in expected {
                let found = match source.entries.get(key) {
                    Some(Entry::Text(_)) => "text",
                    Some(Entry::Plural(_)) => "plural",
                    None => "missing",
                };
                assert_eq!(found, kind, "{path:?}: {key}");
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn metadata_overrides_locale_and_dir() {
        let dir = std::env::temp_dir().join(format!("laravel-rust-lang-macros-meta-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("i18n/et")).unwrap();
        fs::write(dir.join("i18n/et/m.json"), r#"{"a":"b"}"#).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"x\"\n[package.metadata.lang]\nsource_locale = \"et\"\nlang_dir = \"i18n\"\n",
        )
        .unwrap();

        let source = load(&dir).unwrap();
        assert_eq!(source.locale, "et");
        assert_eq!(source.entries.get("m.a"), Some(&Entry::Text("b".into())));
        assert_eq!(source.files, [dir.join("i18n/et/m.json")]);
        let _ = fs::remove_dir_all(&dir);
    }
}
