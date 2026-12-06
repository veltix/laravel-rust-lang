//! Compiles the Rust samples of the README's "Translatable fields" section, which copies the
//! fixtures verbatim.
#![cfg(feature = "database")]
#![allow(dead_code)]

mod posts {
    include!("fixtures/docs/translatable_posts.rs");
}

mod changes {
    use laravel::model::model;

    #[model]
    pub struct Post {
        pub id: i64,
        pub title: laravel_rust_lang::Translations,
    }

    include!("fixtures/docs/translatable_update.rs");

    #[test]
    fn merging_keeps_unsent_languages_and_clears_blank_ones() {
        let current = Translations::from([("et", "Tere"), ("en", "Hello"), ("fi", "Moi")]);
        let changes = BTreeMap::from([("en".to_owned(), Some("Hi".to_owned())), ("fi".to_owned(), None)]);
        assert_eq!(
            merged(current, changes),
            Translations::from([("et", "Tere"), ("en", "Hi")])
        );
    }
}

#[test]
fn fixtures_match_the_readme() {
    let readme = std::fs::read_to_string("README.md").unwrap();
    for fixture in ["translatable_posts", "translatable_update"] {
        let source = std::fs::read_to_string(format!("tests/fixtures/docs/{fixture}.rs")).unwrap();
        assert!(
            readme.contains(&format!("```rust\n{source}```")),
            "{fixture}.rs differs from the README"
        );
    }
}
