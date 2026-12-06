//! Compiles the Rust samples of the README's "Slugs" section, which copies the fixtures verbatim.
#![cfg(feature = "database")]
#![allow(dead_code)]

mod sluggable {
    include!("fixtures/docs/slug_model.rs");
    include!("fixtures/docs/slug_links.rs");
}

mod own_hooks {
    include!("fixtures/docs/slug_hooks.rs");
}

#[test]
fn fixtures_match_the_readme() {
    let readme = std::fs::read_to_string("README.md").unwrap();
    for fixture in ["slug_model", "slug_links", "slug_hooks"] {
        let source = std::fs::read_to_string(format!("tests/fixtures/docs/{fixture}.rs")).unwrap();
        assert!(
            readme.contains(&format!("```rust\n{source}```")),
            "{fixture}.rs differs from the README"
        );
    }
}
