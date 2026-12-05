use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

use crate::catalog::{Catalog, LangFiles};
use crate::format::{Entry, format};

/// Key prefixes searched in order: the app's `lang/{locale}/validation.json` first, then the
/// package's own.
const SOURCES: [&str; 2] = ["validation.", "laravel_rust_lang::validation."];
const ATTRIBUTES: [&str; 2] = ["validation.attributes.", "laravel_rust_lang::validation.attributes."];
const PACKAGE: &str = "laravel_rust_lang::validation.";
const ENGLISH: &str = include_str!("../../lang/en/validation.json");

/// The validation wording of one locale: rule templates, field labels and the summary sentence.
/// Looks only in that locale; there is no fallback.
pub(crate) struct Templates<'a> {
    catalog: &'a Catalog,
    locale: String,
    /// `attributes` keys containing `*`, most specific first.
    wildcards: Vec<(&'a str, &'a str)>,
}

impl Templates<'static> {
    pub(crate) fn for_locale(locale: &str) -> Self {
        Self::new(crate::catalog::catalog(), locale)
    }
}

impl<'a> Templates<'a> {
    pub(crate) fn new(catalog: &'a Catalog, locale: &str) -> Self {
        let mut wildcards: Vec<(&str, &str)> = Vec::new();
        for prefix in ATTRIBUTES {
            for (pattern, label) in catalog.texts_under(locale, prefix) {
                if pattern.contains('*') && !wildcards.iter().any(|(seen, _)| *seen == pattern) {
                    wildcards.push((pattern, label));
                }
            }
        }
        wildcards
            .sort_by_key(|(pattern, _)| (pattern.matches('*').count(), std::cmp::Reverse(pattern.len()), *pattern));
        Self {
            catalog,
            locale: locale.to_owned(),
            wildcards,
        }
    }

    /// The template for `rule`, such as `required`.
    pub(crate) fn template(&self, rule: &str) -> Option<&'a str> {
        if rule.contains('.') {
            return None;
        }
        self.text(rule)
    }

    /// The label for the field at `field`, such as `items.3.name`: an exact `attributes` key, or
    /// else the most specific pattern whose `*` segments each stand for one path segment.
    pub(crate) fn attribute(&self, field: &str) -> Option<&'a str> {
        self.text(&format!("attributes.{field}")).or_else(|| {
            self.wildcards
                .iter()
                .find(|(pattern, _)| matches_path(pattern, field))
                .map(|(_, label)| *label)
        })
    }

    /// `message` followed by the locale's "(and :count more errors)" for `count` more errors.
    pub(crate) fn summary(&self, message: &str, count: usize) -> Option<String> {
        let entry = SOURCES
            .iter()
            .find_map(|source| self.entry(&format!("{source}summary")))?;
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        let text = format(entry, &self.locale, &[("message", message.to_owned())], Some(count));
        (!text.is_empty()).then_some(text)
    }

    /// The `attributes` keys without wildcards, such as `starts_on`.
    pub(crate) fn attribute_keys(&self) -> impl Iterator<Item = &'a str> {
        ATTRIBUTES.into_iter().flat_map(|prefix| {
            self.catalog
                .texts_under(&self.locale, prefix)
                .map(|(key, _)| key)
                .filter(|key| !key.contains('*'))
        })
    }

    /// Whether the locale words validation messages exactly as the framework does: the app has no
    /// `validation.*` keys for it, and its package entries, vendor overrides included, are the
    /// package's own English.
    pub(crate) fn is_framework_wording(&self) -> bool {
        static FRAMEWORK: LazyLock<Catalog> = LazyLock::new(|| {
            let files = LangFiles(&[("en/validation.json", ENGLISH)]);
            Catalog::from_files(&LangFiles(&[]), &[("laravel_rust_lang", &files)]).unwrap_or_default()
        });
        let entries = |catalog: &'a Catalog, locale: &str| -> HashMap<&'a str, &'a Entry> {
            catalog.entries_under(locale, PACKAGE).collect()
        };

        self.catalog.entries_under(&self.locale, "validation.").next().is_none()
            && entries(self.catalog, &self.locale) == entries(&FRAMEWORK, "en")
    }

    fn text(&self, key: &str) -> Option<&'a str> {
        SOURCES
            .iter()
            .find_map(|source| match self.entry(&format!("{source}{key}"))? {
                Entry::Text(text) => Some(text.as_str()),
                Entry::Plural(_) => None,
            })
    }

    fn entry(&self, key: &str) -> Option<&'a Entry> {
        self.catalog.lookup(&self.locale, key).map(|(entry, _)| entry)
    }
}

fn matches_path(pattern: &str, field: &str) -> bool {
    let mut fields = field.split('.');
    let matched = pattern.split('.').all(|part| {
        fields
            .next()
            .is_some_and(|segment| !segment.is_empty() && (part == "*" || part == segment))
    });
    matched && fields.next().is_none()
}

/// The framework's English templates, by rule, from the package's `en/validation.json`.
pub(crate) fn english_templates() -> &'static [(&'static str, &'static str)] {
    static TEMPLATES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
        let Ok(Value::Object(map)) = serde_json::from_str(ENGLISH) else {
            return Vec::new();
        };
        map.into_iter()
            .filter_map(|(rule, template)| match template {
                Value::String(template) => Some((&*rule.leak(), &*template.leak())),
                _ => None,
            })
            .collect()
    });
    &TEMPLATES
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::catalog::LangFiles;
    use crate::format::placeholders;

    const EN: &str = include_str!("../../lang/en/validation.json");
    const ET: &str = include_str!("../../lang/et/validation.json");

    fn object(json: &str) -> serde_json::Map<String, Value> {
        match serde_json::from_str(json).unwrap() {
            Value::Object(map) => map,
            _ => panic!("expected an object"),
        }
    }

    fn catalog(
        app: &'static [(&'static str, &'static str)],
        package: &'static [(&'static str, &'static str)],
    ) -> Catalog {
        Catalog::from_files(&LangFiles(app), &[("laravel_rust_lang", &LangFiles(package))]).unwrap()
    }

    #[test]
    fn estonian_covers_every_rule() {
        let estonian = object(ET);
        for (rule, english) in object(EN) {
            let Some(translated) = estonian.get(&rule) else {
                panic!("et/validation.json is missing `{rule}`");
            };
            if let (Some(english), Some(translated)) = (english.as_str(), translated.as_str()) {
                assert_eq!(placeholders(english), placeholders(translated), "`{rule}` placeholders");
            }
        }
        let summary = &estonian["summary"];
        assert!(summary["one"].is_string() && summary["other"].is_string(), "{summary}");
    }

    #[test]
    fn english_templates_list_rules_only() {
        let templates = english_templates();
        assert!(templates.contains(&("required", "The :attribute field is required.")));
        assert!(templates.contains(&("invalid", "The :attribute field is invalid.")));
        assert!(
            templates
                .iter()
                .all(|(rule, _)| !matches!(*rule, "attributes" | "summary"))
        );
    }

    #[test]
    fn app_override_wins_per_rule() {
        let catalog = catalog(
            &[("et/validation.json", r#"{"required":"Täida :attribute."}"#)],
            &[(
                "et/validation.json",
                r#"{"required":"Väli :attribute on kohustuslik.","email":"Vigane :attribute."}"#,
            )],
        );
        let templates = Templates::new(&catalog, "et");
        assert_eq!(templates.template("required"), Some("Täida :attribute."));
        assert_eq!(templates.template("email"), Some("Vigane :attribute."));
        assert_eq!(templates.template("url"), None);
        assert_eq!(Templates::new(&catalog, "fi").template("required"), None);
    }

    #[test]
    fn attribute_wildcard_matches_list_items() {
        let catalog = catalog(
            &[(
                "et/validation.json",
                r#"{"attributes":{"items.*.name":"toote nimi","items.0.name":"esimese toote nimi","*.*.name":"nimi"}}"#,
            )],
            &[(
                "et/validation.json",
                r#"{"attributes":{"email":"e-posti aadress","items.*.*":"toote väli","items.*.name":"paketi nimi"}}"#,
            )],
        );
        let templates = Templates::new(&catalog, "et");
        assert_eq!(templates.attribute("items.3.name"), Some("toote nimi"));
        assert_eq!(templates.attribute("items.0.name"), Some("esimese toote nimi"));
        assert_eq!(templates.attribute("items.3.price"), Some("toote väli"));
        assert_eq!(templates.attribute("orders.3.name"), Some("nimi"));
        assert_eq!(templates.attribute("email"), Some("e-posti aadress"));
        assert_eq!(templates.attribute("items.3"), None);
        assert_eq!(templates.attribute("items.3.name.first"), None);
    }

    #[test]
    fn framework_wording_is_the_package_english_without_overrides() {
        let package: &'static [(&str, &str)] = &[("en/validation.json", EN), ("et/validation.json", ET)];
        let wording = |app: &'static [(&'static str, &'static str)], locale| {
            Templates::new(&catalog(app, package), locale).is_framework_wording()
        };
        assert!(wording(&[], "en"));
        assert!(!wording(&[], "et"));
        assert!(!wording(&[], "fi"));
        assert!(!wording(
            &[("en/validation.json", r#"{"required":"Fill in :attribute."}"#)],
            "en"
        ));
        assert!(!wording(
            &[("en/validation.json", r#"{"attributes":{"email":"email address"}}"#)],
            "en"
        ));
        assert!(!wording(
            &[("en.json", r#"{"validation.custom.taken":"Taken."}"#)],
            "en"
        ));
        assert!(!wording(
            &[(
                "vendor/laravel_rust_lang/en/validation.json",
                r#"{"required":"Fill in :attribute."}"#
            )],
            "en"
        ));
        assert!(wording(&[("en/messages.json", r#"{"hello":"Hello"}"#)], "en"));
    }

    #[test]
    fn summary_picks_the_plural_form_without_rescanning_the_message() {
        let catalog = catalog(
            &[],
            &[(
                "et/validation.json",
                r#"{"summary":{"one":":message (ja veel :count viga)","other":":message (ja veel :count viga)"}}"#,
            )],
        );
        let templates = Templates::new(&catalog, "et");
        assert_eq!(
            templates.summary("Väli :count on vigane.", 2).as_deref(),
            Some("Väli :count on vigane. (ja veel 2 viga)")
        );
        assert_eq!(Templates::new(&catalog, "fi").summary("x", 1), None);
    }

    #[test]
    fn package_summary_is_plural_correct() {
        let catalog = catalog(&[], &[("en/validation.json", EN), ("et/validation.json", ET)]);
        let english = Templates::new(&catalog, "en");
        assert_eq!(english.summary("A.", 1).as_deref(), Some("A. (and 1 more error)"));
        assert_eq!(english.summary("A.", 3).as_deref(), Some("A. (and 3 more errors)"));
        assert!(Templates::new(&catalog, "et").summary("A.", 1).is_some());
    }
}
