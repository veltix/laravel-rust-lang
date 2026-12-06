#![cfg(feature = "fmt")]

mod support;

use laravel::testing::prelude::*;
use laravel_rust_lang::fmt::{file_size, number, number_in, number_with, percent};
use laravel_rust_lang::{set_locale, with_locale};

#[laravel::test(app = support::create)]
async fn formats_for_the_current_locale(_app: Application) {
    assert_eq!(number(12345.5), "12\u{a0}345,5");
    assert_eq!(number_with(2.5, 2), "2,50");
    assert_eq!(percent(0.256), "26%");
    assert_eq!(file_size(1_258_291), "1,2\u{a0}MB");

    set_locale("en").unwrap();
    assert_eq!(number(12345.5), "12,345.5");
    assert_eq!(file_size(1_258_291), "1.2\u{a0}MB");

    let scoped = with_locale("et", async { number(12345.5) }).await;
    assert_eq!(scoped, "12\u{a0}345,5");
}

#[laravel::test(app = support::create)]
async fn a_locale_icu_does_not_know_uses_the_fallback_locale(_app: Application) {
    // The fixtures' fallback locale is `en`.
    assert_eq!(number_in("tlh", 12345.5), "12,345.5");
    assert_eq!(number_in("not a locale!", 12345.5), "12,345.5");
}

fn with_estonian_fallback() -> Application {
    support::configure().with_env("LANG_FALLBACK_LOCALE", "et").create()
}

#[laravel::test(app = with_estonian_fallback)]
async fn the_fallback_locale_comes_from_config(_app: Application) {
    assert_eq!(number_in("tlh", 12345.5), "12\u{a0}345,5");
    // ICU has French data, so a locale outside `LANG_LOCALES` still formats as itself.
    assert_eq!(number_in("fr", 12345.5), "12\u{202f}345,5");
}
