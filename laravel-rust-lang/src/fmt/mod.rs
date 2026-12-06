//! Locale-aware formatting from CLDR data, through ICU4X.
//!
//! Every function formats for the current [`locale`](crate::locale) and has an `_in` variant
//! taking the locale first. A locale ICU doesn't know, or one that isn't a valid language tag,
//! formats with the configured fallback locale, else with ICU's root locale (`und`). Nothing here
//! panics: `NaN` and infinities format as `NaN` and `∞` with the locale's sign (`-∞` in `en`,
//! `−∞` in `et`), and negative zero, also after rounding, formats as `0`.

mod number;

use icu_locale::{LanguageIdentifier, Locale, LocaleExpander, TransformResult};

pub use number::{
    Number, file_size, file_size_in, number, number_in, number_with, number_with_in, percent, percent_in,
};

/// The ICU locale to format `requested` with: itself when ICU knows its language, else the
/// configured fallback locale, else the root locale.
fn icu_locale(requested: &str) -> Locale {
    known(requested)
        .or_else(|| crate::locale::with_config(|config| known(&config.fallback_locale)).flatten())
        .unwrap_or(Locale::UNKNOWN)
}

/// `tag` as an ICU locale, when it parses and CLDR has likely subtags for its language.
fn known(tag: &str) -> Option<Locale> {
    let locale: Locale = tag.parse().ok()?;
    let mut language = LanguageIdentifier::from(locale.id.language);
    let known = LocaleExpander::new_common().maximize(&mut language) == TransformResult::Modified;
    known.then_some(locale)
}
