//! Compiles and runs the Rust samples of the README's "Dates and numbers" section, which copies
//! the fixtures verbatim.
#![cfg(feature = "fmt")]
#![allow(dead_code)]

mod sample {
    include!("fixtures/docs/fmt_in_rust.rs");

    #[test]
    fn the_documented_outputs_hold() {
        formats_in_a_locale();
        let (when, ago, price) = formats_in_the_current_locale(laravel::time::Timestamp::UNIX_EPOCH, 5.0);
        assert_eq!(when, "Jan 1, 1970, 12:00:00\u{202f}AM");
        assert!(ago.ends_with(" years ago"));
        assert_eq!(price, "€5.00");
    }
}

#[test]
fn fixtures_match_the_readme() {
    let readme = std::fs::read_to_string("README.md").unwrap();
    let source = std::fs::read_to_string("tests/fixtures/docs/fmt_in_rust.rs").unwrap();
    assert!(
        readme.contains(&format!("```rust\n{source}```")),
        "fmt_in_rust.rs differs from the README"
    );
}
