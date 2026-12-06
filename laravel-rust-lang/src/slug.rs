//! Per-language slugs: generating them, and finding records by them.

#[cfg(feature = "database")]
mod extract;
#[cfg(feature = "database")]
mod generate;

use std::collections::BTreeMap;

use laravel::context::{self, Context};
use laravel::routing::CurrentRoute;
use laravel::str::Str;

use crate::Translations;

#[cfg(feature = "database")]
pub use extract::Localized;
#[cfg(feature = "database")]
pub use generate::{OnUpdate, Sluggable, generate_on_create, generate_on_update, unique_slug};

/// Turns `text` into a URL slug: transliterates to ASCII (`Õun` becomes `oun`, `Привет` becomes
/// `privet`), then applies the framework's `Str::slug`. Empty or punctuation-only text yields `""`.
pub fn slugify(text: &str) -> String {
    deunicode::deunicode(text).slug()
}

/// Where [`Localized`] keeps each found record's slugs, by route parameter, for the language
/// switcher and `hreflang` links.
pub(crate) const SLUGS: &str = "laravel_rust_lang.slugs";

/// Each found record's slugs, by route parameter.
pub(crate) type FoundSlugs = BTreeMap<String, Translations>;

/// The slugs found for `route`'s parameters: only those whose value in the URL is one of the
/// record's slugs, so slugs a queued job inherited, or a record found by another route, never
/// fill a URL.
pub(crate) fn found_for(route: &CurrentRoute) -> FoundSlugs {
    if Context::current().is_none() {
        return FoundSlugs::new();
    }
    let mut found: FoundSlugs = context::get_hidden(SLUGS).unwrap_or_default();
    found.retain(|parameter, slugs| {
        route
            .param(parameter)
            .is_some_and(|value| slugs.iter().any(|(_, slug)| slug == value))
    });
    found
}

/// Drops the found slugs once the response is done with them.
pub(crate) fn forget_found() {
    if Context::current().is_some() {
        context::forget_hidden(SLUGS);
    }
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn estonian_letters() {
        assert_eq!(slugify("Talv Tallinnas"), "talv-tallinnas");
        assert_eq!(slugify("Õun ja Äädikas"), "oun-ja-aadikas");
        assert_eq!(slugify("Žürii šokk"), "zurii-sokk");
    }

    #[test]
    fn cyrillic() {
        assert_eq!(slugify("Привет мир"), "privet-mir");
    }

    #[test]
    fn punctuation_and_spaces_collapse() {
        assert_eq!(slugify("  Hello,   World!! "), "hello-world");
    }

    #[test]
    fn at_sign_matches_framework() {
        assert_eq!(slugify("a@b"), "a-at-b");
    }

    #[test]
    fn empty_and_symbols_only() {
        assert_eq!(slugify(""), "");
        assert_eq!(slugify("!!!"), "");
    }

    #[test]
    fn already_slug_unchanged() {
        assert_eq!(slugify("already-a-slug"), "already-a-slug");
    }
}
