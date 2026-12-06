#[test]
fn ui() {
    // trybuild compiles the cases in a generated crate without this crate's `[package.metadata.lang]`.
    // SAFETY: this is the only test in the binary, so no other thread reads the environment.
    unsafe { std::env::set_var("LARAVEL_RUST_LANG_MANIFEST_DIR", env!("CARGO_MANIFEST_DIR")) };

    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/missing_key.rs");
    cases.compile_fail("tests/ui/missing_param.rs");
    cases.compile_fail("tests/ui/unused_param.rs");
    cases.compile_fail("tests/ui/plural_needs_count.rs");
    cases.compile_fail("tests/ui/route_duplicate_locale.rs");
    cases.compile_fail("tests/ui/sluggable_below_model.rs");
    cases.compile_fail("tests/ui/sluggable_with_own_hooks.rs");
    cases.compile_fail("tests/ui/sluggable_without_model.rs");
    cases.compile_fail("tests/ui/sluggable_unknown_field.rs");
    cases.compile_fail("tests/ui/sluggable_fallback_not_string.rs");
    cases.compile_fail("tests/ui/sluggable_fallback_empty.rs");
    cases.compile_fail("tests/ui/sluggable_reserved_not_array.rs");
    cases.compile_fail("tests/ui/sluggable_reserved_not_strings.rs");
    cases.pass("tests/ui/namespaced_key_compiles.rs");
}
