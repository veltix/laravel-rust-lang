//! Pins the package's English validation catalog to the framework's wording, so upgrading
//! `laravel-rust` fails here when a template changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;
use serde_json::Value;

/// The source directory of the `laravel-rust-http` this workspace resolved.
fn framework_source() -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let manifests: Vec<&str> = metadata["packages"]
        .as_array()
        .expect("metadata lists packages")
        .iter()
        .filter(|package| package["name"] == "laravel-rust-http")
        .filter_map(|package| package["manifest_path"].as_str())
        .collect();
    let [manifest] = manifests[..] else {
        panic!("expected one resolved laravel-rust-http, found {manifests:?}");
    };
    PathBuf::from(manifest).parent().unwrap().join("src/validation")
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every rule's template in the framework: the arms of `messages.rs`'s `fn default`, one entry per
/// rule name, with the catch-all arm standing for `invalid`.
fn framework_templates(source: &Path) -> BTreeMap<String, String> {
    let messages = read(source.join("messages.rs"));
    let start = messages
        .find("fn default(rule: &str)")
        .expect("messages.rs defines `fn default(rule: &str)`");
    let body = &messages[start..];
    let body = &body[..body.find("\n}").expect("`fn default` ends")];

    let string = r#""((?:[^"\\]|\\.)*)""#;
    let arm = Regex::new(&format!(r#"((?:"[a-z0-9_]+"\s*\|\s*)*"[a-z0-9_]+")\s*=>\s*{string}"#)).unwrap();
    let name = Regex::new(r#""([a-z0-9_]+)""#).unwrap();
    let mut templates = BTreeMap::new();
    for capture in arm.captures_iter(body) {
        let template = capture[2].replace("\\\"", "\"");
        for rule in name.captures_iter(&capture[1]) {
            templates.insert(rule[1].to_owned(), template.clone());
        }
    }
    let catch_all = Regex::new(&format!(r"_\s*=>\s*{string}")).unwrap();
    let fallback = catch_all.captures(body).expect("`fn default` has a catch-all arm");
    templates.insert("invalid".to_owned(), fallback[1].to_owned());
    templates
}

/// Rule names passed to `Message::rule("…")` anywhere in the framework's validation code.
fn rules_in_use(source: &Path) -> Vec<String> {
    let call = Regex::new(r#"Message::rule\(\s*"([a-z0-9_]+)"\s*\)"#).unwrap();
    let mut rules: Vec<String> = std::fs::read_dir(source)
        .unwrap()
        .map(|entry| read(entry.unwrap().path()))
        .flat_map(|text| {
            call.captures_iter(&text)
                .map(|capture| capture[1].to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    rules.sort();
    rules.dedup();
    rules
}

fn package_catalog(locale: &str) -> serde_json::Map<String, Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("lang/{locale}/validation.json"));
    let Value::Object(map) = serde_json::from_str(&read(path)).expect("validation.json is JSON") else {
        panic!("{locale}/validation.json must be an object");
    };
    map
}

fn package_templates(locale: &str) -> BTreeMap<String, String> {
    package_catalog(locale)
        .into_iter()
        .filter(|(key, _)| !matches!(key.as_str(), "attributes" | "summary"))
        .map(|(key, value)| {
            let text = value.as_str().unwrap_or_else(|| panic!("`{key}` must be a string"));
            (key, text.to_owned())
        })
        .collect()
}

fn differences(framework: &BTreeMap<String, String>, package: &BTreeMap<String, String>) -> Vec<String> {
    let mut lines = Vec::new();
    for (rule, template) in framework {
        match package.get(rule) {
            None => lines.push(format!("  added   {rule}: {template:?}")),
            Some(ours) if ours != template => {
                lines.push(format!("  changed {rule}: {ours:?} -> {template:?}"));
            }
            Some(_) => {}
        }
    }
    for (rule, template) in package {
        if !framework.contains_key(rule) {
            lines.push(format!("  removed {rule}: {template:?}"));
        }
    }
    lines
}

#[test]
fn english_catalog_matches_framework_source() {
    let source = framework_source();
    let framework = framework_templates(&source);
    let package = package_templates("en");
    let lines = differences(&framework, &package);
    assert!(
        lines.is_empty(),
        "lang/en/validation.json is out of step with laravel-rust-http ({}):\n{}\n\
         Update lang/en/validation.json and every other locale to match.",
        source.display(),
        lines.join("\n")
    );
}

#[test]
fn every_rule_the_framework_raises_has_a_template() {
    let source = framework_source();
    let package = package_templates("en");
    let missing: Vec<String> = rules_in_use(&source)
        .into_iter()
        .filter(|rule| !package.contains_key(rule))
        .collect();
    assert!(missing.is_empty(), "rules without a template: {missing:?}");
}

#[test]
fn english_summary_matches_framework_display() {
    let source = read(framework_source().join("invalid_input.rs"));
    assert!(
        source.contains(r#"f.write_str(" (and 1 more error)")"#),
        "one-error suffix changed"
    );
    assert!(
        source.contains(r#"write!(f, " (and {more} more errors)")"#),
        "many-errors suffix changed"
    );
    let summary = &package_catalog("en")["summary"];
    assert_eq!(summary["one"], ":message (and :count more error)");
    assert_eq!(summary["other"], ":message (and :count more errors)");
}
