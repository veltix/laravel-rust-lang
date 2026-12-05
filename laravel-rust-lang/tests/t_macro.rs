mod support;

use laravel::testing::prelude::*;
use laravel_rust_lang::{set_locale, t};

#[laravel::test(app = support::create)]
async fn t_returns_translation(_app: Application) {
    assert_eq!(t!("messages.welcome", name = "Mari"), "Tere tulemast, Mari!");
    assert_eq!(t!("Welcome"), "Tere");
}

#[laravel::test(app = support::create)]
async fn t_with_count(_app: Application) {
    assert_eq!(t!("messages.apples", count = 1), "1 õun");
    let basket = ["a", "b"];
    assert_eq!(t!("messages.apples", count = basket.len()), "2 õuna");
    assert_eq!(t!("messages.apples", count = 21u32), "21 õuna");
}

#[laravel::test(app = support::create)]
async fn t_accepts_any_to_string_value(_app: Application) {
    set_locale("en").unwrap();
    let name = String::from("Mari");
    assert_eq!(t!("messages.welcome", name = name), "Welcome, Mari!");
    assert_eq!(t!("messages.welcome", name = 42), "Welcome, 42!");
}

#[laravel::test(app = support::create)]
async fn t_translates_namespaced_keys_unchecked(_app: Application) {
    assert_eq!(t!("shop::cart.empty"), "Korv on tühi");
}
