#![cfg(feature = "fmt")]

mod support;

use laravel::testing::prelude::*;
use laravel_rust_lang::fmt::{currency, currency_in};
use laravel_rust_lang::set_locale;

#[laravel::test(app = support::create)]
async fn formats_money_for_the_current_locale(_app: Application) {
    assert_eq!(currency(1234.5, "EUR"), "1234,50\u{a0}€");

    set_locale("en").unwrap();
    assert_eq!(currency(1234.5, "EUR"), "€1,234.50");
}

#[laravel::test(app = support::create)]
async fn a_locale_icu_does_not_know_uses_the_fallback_locale(_app: Application) {
    // The fixtures' fallback locale is `en`.
    assert_eq!(currency_in("tlh", 1234.5, "USD"), "$1,234.50");
}
