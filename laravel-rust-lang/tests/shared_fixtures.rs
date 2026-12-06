//! Each package ships its own copy of the fixtures it shares with another, so it packages and
//! tests on its own. These checks run only in the repository and keep the copies identical.

use std::path::{Path, PathBuf};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn assert_same(original: &str, copy: &str) {
    let root = repository();
    let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"));
    assert!(
        read(original) == read(copy),
        "{copy} differs from {original}; copy it over again"
    );
}

#[test]
fn macros_crate_has_the_same_placeholder_rules() {
    assert_same(
        "laravel-rust-lang/tests-shared/rules.json",
        "laravel-rust-lang-macros/tests-shared/rules.json",
    );
}

#[test]
fn js_package_has_the_same_formatting_cases() {
    assert_same(
        "laravel-rust-lang/tests-shared/formatting.json",
        "js/test/fixtures/formatting.json",
    );
}

#[test]
fn js_package_has_the_same_intl_formatting_cases() {
    assert_same(
        "laravel-rust-lang/tests-shared/formatting-intl.json",
        "js/test/fixtures/formatting-intl.json",
    );
}

#[test]
fn js_package_has_the_same_translated_cases() {
    assert_same(
        "laravel-rust-lang/tests-shared/translated.json",
        "js/test/fixtures/translated.json",
    );
}

#[test]
fn every_package_ships_the_repository_license() {
    for copy in [
        "laravel-rust-lang/LICENSE",
        "laravel-rust-lang-macros/LICENSE",
        "js/LICENSE",
    ] {
        assert_same("LICENSE", copy);
    }
}
