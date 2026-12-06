mod support;

use std::path::PathBuf;

use laravel::testing::prelude::*;
use laravel_rust_lang::console::{Group, Report, check};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/check")
        .join(name)
}

fn items(groups: &[Group]) -> Vec<&str> {
    groups
        .iter()
        .flat_map(|group| group.items.iter().map(String::as_str))
        .collect()
}

fn has(groups: &[Group], needle: &str) -> bool {
    items(groups).iter().any(|item| item.contains(needle))
}

fn broken() -> Report {
    check(&fixture("broken"), &["en".into(), "et".into(), "fr".into()]).unwrap()
}

#[test]
fn a_clean_app_has_no_findings() {
    let report = check(&fixture("clean"), &["en".into(), "et".into()]).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(report.unused.is_empty(), "{:?}", report.unused);
    assert!(!report.has_errors());
}

#[test]
fn keys_missing_from_the_source_locale_are_errors() {
    let report = broken();
    assert!(has(&report.errors, "shop.missing"));
    assert!(has(&report.errors, "template.missing"));
    assert!(has(&report.errors, "Home.tsx"));
    assert!(!has(&report.errors, "shop.title"));
    assert!(!has(&report.errors, "vendor.ignored"));
}

#[test]
fn differing_placeholders_are_errors() {
    let report = broken();
    assert!(has(&report.errors, "et"));
    assert!(has(&report.errors, "shop.greeting"));
    assert!(has(&report.errors, ":name"));
    assert!(has(&report.errors, ":nimi"));
}

#[test]
fn a_configured_locale_without_files_is_an_error() {
    let report = broken();
    assert!(has(&report.errors, "`fr`"));
    assert!(!has(&check(&fixture("clean"), &[]).unwrap().errors, "`fr`"));
}

#[test]
fn keys_missing_in_other_locales_are_warnings() {
    let report = broken();
    assert!(has(&report.warnings, "shop.extra"));
    assert!(has(&report.warnings, "Unused sentence"));
}

#[test]
fn unreferenced_source_keys_are_collected() {
    let report = broken();
    assert_eq!(report.unused, ["Unused sentence", "shop.extra"]);
}

#[test]
fn route_macros_without_the_localized_import_warn() {
    let report = broken();
    assert!(has(&report.warnings, "handlers.rs"));
    assert!(has(&report.warnings, "use laravel_rust_lang::route"));
    let clean = check(&fixture("clean"), &[]).unwrap();
    assert!(!has(&clean.warnings, "handlers.rs"));
}

#[test]
fn package_overrides_are_checked_against_the_package() {
    laravel_rust_lang::add_namespace(
        "greeter",
        laravel_rust_lang::lang_files!("tests/fixtures/check/vendor-package"),
    );
    let report = check(&fixture("vendor"), &[]).unwrap();

    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let warnings = items(&report.warnings);
    assert!(
        warnings.contains(&"`greeter::greetings.hello`: the package has :name, `et` has :nimi"),
        "{warnings:?}"
    );
    assert!(
        warnings.contains(&"`greeter::greetings.bye`: the package has none, `et` has :name"),
        "{warnings:?}"
    );
    assert!(
        warnings.contains(&"`greeter::greetings.extra` (vendor/greeter/et/greetings.json)"),
        "{warnings:?}"
    );
    assert_eq!(warnings.len(), 3, "{warnings:?}");
}

#[laravel::test(app = support::create)]
async fn the_command_fails_on_errors(app: Application) {
    let path = fixture("broken").display().to_string();
    app.command(&format!("lang:check --path {path} --locales en,et,fr"))
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("shop.missing")
        .assert_error_output_contains("Errors")
        .assert_error_output_contains("Warnings");
}

#[laravel::test(app = support::create)]
async fn the_command_succeeds_on_a_clean_app(app: Application) {
    let path = fixture("clean").display().to_string();
    app.command(&format!("lang:check --path {path} --locales en,et"))
        .await
        .assert_successful();
}

#[laravel::test(app = support::create)]
async fn warnings_alone_do_not_fail_and_unused_is_opt_in(app: Application) {
    let root = tempfile::tempdir().unwrap();
    let write = |file: &str, contents: &str| {
        let file = root.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    };
    write("Cargo.toml", "[package]\nname = \"demo\"\n");
    write("lang/en.json", r#"{"Only here": "x", "Used": "y"}"#);
    write("lang/et.json", r#"{"Only here": "x", "Used": "y"}"#);
    write("lang/fr.json", r#"{"Only here": "x"}"#);
    write("resources/js/app.ts", "t('Used')");
    let path = root.path().display().to_string();

    app.command(&format!("lang:check --path {path}"))
        .await
        .assert_successful()
        .assert_error_output_contains("Warnings")
        .assert_error_output_contains("1 unused key")
        .assert_error_output_missing("Only here");
    app.command(&format!("lang:check --path {path} --unused"))
        .await
        .assert_successful()
        .assert_error_output_contains("Only here");
}

#[test]
fn lists_are_capped_at_twenty() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    std::fs::create_dir_all(root.path().join("lang")).unwrap();
    let keys: Vec<String> = (0..30).map(|n| format!("\"k{n:02}\": \"v\"")).collect();
    std::fs::write(root.path().join("lang/en.json"), format!("{{{}}}", keys.join(","))).unwrap();
    std::fs::write(root.path().join("lang/et.json"), "{}").unwrap();
    let report = check(root.path(), &[]).unwrap();
    let group = &report.warnings[0];
    assert_eq!(group.total, 30);
    assert_eq!(group.items.len(), 20);
}

#[test]
fn concatenated_keys_are_dynamic_prefixes_not_errors() {
    let report = check(&fixture("dynamic"), &[]).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.unused, ["Other"]);
}

#[test]
fn plural_and_text_entries_compare_by_placeholders() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    std::fs::create_dir_all(root.path().join("lang")).unwrap();
    std::fs::write(
        root.path().join("lang/en.json"),
        r#"{"n": {"one": "a :count", "other": "b :count"}}"#,
    )
    .unwrap();
    std::fs::write(root.path().join("lang/et.json"), r#"{"n": "c :count"}"#).unwrap();
    assert!(check(root.path(), &[]).unwrap().errors.is_empty());
}

#[test]
fn svelte_stores_and_rust_runtime_calls_count_as_usage() {
    let root = tempfile::tempdir().unwrap();
    let write = |file: &str, contents: &str| {
        let file = root.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    };
    write("Cargo.toml", "[package]\nname = \"demo\"\n");
    write(
        "lang/en.json",
        r#"{"store": "x", "lang store": "x", "lang choice": "x", "full path": "x", "module path": "x", "unused": "x"}"#,
    );
    write(
        "resources/js/Menu.svelte",
        "{$choice('store', 2)} {$lang.t('lang store')} {$lang.choice('lang choice', 1)} {$choice('svelte.missing', 1)}",
    );
    write(
        "src/mail.rs",
        "let a = laravel_rust_lang::get(\"full path\", &[]);\nlet b = lang::has(\"module path\");",
    );

    let report = check(root.path(), &[]).unwrap();
    assert_eq!(report.unused, ["unused"]);
    assert!(has(&report.errors, "svelte.missing"), "{:?}", report.errors);
}

#[cfg(unix)]
#[test]
fn symlinked_directories_are_not_followed() {
    let root = tempfile::tempdir().unwrap();
    let write = |file: &str, contents: &str| {
        let file = root.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    };
    write("Cargo.toml", "[package]\nname = \"demo\"\n");
    write("lang/en.json", r#"{"Used": "y"}"#);
    write("resources/js/app.ts", "t('Used')");
    write("elsewhere/app.ts", "t('Linked')");
    std::os::unix::fs::symlink(root.path().join("resources"), root.path().join("resources/js/loop")).unwrap();
    std::os::unix::fs::symlink(root.path().join("elsewhere"), root.path().join("resources/linked")).unwrap();

    let report = check(root.path(), &[]).unwrap();

    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(report.unused.is_empty(), "{:?}", report.unused);
}

#[test]
fn published_translations_keys_are_not_unused() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    std::fs::create_dir_all(root.path().join("lang/en")).unwrap();
    std::fs::write(
        root.path().join("lang/en/translations.json"),
        r#"{"required_locale": "x", "languages": {"en": "English"}}"#,
    )
    .unwrap();

    let report = check(root.path(), &[]).unwrap();
    assert!(report.unused.is_empty(), "{:?}", report.unused);
}
