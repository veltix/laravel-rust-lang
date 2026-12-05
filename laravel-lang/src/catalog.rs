use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

use serde_json::Value;

use crate::format::Entry;

const PLURAL_CATEGORIES: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// Language files embedded with `lang_files!`: relative path to contents.
#[derive(Debug, Clone, Copy)]
pub struct LangFiles(pub &'static [(&'static str, &'static str)]);

static APP_FILES: OnceLock<LangFiles> = OnceLock::new();
static NAMESPACES: Mutex<Vec<(&'static str, LangFiles)>> = Mutex::new(Vec::new());
static CATALOG: OnceLock<Catalog> = OnceLock::new();

/// Registers a package's language files under `namespace` (`namespace::file.key`).
/// Call from a provider's `register`; repeated calls for a namespace are ignored.
/// The catalog is built once, on first use or boot, so namespaces added after
/// that are ignored.
pub fn add_namespace(namespace: &'static str, files: LangFiles) {
    let mut namespaces = NAMESPACES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if !namespaces.iter().any(|(existing, _)| *existing == namespace) {
        namespaces.push((namespace, files));
    }
}

/// The packages' language files registered so far, by namespace.
pub(crate) fn namespaces() -> Vec<(&'static str, LangFiles)> {
    NAMESPACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

pub(crate) fn set_app_files(files: LangFiles) {
    let _ = APP_FILES.set(files);
}

fn assemble() -> Result<Catalog, String> {
    let app = APP_FILES.get().copied().unwrap_or(LangFiles(&[]));
    let namespaces = namespaces();
    let namespaces: Vec<(&str, &LangFiles)> = namespaces.iter().map(|(ns, files)| (*ns, files)).collect();
    Catalog::from_files(&app, &namespaces)
}

/// Builds the process-wide catalog, reporting invalid files. Called from `boot`.
pub(crate) fn validate() -> Result<(), String> {
    let catalog = assemble()?;
    let _ = CATALOG.set(catalog);
    Ok(())
}

pub(crate) fn catalog() -> &'static Catalog {
    // Before the provider registers there is nothing to load, and caching that would hide the files later.
    static EMPTY: LazyLock<Catalog> = LazyLock::new(Catalog::default);
    if APP_FILES.get().is_none() {
        return CATALOG.get().unwrap_or(&EMPTY);
    }
    CATALOG.get_or_init(|| assemble().unwrap_or_default())
}

/// Finds `key` in `locale`, then in the configured fallback locale, and
/// returns the entry with the locale it came from. Outside the application, or
/// without `LangServiceProvider`, only `locale` is tried. Never panics.
#[doc(hidden)]
#[must_use]
pub fn resolve(key: &str, locale: &str) -> Option<(&'static Entry, &'static str)> {
    let catalog = catalog();
    if let Some(found) = catalog.lookup(locale, key) {
        return Some(found);
    }
    let fallback = fallback_locale()?;
    if fallback == locale {
        return None;
    }
    catalog.lookup(&fallback, key)
}

fn fallback_locale() -> Option<String> {
    crate::locale::with_config(|config| config.fallback_locale.clone())
}

#[derive(Debug, Default)]
pub(crate) struct Catalog {
    locales: HashMap<String, HashMap<String, Entry>>,
    /// Which file each key came from, per locale: `""` for the flat `{locale}.json`,
    /// `file` for `{locale}/file.json`, `ns::file` for a namespace's file.
    sources: HashMap<String, HashMap<String, String>>,
}

impl Catalog {
    /// Package namespaces load first so the app's `vendor/{ns}/{locale}/{file}.json` overrides win key by key.
    pub(crate) fn from_files(app: &LangFiles, namespaces: &[(&str, &LangFiles)]) -> Result<Self, String> {
        let mut catalog = Self::default();
        for (namespace, files) in namespaces {
            for (path, contents) in files.0 {
                catalog.add(path, contents, Some(namespace))?;
            }
        }
        for (path, contents) in app.0 {
            if let Some(rest) = path.strip_prefix("vendor/") {
                let (namespace, rest) = rest
                    .split_once('/')
                    .ok_or_else(|| format!("{path}: unexpected vendor path"))?;
                catalog.add(rest, contents, Some(namespace))?;
            } else {
                catalog.add(path, contents, None)?;
            }
        }
        Ok(catalog)
    }

    /// `locale.json` is flat; `locale/file.json` is nested under `file.`.
    fn add(&mut self, path: &str, contents: &str, namespace: Option<&str>) -> Result<(), String> {
        let parsed = parse_file(path, contents, namespace)?;
        let sources = self.sources.entry(parsed.locale.clone()).or_default();
        for key in parsed.entries.keys() {
            sources.insert(key.clone(), parsed.source.clone());
        }
        self.locales.entry(parsed.locale).or_default().extend(parsed.entries);
        Ok(())
    }

    #[cfg(feature = "inertia")]
    /// The entries of `locale` that belong on the frontend, as JSON: strings, or
    /// objects for plurals. `allow` holds source names; see [`LangConfig::frontend_files`].
    fn frontend(&self, locale: &str, allow: &[String]) -> Vec<(String, Value)> {
        let (Some(entries), Some(sources)) = (self.locales.get(locale), self.sources.get(locale)) else {
            return Vec::new();
        };
        entries
            .iter()
            .filter(|(key, _)| sources.get(*key).is_some_and(|source| frontend_allows(source, allow)))
            .map(|(key, entry)| {
                let value = match entry {
                    Entry::Text(text) => Value::String(text.clone()),
                    Entry::Plural(forms) => Value::Object(
                        forms
                            .iter()
                            .map(|(c, t)| (c.clone(), Value::String(t.clone())))
                            .collect(),
                    ),
                };
                (key.clone(), value)
            })
            .collect()
    }

    /// The entries of `locale` whose keys start with `prefix`, with the prefix removed.
    pub(crate) fn entries_under<'a>(
        &'a self,
        locale: &str,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'a str, &'a Entry)> {
        self.locales
            .get(locale)
            .into_iter()
            .flatten()
            .filter_map(move |(key, entry)| Some((key.strip_prefix(prefix)?, entry)))
    }

    /// The text entries of `locale` whose keys start with `prefix`, with the prefix removed.
    pub(crate) fn texts_under<'a>(&'a self, locale: &str, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.entries_under(locale, prefix)
            .filter_map(|(key, entry)| match entry {
                Entry::Text(text) => Some((key, text.as_str())),
                Entry::Plural(_) => None,
            })
    }

    pub(crate) fn lookup(&self, locale: &str, key: &str) -> Option<(&Entry, &str)> {
        let (locale, entries) = self.locales.get_key_value(locale)?;
        Some((entries.get(key)?, locale))
    }
}

#[cfg(feature = "inertia")]
/// `routes` and `validation` files, a namespace's included, are applied on the server and never
/// sent. Flat `{locale}.json` keys (source `""`) are listed as `json`; namespaced files as `ns::file`.
fn frontend_allows(source: &str, allow: &[String]) -> bool {
    let file = source.rsplit_once("::").map_or(source, |(_, file)| file);
    if matches!(file, "routes" | "validation") {
        return false;
    }
    let listed = |name: &str| allow.iter().any(|allowed| allowed == name);
    if source.contains("::") {
        return listed(source);
    }
    allow.is_empty() || listed(if source.is_empty() { "json" } else { source })
}

#[cfg(feature = "inertia")]
/// The messages the frontend needs for `locale`: the fallback locale's, overlaid by `locale`'s.
pub(crate) fn frontend_messages(locale: &str, fallback: &str, allow: &[String]) -> serde_json::Map<String, Value> {
    let catalog = catalog();
    let mut messages = serde_json::Map::new();
    for name in [fallback, locale] {
        messages.extend(catalog.frontend(name, allow));
    }
    messages
}

/// One language file, flattened.
pub(crate) struct ParsedFile {
    pub(crate) locale: String,
    /// `""` for the flat `{locale}.json`, `file` for `{locale}/file.json`, `ns::file` in a namespace.
    source: String,
    pub(crate) entries: HashMap<String, Entry>,
}

/// Flattens the file at `path` (relative to the language directory) into dotted keys.
pub(crate) fn parse_file(path: &str, contents: &str, namespace: Option<&str>) -> Result<ParsedFile, String> {
    let stem = path.strip_suffix(".json").unwrap_or(path);
    let (locale, file) = match stem.split_once('/') {
        Some((locale, file)) => (locale, Some(file.replace('/', "."))),
        None => (stem, None),
    };
    let source = match (namespace, &file) {
        (Some(namespace), Some(file)) => format!("{namespace}::{file}"),
        (Some(namespace), None) => format!("{namespace}::"),
        (None, Some(file)) => file.clone(),
        (None, None) => String::new(),
    };
    let prefix = match (namespace, file) {
        (Some(namespace), Some(file)) => format!("{namespace}::{file}."),
        (Some(namespace), None) => format!("{namespace}::"),
        (None, Some(file)) => format!("{file}."),
        (None, None) => String::new(),
    };

    let value: Value = serde_json::from_str(contents)
        .map_err(|error| format!("{path}: invalid JSON at line {}: {error}", error.line()))?;
    let Value::Object(map) = value else {
        return Err(format!("{path}: expected a JSON object"));
    };
    let mut entries = HashMap::new();
    for (key, value) in map {
        flatten(path, &format!("{prefix}{key}"), value, &mut entries)?;
    }
    Ok(ParsedFile {
        locale: locale.to_owned(),
        source,
        entries,
    })
}

fn flatten(path: &str, key: &str, value: Value, out: &mut HashMap<String, Entry>) -> Result<(), String> {
    match value {
        Value::String(text) => {
            out.insert(key.to_owned(), Entry::Text(text));
        }
        Value::Object(map) if is_plural(&map) => {
            let forms = map
                .into_iter()
                .map(|(category, text)| (category, text.as_str().unwrap_or_default().to_owned()))
                .collect();
            out.insert(key.to_owned(), Entry::Plural(forms));
        }
        Value::Object(map) => {
            for (child, value) in map {
                flatten(path, &format!("{key}.{child}"), value, out)?;
            }
        }
        _ => return Err(format!("{path}: `{key}` must be a string or an object")),
    }
    Ok(())
}

fn is_plural(map: &serde_json::Map<String, Value>) -> bool {
    !map.is_empty()
        && map
            .iter()
            .all(|(category, value)| PLURAL_CATEGORIES.contains(&category.as_str()) && value.is_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn files(list: &'static [(&'static str, &'static str)]) -> LangFiles {
        LangFiles(list)
    }

    #[test]
    fn invalid_json_names_file_and_line() {
        let app = files(&[("et/messages.json", "{\n  \"a\": 1,\n  oops\n}")]);
        let error = Catalog::from_files(&app, &[]).unwrap_err();
        assert!(error.contains("et/messages.json"), "{error}");
        assert!(error.contains("line 3"), "{error}");
    }

    #[test]
    fn invalid_json_in_a_namespace_fails() {
        let package = files(&[("en/cart.json", "{")]);
        let error = Catalog::from_files(&files(&[]), &[("shop", &package)]).unwrap_err();
        assert!(error.contains("en/cart.json"), "{error}");
    }

    #[test]
    fn plural_objects_stay_entries_and_other_objects_nest() {
        let app = files(&[("en/m.json", r#"{"n":{"one":"a","other":"b"},"x":{"one":{"y":"z"}}}"#)]);
        let catalog = Catalog::from_files(&app, &[]).unwrap();
        assert!(matches!(catalog.lookup("en", "m.n"), Some((Entry::Plural(_), "en"))));
        assert_eq!(
            catalog.lookup("en", "m.x.one.y").map(|(e, _)| e),
            Some(&Entry::Text("z".into()))
        );
    }

    #[test]
    fn flattening_matches_the_shared_rules() {
        let rules: Value = serde_json::from_str(crate::SHARED_RULES).unwrap();
        for case in rules["flatten"].as_array().unwrap() {
            let path: &'static str = case["path"].as_str().unwrap().to_owned().leak();
            let contents: &'static str = case["contents"].to_string().leak();
            let list: &'static [(&str, &str)] = vec![(path, contents)].leak();
            let catalog = Catalog::from_files(&files(list), &[]).unwrap();
            let entries = &catalog.locales["en"];
            let expected = case["expected"].as_object().unwrap();
            assert_eq!(entries.len(), expected.len(), "{path}");
            for (key, kind) in expected {
                let found = match entries.get(key) {
                    Some(Entry::Text(_)) => "text",
                    Some(Entry::Plural(_)) => "plural",
                    None => "missing",
                };
                assert_eq!(found, kind, "{path}: {key}");
            }
        }
    }

    #[test]
    fn overrides_replace_only_their_keys() {
        let package = files(&[("et/cart.json", r#"{"a":"pkg a","b":"pkg b"}"#)]);
        let app = files(&[("vendor/shop/et/cart.json", r#"{"a":"app a"}"#)]);
        let catalog = Catalog::from_files(&app, &[("shop", &package)]).unwrap();
        assert_eq!(
            catalog.lookup("et", "shop::cart.a").map(|(e, _)| e),
            Some(&Entry::Text("app a".into()))
        );
        assert_eq!(
            catalog.lookup("et", "shop::cart.b").map(|(e, _)| e),
            Some(&Entry::Text("pkg b".into()))
        );
    }
}
