//! Per-language slugs: generating them, and finding records by them.

#[cfg(feature = "database")]
mod extract;
#[cfg(feature = "database")]
mod generate;

use laravel::str::Str;

#[cfg(feature = "database")]
pub use extract::Localized;
#[cfg(feature = "database")]
pub use generate::{OnUpdate, Sluggable, generate_on_create, generate_on_update, unique_slug};

/// Turns `text` into a URL slug: transliterates to ASCII (`Õun` becomes `oun`, `Привет` becomes
/// `privet`), then applies the framework's `Str::slug`. Empty or symbols-only text yields `""`.
pub fn slugify(text: &str) -> String {
    deunicode::deunicode(text).slug()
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
