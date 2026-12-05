mod support;

use laravel::testing::prelude::*;
use laravel_rust_lang::format::Entry;
use laravel_rust_lang::resolve;

fn text(key: &str, locale: &str) -> Option<(String, String)> {
    resolve(key, locale).map(|(entry, from)| match entry {
        Entry::Text(text) => (text.clone(), from.to_owned()),
        Entry::Plural(_) => panic!("`{key}` is a plural entry"),
    })
}

fn pair(value: &str, locale: &str) -> Option<(String, String)> {
    Some((value.to_owned(), locale.to_owned()))
}

#[laravel::test(app = support::create)]
async fn flat_and_nested_keys_resolve(_app: Application) {
    assert_eq!(text("Welcome", "et"), pair("Tere", "et"));
    assert_eq!(text("Save. now", "et"), pair("Salvesta", "et"));
    assert_eq!(text("messages.greeting.morning", "et"), pair("Tere hommikust", "et"));
    assert!(matches!(
        resolve("messages.items", "en"),
        Some((Entry::Plural(_), "en"))
    ));
}

#[laravel::test(app = support::create)]
async fn fallback_locale_is_used(_app: Application) {
    assert_eq!(text("Only in en", "et"), pair("Only in en", "en"));
    assert_eq!(text("messages.only_en.deep.key", "et"), pair("Deep", "en"));
}

#[laravel::test(app = support::create)]
async fn missing_everywhere_is_none(_app: Application) {
    assert!(resolve("Nope", "et").is_none());
    assert!(resolve("messages.nope", "en").is_none());
}

#[laravel::test(app = support::create)]
async fn namespace_keys_resolve(_app: Application) {
    assert_eq!(text("shop::cart.checkout", "et"), pair("Maksma", "et"));
    assert_eq!(text("shop::cart.checkout", "en"), pair("Checkout", "en"));
    assert!(resolve("cart.checkout", "en").is_none());
}

#[laravel::test(app = support::create)]
async fn app_override_replaces_single_keys(_app: Application) {
    assert_eq!(text("shop::cart.empty", "et"), pair("Korv on tühi", "et"));
    assert_eq!(text("shop::cart.checkout", "et"), pair("Maksma", "et"));
    assert_eq!(text("shop::cart.empty", "en"), pair("Cart is empty", "en"));
}

#[laravel::test(app = support::create)]
async fn package_validation_messages_are_registered(_app: Application) {
    assert_eq!(
        text("laravel_rust_lang::validation.required", "et"),
        pair("Väli :attribute on kohustuslik.", "et")
    );
    assert_eq!(text("validation.required", "et"), pair("required", "et"));
}
