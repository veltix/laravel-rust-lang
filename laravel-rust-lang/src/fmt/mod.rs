//! Locale-aware formatting from CLDR data, through ICU4X.
//!
//! Every function formats for the current [`locale`](crate::locale) and has an `_in` variant
//! taking the locale first. A locale ICU doesn't know, or one that isn't a valid language tag,
//! formats with the configured fallback locale, else with ICU's root locale (`und`). Only a
//! locale's language, script and region count: variants and extensions such as `-u-nu-thai` are
//! ignored. Nothing here panics: `NaN` and infinities format as `NaN` and `∞` with the locale's
//! sign (`-∞` in `en`, `−∞` in `et`), and negative zero, also after rounding, formats as `0`.

mod data;
mod number;

use std::cell::RefCell;
use std::collections::HashMap;

use icu_locale::subtags::Variants;
use icu_locale::{LanguageIdentifier, Locale, LocaleExpander, TransformResult};

pub use number::{
    Number, file_size, file_size_in, number, number_in, number_with, number_with_in, percent, percent_in,
};

/// How many requested tags each thread remembers before starting over, so tags taken from
/// requests can't grow the memo without bound.
const KNOWN_TAGS_LIMIT: usize = 64;

thread_local! {
    static KNOWN_TAGS: RefCell<HashMap<String, Option<LanguageIdentifier>>> = RefCell::default();
}

/// The language ICU formats `requested` in: its own when ICU knows it, else the configured
/// fallback locale's, else the root locale.
fn icu_language(requested: &str) -> LanguageIdentifier {
    known(requested)
        .or_else(|| crate::locale::with_config(|config| known(&config.fallback_locale)).flatten())
        .unwrap_or(LanguageIdentifier::UNKNOWN)
}

/// The language, script and region of `tag`, when it parses and CLDR has likely subtags for its
/// language. Memoized per thread.
fn known(tag: &str) -> Option<LanguageIdentifier> {
    if let Some(memo) = KNOWN_TAGS.with_borrow(|memo| memo.get(tag).cloned()) {
        return memo;
    }
    let language = parse_known(tag);
    KNOWN_TAGS.with_borrow_mut(|memo| {
        if memo.len() >= KNOWN_TAGS_LIMIT {
            memo.clear();
        }
        memo.insert(tag.to_owned(), language.clone());
    });
    language
}

fn parse_known(tag: &str) -> Option<LanguageIdentifier> {
    let mut id = tag.parse::<Locale>().ok()?.id;
    let mut language = LanguageIdentifier::from(id.language);
    if LocaleExpander::new_common().maximize(&mut language) == TransformResult::Unmodified {
        return None;
    }
    id.variants = Variants::new();
    Some(id)
}

#[cfg(test)]
fn known_tags() -> usize {
    KNOWN_TAGS.with_borrow(HashMap::len)
}
