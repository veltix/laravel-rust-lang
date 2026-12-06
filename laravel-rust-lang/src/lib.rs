extern crate self as laravel_rust_lang;

mod authorization;
mod catalog;
mod config;
pub mod console;
#[cfg(feature = "fmt")]
pub mod fmt;
pub mod format;
mod frontend;
pub mod lang;
mod locale;
mod middleware;
mod names;
mod provider;
pub mod routing;
pub mod slug;
mod switcher;
mod translations;
pub mod url;
mod validation;

pub use catalog::{LangFiles, add_namespace, resolve};
pub use config::LangConfig;
#[cfg(feature = "inertia")]
pub use frontend::inertia_props;
#[doc(hidden)]
pub use lang::{__count, __translate, Count};
pub use lang::{choice, get, has, locale, set_locale, with_locale};
#[doc(hidden)]
pub use laravel as __laravel;
#[cfg(feature = "database")]
pub use laravel_rust_lang_macros::sluggable;
pub use laravel_rust_lang_macros::{lang_files, redirect, route, t};
pub use middleware::{PreferredLocale, negotiate, resolve_api_locale, resolve_locale};
pub use names::native_name;
pub use provider::LangServiceProvider;
#[cfg(feature = "database")]
pub use slug::Sluggable;
pub use switcher::{Alternate, alternates, hreflang, publish_alternates, switch_locale};
#[cfg(feature = "database")]
pub use translations::TranslatedColumn;
pub use translations::{Translations, rules};

/// Placeholder and flattening cases `laravel-rust-lang-macros` must agree with. Each crate
/// ships its own copy; `tests/shared_fixtures.rs` keeps them identical.
#[cfg(test)]
const SHARED_RULES: &str = include_str!("../tests-shared/rules.json");
