mod support;

use std::fs;
use std::path::Path;

use laravel::testing::prelude::*;
use laravel_rust_lang::console::{add_locale, publish_files};

fn app_root(source: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    let lang = root.path().join("lang");
    fs::create_dir_all(lang.join(source).join("vendor/x")).unwrap();
    fs::write(lang.join(format!("{source}.json")), "{\n    \"Hello\": \"Hello\"\n}\n").unwrap();
    fs::write(lang.join(source).join("messages.json"), "{\n    \"bye\": \"Bye\"\n}\n").unwrap();
    fs::write(lang.join(source).join("vendor/x/a.json"), "{}").unwrap();
    root
}

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join("lang").join(file)).unwrap()
}

#[test]
fn add_creates_mirrored_files() {
    let root = app_root("en");
    let outcome = add_locale(root.path(), "fr").unwrap();
    assert_eq!(outcome.created, ["fr.json", "fr/messages.json"]);
    assert_eq!(read(root.path(), "fr.json"), read(root.path(), "en.json"));
    assert_eq!(read(root.path(), "fr/messages.json"), "{\n    \"bye\": \"Bye\"\n}\n");
    assert!(!root.path().join("lang/fr/vendor").exists());
}

#[test]
fn add_uses_the_configured_source_locale_and_dir() {
    let root = tempfile::tempdir().unwrap();
    fs::write(
        root.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\n[package.metadata.lang]\nsource_locale = \"de\"\nlang_dir = \"i18n\"\n",
    )
    .unwrap();
    fs::create_dir_all(root.path().join("i18n")).unwrap();
    fs::write(root.path().join("i18n/de.json"), "{\"a\": \"b\"}").unwrap();
    assert_eq!(add_locale(root.path(), "fr").unwrap().created, ["fr.json"]);
    assert!(root.path().join("i18n/fr.json").is_file());
}

#[test]
fn add_never_overwrites() {
    let root = app_root("en");
    fs::write(root.path().join("lang/fr.json"), "{\"mine\": \"yes\"}").unwrap();
    let outcome = add_locale(root.path(), "fr").unwrap();
    assert_eq!(outcome.skipped, ["fr.json"]);
    assert_eq!(outcome.created, ["fr/messages.json"]);
    assert_eq!(read(root.path(), "fr.json"), "{\"mine\": \"yes\"}");
}

#[test]
fn add_rejects_bad_locales() {
    let root = app_root("en");
    assert!(add_locale(root.path(), "").is_err());
    assert!(add_locale(root.path(), "a/b").is_err());
    assert!(add_locale(root.path(), "en").is_err());
    assert!(add_locale(root.path(), "../x").is_err());
}

#[test]
fn publish_copies_validation_files() {
    let root = app_root("en");
    let outcome = publish_files(root.path(), false).unwrap();
    assert_eq!(outcome.created.len(), 6);
    for file in [
        "en/validation.json",
        "en/auth.json",
        "en/translations.json",
        "et/validation.json",
        "et/auth.json",
        "et/translations.json",
    ] {
        assert!(root.path().join("lang").join(file).is_file(), "{file}");
    }
    assert!(read(root.path(), "et/validation.json").contains("kohustuslik"));
}

#[test]
fn publish_respects_force() {
    let root = app_root("en");
    fs::write(root.path().join("lang/en/auth.json"), "{\"custom\": \"x\"}").unwrap();
    let outcome = publish_files(root.path(), false).unwrap();
    assert_eq!(outcome.skipped, ["en/auth.json"]);
    assert_eq!(read(root.path(), "en/auth.json"), "{\"custom\": \"x\"}");
    publish_files(root.path(), true).unwrap();
    assert!(read(root.path(), "en/auth.json").contains("unauthorized"));
}

#[laravel::test(app = support::create)]
async fn commands_run_through_the_framework(app: Application) {
    let root = app_root("en");
    let path = root.path().display();
    app.command(&format!("lang:add fr --path {path}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Created lang/fr.json");
    app.command(&format!("lang:publish --path {path}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Created lang/et/auth.json");
    app.command(&format!("lang:publish --path {path}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Skipped lang/et/auth.json");
    app.command(&format!("lang:add a/b --path {path}"))
        .await
        .assert_exit_code(1);
}
