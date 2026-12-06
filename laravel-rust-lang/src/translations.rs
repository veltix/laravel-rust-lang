//! A value stored once per locale, such as a post title in every language.

pub mod rules;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::locale::{locale, with_config};

/// A `{locale: text}` map for one translatable field.
///
/// Serializes as a plain JSON object. An empty string counts as missing, so a
/// half-translated record falls back to another language instead of showing
/// nothing. A `null` text, which a blank form field becomes, is left out.
///
/// As an input field, validate it with the rules in [`rules`](crate::rules).
/// Using it as a validated input field, or as a model column, requires this
/// crate's `database` feature (or a `database-*` one), which derives
/// `db::Json`. Without it, `Translations` is a plain serde type: it displays
/// and works in Inertia props and templates, but not as `#[laravel::input]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "database", derive(laravel::db::Json))]
#[serde(transparent)]
pub struct Translations(#[serde(deserialize_with = "without_nulls")] BTreeMap<String, String>);

fn without_nulls<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error> {
    let texts = BTreeMap::<String, Option<String>>::deserialize(deserializer)?;
    Ok(texts
        .into_iter()
        .filter_map(|(locale, text)| Some((locale, text?)))
        .collect())
}

impl Translations {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The text for the current locale, falling back as
    /// [`get_or_fallback_in`](Self::get_or_fallback_in) does.
    #[must_use]
    pub fn get(&self) -> &str {
        self.get_or_fallback_in(&locale())
    }

    /// The text stored for exactly `locale`; an empty string is `None`.
    #[must_use]
    pub fn get_in(&self, locale: &str) -> Option<&str> {
        self.0.get(locale).map(String::as_str).filter(|text| !text.is_empty())
    }

    /// The text for `locale`, else the fallback locale, else the first
    /// non-empty text in `LANG_LOCALES` order, else any non-empty text, else `""`.
    #[must_use]
    pub fn get_or_fallback_in(&self, locale: &str) -> &str {
        if let Some(text) = self.get_in(locale) {
            return text;
        }
        let configured = with_config(|config| {
            let fallback = self.get_in(&config.fallback_locale);
            fallback.or_else(|| config.locales.iter().find_map(|locale| self.get_in(locale)))
        })
        .flatten();
        configured
            .or_else(|| self.0.values().map(String::as_str).find(|text| !text.is_empty()))
            .unwrap_or("")
    }

    pub fn set(&mut self, locale: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.0.insert(locale.into(), value.into());
        self
    }

    #[must_use]
    pub fn with(mut self, locale: impl Into<String>, value: impl Into<String>) -> Self {
        self.set(locale, value);
        self
    }

    /// Whether `locale` has non-empty text.
    #[must_use]
    pub fn has(&self, locale: &str) -> bool {
        self.get_in(locale).is_some()
    }

    /// The locales that have an entry, in key order.
    pub fn locales(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn remove(&mut self, locale: &str) {
        self.0.remove(locale);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(locale, text)| (locale.as_str(), text.as_str()))
    }
}

impl<const N: usize> From<[(&str, &str); N]> for Translations {
    fn from(entries: [(&str, &str); N]) -> Self {
        entries.into_iter().map(|(l, t)| (l.to_owned(), t.to_owned())).collect()
    }
}

impl FromIterator<(String, String)> for Translations {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(entries: I) -> Self {
        Self(entries.into_iter().collect())
    }
}

/// Fills a route parameter, such as `{post:slug}`, with the text in the locale the URL is built
/// for: the [`route!`](crate::route) macro's `locale`, else the current locale. There is no
/// fallback, as a URL in one language must not carry another language's slug; without text in
/// that locale the parameter is empty, and [`route!`](crate::route) fails naming the locale.
impl laravel::url::RouteParam for Translations {
    fn to_route_param(&self) -> String {
        if let Some(text) = self.get_in(&crate::locale::url_locale()) {
            return text.to_owned();
        }
        crate::locale::url_parameter_missing();
        String::new()
    }
}

impl fmt::Display for Translations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.get())
    }
}

/// Query one language of a translatable column, as `Post::title.locale("et").eq("Tere")`.
#[cfg(feature = "database")]
pub trait TranslatedColumn {
    /// The text stored for `locale`, usable anywhere a column expression is.
    fn locale(self, locale: &str) -> laravel::db::Expr;
}

#[cfg(feature = "database")]
impl<M> TranslatedColumn for laravel::model::Column<M, Translations> {
    fn locale(self, locale: &str) -> laravel::db::Expr {
        self.path(locale)
    }
}

#[cfg(feature = "database")]
impl<M> TranslatedColumn for laravel::model::Column<M, Option<Translations>> {
    fn locale(self, locale: &str) -> laravel::db::Expr {
        self.path(locale)
    }
}

#[cfg(test)]
mod tests {
    use super::Translations;

    #[test]
    fn get_uses_current_locale_then_fallback_then_first() {
        // Outside an application the current locale is `en` and there is no config.
        let only_et = Translations::from([("et", "Tere")]);
        assert_eq!(only_et.get(), "Tere");
        assert_eq!(only_et.get_or_fallback_in("en"), "Tere");
        assert_eq!(only_et.get_or_fallback_in("fi"), "Tere");

        let both = Translations::from([("et", "Tere"), ("en", "Hi")]);
        assert_eq!(both.get(), "Hi");
        assert_eq!(both.get_or_fallback_in("et"), "Tere");
        assert_eq!(Translations::new().get(), "");
    }

    #[test]
    fn empty_strings_count_as_missing() {
        let value: Translations = serde_json::from_str(r#"{"et": "", "en": "Hi"}"#).unwrap();
        assert_eq!(value.get_in("et"), None);
        assert!(!value.has("et"));
        assert_eq!(value.get_or_fallback_in("et"), "Hi");
        assert_eq!(value.get_in("en"), Some("Hi"));
        assert_eq!(Translations::from([("en", "")]).get(), "");
    }

    #[test]
    fn serde_round_trip_is_a_plain_object() {
        let value = Translations::from([("et", "Tere"), ("en", "Hi")]);
        let json = serde_json::to_value(&value).unwrap();
        assert_eq!(json, serde_json::json!({"en": "Hi", "et": "Tere"}));
        assert_eq!(serde_json::from_value::<Translations>(json).unwrap(), value);
    }

    #[test]
    fn null_texts_are_left_out() {
        let value: Translations = serde_json::from_str(r#"{"et": "Tere", "en": null}"#).unwrap();
        assert_eq!(value, Translations::from([("et", "Tere")]));
    }

    #[test]
    fn set_and_with_and_remove() {
        let mut value = Translations::new().with("en", "Hi");
        value.set("et", "Tere").set("fi", "Moi");
        assert_eq!(value.locales().collect::<Vec<_>>(), ["en", "et", "fi"]);
        assert_eq!(value.iter().next(), Some(("en", "Hi")));
        value.remove("fi");
        assert!(!value.has("fi"));
        assert_eq!(value.get_in("et"), Some("Tere"));
        let collected: Translations = [("en".to_owned(), "Hi".to_owned())].into_iter().collect();
        assert_eq!(collected.get_in("en"), Some("Hi"));
    }

    #[test]
    fn display_is_get() {
        let value = Translations::from([("en", "Hi")]);
        assert_eq!(value.to_string(), value.get());
    }

    #[test]
    fn outside_app_context_does_not_panic() {
        assert_eq!(Translations::from([("xx", "Hello")]).get(), "Hello");
        assert_eq!(Translations::new().get_or_fallback_in("en"), "");
    }
}
