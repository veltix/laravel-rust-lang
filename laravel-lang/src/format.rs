use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules};
use serde::Deserialize;

/// A translation value: plain text, or text keyed by CLDR plural category.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Text(String),
    Plural(BTreeMap<String, String>),
}

/// Formats an entry for `locale`. `count` selects the plural form and is
/// exposed as `:count` unless `params` already supplies one.
pub fn format(entry: &Entry, locale: &str, params: &[(&str, String)], count: Option<i64>) -> String {
    let text = match entry {
        Entry::Text(text) => text,
        Entry::Plural(forms) => {
            let category = count.map_or("other", |n| plural_category(locale, n));
            match forms.get(category).or_else(|| forms.get("other")) {
                Some(text) => text,
                None => return String::new(),
            }
        }
    };

    let count_param = count.map(|n| ("count", n.to_string()));
    let mut candidates: Vec<(&str, &str)> = params
        .iter()
        .filter(|(k, _)| !k.is_empty())
        .map(|(k, v)| (*k, v.as_str()))
        .collect();
    if let Some((name, value)) = &count_param
        && !params.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
    {
        candidates.push((name, value));
    }
    candidates.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));

    replace_placeholders(text, &candidates)
}

#[allow(dead_code)] // used by later tasks
pub(crate) fn placeholders(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find(':') {
        rest = &rest[at + 1..];
        let len = token_len(rest);
        if len > 0 {
            names.insert(rest[..len].to_ascii_lowercase());
            rest = &rest[len..];
        }
    }
    names
}

/// Length of the leading `[A-Za-z_]+` run.
fn token_len(s: &str) -> usize {
    s.bytes().take_while(|b| b.is_ascii_alphabetic() || *b == b'_').count()
}

/// `candidates` must be sorted longest name first.
fn replace_placeholders(text: &str, candidates: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(':') {
        out.push_str(&rest[..=at]);
        rest = &rest[at + 1..];
        let token = &rest[..token_len(rest)];
        let hit = candidates.iter().find(|(name, _)| {
            token.len() >= name.len() && token.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes())
        });
        if let Some((name, value)) = hit {
            out.pop();
            out.push_str(&apply_casing(&token[..name.len()], value));
            rest = &rest[name.len()..];
        }
    }
    out.push_str(rest);
    out
}

fn apply_casing(written: &str, value: &str) -> String {
    let has_lower = written.bytes().any(|b| b.is_ascii_lowercase());
    let has_upper = written.bytes().any(|b| b.is_ascii_uppercase());
    if has_upper && !has_lower {
        value.to_uppercase()
    } else if written.as_bytes()[0].is_ascii_uppercase() {
        let mut chars = value.chars();
        chars
            .next()
            .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
    } else {
        value.to_string()
    }
}

fn plural_category(locale: &str, count: i64) -> &'static str {
    // `PluralRules` holds `Rc` data and is neither `Send` nor `Sync`, so the cache is per thread.
    thread_local! {
        static CACHE: RefCell<HashMap<String, Option<PluralRules>>> = RefCell::default();
    }

    CACHE.with_borrow_mut(|cache| {
        let rules = cache.entry(locale.to_string()).or_insert_with(|| {
            let parsed: Locale = locale.parse().ok()?;
            PluralRules::try_new_cardinal(parsed.into()).ok()
        });
        match rules.as_ref().map(|r| r.category_for(count)) {
            Some(PluralCategory::Zero) => "zero",
            Some(PluralCategory::One) => "one",
            Some(PluralCategory::Two) => "two",
            Some(PluralCategory::Few) => "few",
            Some(PluralCategory::Many) => "many",
            Some(PluralCategory::Other) | None => "other",
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Entry {
        Entry::Text(s.into())
    }

    fn plural(pairs: &[(&str, &str)]) -> Entry {
        Entry::Plural(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    fn p(name: &'static str, value: &str) -> (&'static str, String) {
        (name, value.to_string())
    }

    #[test]
    fn replaces_all_casings() {
        let out = format(&text("Hello :name, :Name, :NAME"), "en", &[p("name", "mari")], None);
        assert_eq!(out, "Hello mari, Mari, MARI");
    }

    #[test]
    fn longest_placeholder_wins() {
        let out = format(
            &text(":name :name_full"),
            "en",
            &[p("name", "a"), p("name_full", "b")],
            None,
        );
        assert_eq!(out, "a b");
    }

    #[test]
    fn values_are_not_rescanned() {
        let out = format(&text(":a"), "en", &[p("a", ":b"), p("b", "x")], None);
        assert_eq!(out, ":b");
    }

    #[test]
    fn unknown_placeholders_stay() {
        assert_eq!(format(&text("Hi :who"), "en", &[], None), "Hi :who");
    }

    #[test]
    fn literal_colons_stay() {
        assert_eq!(format(&text("12:30 : x :"), "en", &[p("x", "y")], None), "12:30 : x :");
    }

    #[test]
    fn shorter_param_matches_token_prefix() {
        assert_eq!(format(&text(":namex"), "en", &[p("name", "a")], None), "ax");
    }

    #[test]
    fn estonian_plurals() {
        let e = plural(&[("one", ":count õun"), ("other", ":count õuna")]);
        assert_eq!(format(&e, "et", &[], Some(1)), "1 õun");
        for n in [0, 2, 21] {
            assert_eq!(format(&e, "et", &[], Some(n)), format!("{n} õuna"));
        }
    }

    #[test]
    fn english_plurals_and_negative() {
        let e = plural(&[("one", ":count apple"), ("other", ":count apples")]);
        assert_eq!(format(&e, "en", &[], Some(-1)), "-1 apple");
        assert_eq!(format(&e, "en", &[], Some(2)), "2 apples");
    }

    #[test]
    fn explicit_count_param_wins() {
        let e = plural(&[("other", ":count x")]);
        assert_eq!(format(&e, "en", &[p("count", "many")], Some(5)), "many x");
    }

    #[test]
    fn missing_category_uses_other() {
        let e = plural(&[("one", "one"), ("other", "other")]);
        assert_eq!(format(&e, "ru", &[], Some(3)), "other");
    }

    #[test]
    fn plural_without_count_uses_other() {
        let e = plural(&[("one", "one"), ("other", "other")]);
        assert_eq!(format(&e, "en", &[], None), "other");
    }

    #[test]
    fn unknown_locale_uses_other() {
        let e = plural(&[("one", "one"), ("other", "other")]);
        assert_eq!(format(&e, "not a locale!", &[], Some(1)), "other");
    }

    #[test]
    fn empty_param_name_is_ignored() {
        assert_eq!(format(&text("a :b :"), "en", &[p("", "x")], None), "a :b :");
    }

    #[test]
    fn placeholders_are_lowercased() {
        let found: Vec<_> = placeholders("Hi :Name :AGE :name_full :").into_iter().collect();
        assert_eq!(found, ["age", "name", "name_full"]);
    }

    #[test]
    fn placeholders_match_the_shared_rules() {
        let rules: serde_json::Value = serde_json::from_str(crate::SHARED_RULES).unwrap();
        for case in rules["placeholders"].as_array().unwrap() {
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
    fn entry_deserializes_from_json() {
        let t: Entry = serde_json::from_str(r#""hi""#).unwrap();
        assert_eq!(t, text("hi"));
        let p: Entry = serde_json::from_str(r#"{"one":"a","other":"b"}"#).unwrap();
        assert_eq!(p, plural(&[("one", "a"), ("other", "b")]));
    }
}
