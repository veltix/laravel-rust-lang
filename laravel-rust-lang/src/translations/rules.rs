//! Validation rules for a [`Translations`](crate::Translations) input field.
//!
//! ```ignore
//! use laravel_rust_lang::{Translations, rules};
//!
//! #[laravel::input]
//! pub struct StorePost {
//!     #[validate(required, rules::required_default_locale().max_length(255))]
//!     title: Translations,
//! }
//! ```
//!
//! A language's error is keyed by its path, such as `title.en`, so a form shows it next to that
//! language's input. A custom rule can only reject the field it is declared on, so the rule
//! works out each language's message and the field's [`Validate`](laravel::validation::Validate)
//! schema, which visits every configured locale, reports it under the language's key.

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex, PoisonError};

use laravel::validation::{Field, InputObject, InputValue, Rule, RuleError, Rules, ValidationRule};

use crate::locale::with_config;
use crate::names::native_name;
use crate::validation::Templates;

/// Requires text in the default locale (`LANG_DEFAULT_LOCALE`).
#[must_use]
pub fn required_default_locale() -> TranslationRule {
    TranslationRule {
        required: Required::DefaultLocale,
        ..TranslationRule::default()
    }
}

/// Requires text in every locale of `LANG_LOCALES`.
#[must_use]
pub fn required_locales() -> TranslationRule {
    TranslationRule {
        required: Required::EveryLocale,
        ..TranslationRule::default()
    }
}

/// Rejects text in a locale that `LANG_LOCALES` doesn't list. The error is keyed by the field.
#[must_use]
pub fn known_locales() -> TranslationRule {
    TranslationRule {
        known_only: true,
        ..TranslationRule::default()
    }
}

/// Checks each language's text without requiring any, as in `each_locale().max_length(255)`.
#[must_use]
pub fn each_locale() -> TranslationRule {
    TranslationRule::default()
}

/// A rule for a `Translations` field. Build one with [`required_default_locale`],
/// [`required_locales`], [`known_locales`] or [`each_locale`].
///
/// Like other custom rules it skips a missing field, so pair it with `required`.
#[derive(Clone, Debug, Default)]
pub struct TranslationRule {
    required: Required,
    known_only: bool,
    max_length: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Required {
    #[default]
    Nothing,
    DefaultLocale,
    EveryLocale,
}

impl TranslationRule {
    /// Limits each configured language's text to `max` characters.
    #[must_use]
    pub const fn max_length(mut self, max: usize) -> Self {
        self.max_length = Some(max);
        self
    }

    fn requires(&self, locale: &str, default_locale: &str) -> bool {
        match self.required {
            Required::Nothing => false,
            Required::DefaultLocale => locale == default_locale,
            Required::EveryLocale => true,
        }
    }

    fn failure(&self, text: Option<&str>, required: bool) -> Option<(&'static str, Vec<(&'static str, String)>)> {
        match text {
            None if required => Some(("required_locale", Vec::new())),
            Some(text) => {
                let max = self.max_length?;
                (text.chars().count() > max).then(|| ("max_length", vec![("max", max.to_string())]))
            }
            None => None,
        }
    }
}

impl ValidationRule for TranslationRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(InputValue::Object(texts)) = field.value else {
            return Ok(());
        };
        let Some((locales, default_locale)) =
            with_config(|config| (config.locales.clone(), config.default_locale.clone()))
        else {
            return Ok(());
        };
        let current = crate::locale();
        let attribute = label(field, &current);

        let mut messages = BTreeMap::new();
        for locale in &locales {
            let text = texts
                .get(locale)
                .and_then(InputValue::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty());
            let failure = self.failure(text, self.requires(locale, &default_locale));
            let message = failure.map(|(key, mut params)| {
                params.push(("attribute", attribute.clone()));
                params.push(("language", language(locale, &current)));
                message(key, &params)
            });
            messages.insert(locale.clone(), message.into_iter().collect());
        }
        Pending::store(field.input, field.name, messages);

        let unknown: Vec<&str> = texts
            .keys()
            .map(String::as_str)
            .filter(|locale| !locales.iter().any(|known| known == locale))
            .collect();
        if self.known_only && !unknown.is_empty() {
            let params = [("attribute", attribute), ("locales", unknown.join(", "))];
            return Err(RuleError::invalid(message("unknown_locales", &params)));
        }
        Ok(())
    }
}

/// The schema of a `Translations` field: a [`Locale`] rule for each configured locale.
pub(crate) fn per_locale() -> Rules {
    let locales = with_config(|config| config.locales.clone()).unwrap_or_default();
    locales.into_iter().fold(Rules::new(), |rules, locale| {
        rules.field(locale.clone(), [Rule::custom(Locale { locale })])
    })
}

/// Reports the message a [`TranslationRule`] left for one language, under that language's key.
struct Locale {
    locale: String,
}

impl ValidationRule for Locale {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(path) = field
            .name
            .strip_suffix(self.locale.as_str())
            .and_then(|path| path.strip_suffix('.'))
        else {
            return Ok(());
        };
        match Pending::take(field.input, path, &self.locale) {
            Some(message) => Err(RuleError::invalid(message)),
            None => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// Messages a [`TranslationRule`] left for the [`Locale`] rules that validation runs next, keyed
/// by the input being validated and the field's path. Each `Locale` rule takes its language's
/// messages, so an entry lasts only from a field's rules to its languages.
struct Pending;

type Messages = BTreeMap<String, Vec<String>>;

static PENDING: LazyLock<Mutex<HashMap<(usize, String), Messages>>> = LazyLock::new(Mutex::default);

impl Pending {
    fn key(input: &InputObject, path: &str) -> (usize, String) {
        (std::ptr::from_ref(input) as usize, path.to_owned())
    }

    fn store(input: &InputObject, path: &str, messages: Messages) {
        let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = pending.entry(Self::key(input, path)).or_default();
        for (locale, found) in messages {
            let existing = entry.entry(locale).or_default();
            for message in found {
                if !existing.contains(&message) {
                    existing.push(message);
                }
            }
        }
    }

    fn take(input: &InputObject, path: &str, locale: &str) -> Option<String> {
        let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
        let key = Self::key(input, path);
        let entry = pending.get_mut(&key)?;
        let found = entry.remove(locale);
        if entry.is_empty() {
            pending.remove(&key);
        }
        found?.into_iter().next()
    }
}

/// The field's label in `locale`: the application's `validation.attributes` entry, else the
/// field's own label or its name in words.
fn label(field: &Field<'_>, locale: &str) -> String {
    Templates::for_locale(locale)
        .attribute(field.name)
        .map_or_else(|| field.label(), str::to_owned)
}

/// A language's own name. Estonian writes language names in lower case.
fn language(locale: &str, current: &str) -> String {
    let name = native_name(locale);
    if current.split(['-', '_']).next() == Some("et") {
        name.to_lowercase()
    } else {
        name
    }
}

/// The application's `translations.{key}` (what `lang:publish` writes), else the package's.
fn message(key: &str, params: &[(&str, String)]) -> String {
    let app = format!("translations.{key}");
    let key = if crate::has(&app) {
        app
    } else {
        format!("laravel_rust_lang::translations.{key}")
    };
    crate::get(&key, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_messages_are_taken_once_per_language() {
        let input = InputObject::new();
        let messages = |text: &str| -> Messages {
            [("en".to_owned(), vec![text.to_owned()]), ("et".to_owned(), Vec::new())].into()
        };
        Pending::store(&input, "title", messages("Missing"));
        Pending::store(&input, "title", messages("Missing"));

        assert_eq!(Pending::take(&input, "title", "en").as_deref(), Some("Missing"));
        assert_eq!(Pending::take(&input, "title", "en"), None);
        assert_eq!(Pending::take(&input, "title", "et"), None);
        let key = Pending::key(&input, "title");
        assert!(!PENDING.lock().unwrap().contains_key(&key));
    }

    #[test]
    fn estonian_lower_cases_language_names() {
        assert_eq!(language("et", "et"), "eesti");
        assert_eq!(language("en", "et-EE"), "english");
        assert_eq!(language("et", "en"), "Eesti");
    }
}
