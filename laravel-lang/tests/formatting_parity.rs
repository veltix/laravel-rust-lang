//! The JS package (`packages/laravel-lang-js`) runs the same fixture.

use laravel_lang::format::{Entry, format};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../laravel-lang-macros/tests-shared/formatting.json");

#[test]
fn matches_the_shared_formatting_fixture() {
    let cases: Vec<Value> = serde_json::from_str(FIXTURE).unwrap();
    assert!(!cases.is_empty());

    for case in &cases {
        let locale = case["locale"].as_str().unwrap();
        let count = case["count"].as_i64();
        let params: Vec<(&str, String)> = case["params"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| {
                let text = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
                (name.as_str(), text)
            })
            .collect();

        // Mirrors `lang::get`: a missing key, or a plural with no usable form, yields the key.
        let actual = match serde_json::from_value::<Option<Entry>>(case["entry"].clone()).unwrap() {
            None => "k".to_owned(),
            Some(entry) => match format(&entry, locale, &params, count) {
                text if text.is_empty() && matches!(entry, Entry::Plural(_)) => "k".to_owned(),
                text => text,
            },
        };

        assert_eq!(actual, case["expected"].as_str().unwrap(), "{case}");
    }
}
