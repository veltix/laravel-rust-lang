//! Compiles the Rust sample of the README's "Domains per language" section, which copies the
//! fixture verbatim.
#![allow(dead_code)]

mod trust_hosts {
    include!("fixtures/docs/domains_trust_hosts.rs");
}

#[test]
fn fixtures_match_the_readme() {
    let readme = std::fs::read_to_string("README.md").unwrap();
    let source = std::fs::read_to_string("tests/fixtures/docs/domains_trust_hosts.rs").unwrap();
    assert!(
        readme.contains(&format!("```rust\n{source}```")),
        "domains_trust_hosts.rs differs from the README"
    );
}
