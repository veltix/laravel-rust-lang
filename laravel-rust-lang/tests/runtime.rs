mod support;

use laravel::context;
use laravel::testing::prelude::*;
use laravel_rust_lang::{choice, get, has, locale, set_locale, with_locale};

const KEY: &str = "laravel_rust_lang.locale";

#[laravel::test(app = support::create)]
async fn default_locale_when_unset(_app: Application) {
    assert_eq!(locale(), "et");
}

#[laravel::test(app = support::create)]
async fn set_locale_changes_lookup(_app: Application) {
    assert_eq!(get("Welcome", &[]), "Tere");
    set_locale("en").unwrap();
    assert_eq!(locale(), "en");
    assert_eq!(get("Welcome", &[]), "Welcome");
}

#[laravel::test(app = support::create)]
async fn set_locale_rejects_unsupported(_app: Application) {
    assert!(set_locale("fr").is_err());
    assert_eq!(locale(), "et");
}

#[laravel::test(app = support::create)]
async fn with_locale_restores(_app: Application) {
    let inside = with_locale("en", async {
        tokio::task::yield_now().await;
        locale()
    })
    .await;
    assert_eq!(inside, "en");
    assert_eq!(locale(), "et");
    assert!(context::get_hidden::<String>(KEY).is_none());

    set_locale("en").unwrap();
    with_locale("et", async {}).await;
    assert_eq!(locale(), "en");
}

#[laravel::test(app = support::create)]
async fn concurrent_with_locale_futures_keep_their_own_locale(_app: Application) {
    async fn observe(code: &str) -> (String, String) {
        with_locale(code, async {
            let before = locale();
            tokio::task::yield_now().await;
            tokio::task::yield_now().await;
            (before, locale())
        })
        .await
    }

    let (en, et) = tokio::join!(observe("en"), observe("et"));
    assert_eq!(en, ("en".to_owned(), "en".to_owned()));
    assert_eq!(et, ("et".to_owned(), "et".to_owned()));
    assert_eq!(locale(), "et");
}

#[laravel::test(app = support::create)]
async fn cancelled_with_locale_leaves_the_outer_locale(_app: Application) {
    set_locale("et").unwrap();
    let timed_out = tokio::time::timeout(
        std::time::Duration::from_millis(20),
        with_locale("en", std::future::pending::<()>()),
    )
    .await;
    assert!(timed_out.is_err());
    assert_eq!(locale(), "et");
}

#[laravel::test(app = support::create)]
async fn enclosing_with_locale_wins_over_set_locale(_app: Application) {
    let inside = with_locale("en", async {
        set_locale("et").unwrap();
        locale()
    })
    .await;
    assert_eq!(inside, "en");
    assert_eq!(locale(), "et");
}

#[laravel::test(app = support::create)]
async fn missing_key_returns_key(_app: Application) {
    assert_eq!(get("No such key", &[]), "No such key");
    assert_eq!(choice("messages.nope", 2, &[]), "messages.nope");
    assert!(!has("No such key"));
}

#[laravel::test(app = support::create)]
async fn choice_uses_count(_app: Application) {
    assert_eq!(choice("messages.apples", 1, &[]), "1 õun");
    assert_eq!(choice("messages.apples", 2, &[]), "2 õuna");
}

#[laravel::test(app = support::create)]
async fn plural_without_matching_category_is_missing(_app: Application) {
    assert_eq!(choice("messages.only_one", 2, &[]), "messages.only_one");
    assert_eq!(get("messages.only_one", &[]), "messages.only_one");
    assert!(!has("messages.only_one"));
}

#[laravel::test(app = support::create)]
async fn has_checks_current_locale_only(_app: Application) {
    assert!(has("Welcome"));
    assert!(!has("Only in en"));
    assert_eq!(get("Only in en", &[]), "Only in en");
    set_locale("en").unwrap();
    assert!(has("Only in en"));
}

#[laravel::test(app = support::create)]
async fn params_are_applied(_app: Application) {
    assert_eq!(get("Welcome", &[("x", "y".into())]), "Tere");
}

#[test]
fn outside_the_application_falls_back_without_panicking() {
    assert_eq!(locale(), "en");
    assert!(set_locale("et").is_err());
    assert_eq!(get("No such key", &[]), "No such key");
}

#[tokio::test]
async fn with_locale_outside_the_application_just_runs() {
    assert_eq!(with_locale("et", async { 7 }).await, 7);
}
