mod catalog;
mod config;
pub mod format;
pub mod lang;
mod locale;
mod middleware;
mod provider;
pub mod routing;

pub use catalog::{LangFiles, add_namespace, resolve};
pub use config::LangConfig;
#[doc(hidden)]
pub use lang::__translate;
pub use lang::{choice, get, has, locale, set_locale, with_locale};
pub use laravel_lang_macros::lang_files;
pub use middleware::{PreferredLocale, negotiate, resolve_locale};
pub use provider::LangServiceProvider;
