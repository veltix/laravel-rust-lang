//! Validation rules for a [`Translations`](crate::Translations) input field.
//!
//! The rules in `#[validate(...)]` check the whole field and report one error under its key,
//! naming the languages that failed:
//!
//! ```no_run
//! use laravel::validation::Valid;
//! use laravel_rust_lang::rules;
//! use laravel_rust_lang::Translations;
//!
//! #[laravel::input]
//! #[validate(anyone)]
//! pub struct StorePost {
//!     #[validate(required, rules::required_locales().max_length(255), rules::known_locales())]
//!     title: Translations,
//! }
//!
//! async fn store(Valid(_input): Valid<StorePost>) {}
//! ```
//!
//! To show each language's error next to its own input, under keys such as `title.en`, add the
//! rules from the request with [`per_locale`] instead of the field's own language rules:
//!
//! ```no_run
//! use laravel::prelude::*;
//! use laravel::validation::{Rules, ValidatesRequest};
//! use laravel_rust_lang::rules::{self, LocaleRule};
//! use laravel_rust_lang::Translations;
//!
//! #[laravel::input]
//! pub struct StorePostPerLanguage {
//!     #[validate(required, rules::known_locales())]
//!     title: Translations,
//! }
//!
//! impl ValidatesRequest for StorePostPerLanguage {
//!     async fn authorize(_request: &Request) -> laravel::Result<bool> {
//!         Ok(true)
//!     }
//!
//!     async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
//!         Ok(rules::per_locale(rules, "title", LocaleRule::new().required_default().max_length(255)))
//!     }
//! }
//! ```

use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, ValidationRule};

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

/// Rejects text in a locale that `LANG_LOCALES` doesn't list.
#[must_use]
pub fn known_locales() -> TranslationRule {
    TranslationRule {
        known_only: true,
        ..TranslationRule::default()
    }
}

/// Limits each configured language's text to `max` characters.
#[must_use]
pub fn max_length(max: usize) -> TranslationRule {
    TranslationRule::default().max_length(max)
}

/// A rule for a whole `Translations` field, reporting one error under the field's key. Build one
/// with [`required_default_locale`], [`required_locales`], [`known_locales`] or [`max_length`].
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

impl Required {
    fn applies_to(self, locale: &str, default_locale: &str) -> bool {
        match self {
            Self::Nothing => false,
            Self::DefaultLocale => locale == default_locale,
            Self::EveryLocale => true,
        }
    }
}

impl TranslationRule {
    /// Also limits each configured language's text to `max` characters.
    #[must_use]
    pub const fn max_length(mut self, max: usize) -> Self {
        self.max_length = Some(max);
        self
    }
}

impl ValidationRule for TranslationRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(InputValue::Object(texts)) = field.value else {
            return Ok(());
        };
        let Some((locales, default_locale)) = configured() else {
            return Err(RuleError::invalid(NOT_REGISTERED));
        };
        let current = crate::locale();
        let attribute = || label(field.name, field, &current);

        let missing: Vec<&str> = locales
            .iter()
            .filter(|locale| self.required.applies_to(locale, &default_locale) && text(texts.get(*locale)).is_none())
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            let params = [("attribute", attribute()), ("languages", languages(&missing))];
            return Err(RuleError::invalid(message("required_locales", &params)));
        }

        if let Some(max) = self.max_length {
            let too_long: Vec<&str> = locales
                .iter()
                .filter(|locale| text(texts.get(*locale)).is_some_and(|text| text.chars().count() > max))
                .map(String::as_str)
                .collect();
            if !too_long.is_empty() {
                let params = [
                    ("attribute", attribute()),
                    ("max", max.to_string()),
                    ("languages", languages(&too_long)),
                ];
                return Err(RuleError::invalid(message("max_length_locales", &params)));
            }
        }

        if self.known_only {
            let unknown: Vec<&str> = texts
                .keys()
                .map(String::as_str)
                .filter(|locale| !locales.iter().any(|known| known == locale))
                .collect();
            if !unknown.is_empty() {
                let params = [("attribute", attribute()), ("locales", unknown.join(", "))];
                return Err(RuleError::invalid(message("unknown_locales", &params)));
            }
        }
        Ok(())
    }
}

/// Adds `rule` for each configured locale of the `Translations` field `field`, so each language
/// reports its error under its own key, such as `title.en`. Call it from
/// `ValidatesRequest::rules`.
#[must_use]
pub fn per_locale(rules: Rules, field: &str, rule: LocaleRule) -> Rules {
    let Some((locales, default_locale)) = configured() else {
        return rules.field(field, [Rule::custom(NotRegistered)]);
    };
    locales.into_iter().fold(rules, |rules, locale| {
        let required = rule.required.applies_to(&locale, &default_locale);
        let check = LanguageCheck {
            path: field.to_owned(),
            locale: locale.clone(),
            required,
            max_length: rule.max_length,
        };
        rules.field(format!("{field}.{locale}"), [Rule::custom(check)])
    })
}

/// What [`per_locale`] checks in each language.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocaleRule {
    required: Required,
    max_length: Option<usize>,
}

impl LocaleRule {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            required: Required::Nothing,
            max_length: None,
        }
    }

    /// Requires text in every configured locale.
    #[must_use]
    pub const fn required(mut self) -> Self {
        self.required = Required::EveryLocale;
        self
    }

    /// Requires text in the default locale.
    #[must_use]
    pub const fn required_default(mut self) -> Self {
        self.required = Required::DefaultLocale;
        self
    }

    /// Limits each language's text to `max` characters.
    #[must_use]
    pub const fn max_length(mut self, max: usize) -> Self {
        self.max_length = Some(max);
        self
    }
}

/// One language of a `Translations` field, added by [`per_locale`].
struct LanguageCheck {
    path: String,
    locale: String,
    required: bool,
    max_length: Option<usize>,
}

impl ValidationRule for LanguageCheck {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let current = crate::locale();
        let params = |extra: Option<(&'static str, String)>| {
            let mut params = vec![
                ("attribute", label(&self.path, field, &current)),
                ("language", language(&self.locale)),
            ];
            params.extend(extra);
            params
        };
        match text(field.value) {
            None if self.required => Err(RuleError::invalid(message("required_locale", &params(None)))),
            Some(text) if self.max_length.is_some_and(|max| text.chars().count() > max) => {
                let max = self.max_length.unwrap_or_default().to_string();
                Err(RuleError::invalid(message("max_length", &params(Some(("max", max))))))
            }
            _ => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// Without the provider the locales are unknown, so a rule fails instead of passing everything.
const NOT_REGISTERED: &str = "laravel-rust-lang: LangServiceProvider is not registered";

/// Added by [`per_locale`] when the provider isn't registered.
struct NotRegistered;

impl ValidationRule for NotRegistered {
    async fn validate(&self, _field: &Field<'_>) -> Result<(), RuleError> {
        Err(RuleError::invalid(NOT_REGISTERED))
    }

    fn implicit(&self) -> bool {
        true
    }
}

fn configured() -> Option<(Vec<String>, String)> {
    with_config(|config| (config.locales.clone(), config.default_locale.clone()))
}

/// A language's text, unless it is missing, `null` or blank.
fn text(value: Option<&InputValue>) -> Option<&str> {
    value
        .and_then(InputValue::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// The label of the field at `path` in `locale`: the application's `validation.attributes`
/// entry, else the field's own label or its name in words.
fn label(path: &str, field: &Field<'_>, locale: &str) -> String {
    Templates::for_locale(locale)
        .attribute(path)
        .map_or_else(|| field.other_label(path), str::to_owned)
}

/// The languages' names, as in "English, Finnish and Estonian".
fn languages(locales: &[&str]) -> String {
    let mut names: Vec<String> = locales.iter().map(|locale| language(locale)).collect();
    let Some(last) = names.pop() else {
        return String::new();
    };
    if names.is_empty() {
        return last;
    }
    format!("{} {} {last}", names.join(", "), message("and", &[]))
}

/// The language's name from `translations.languages`, else its own name.
fn language(locale: &str) -> String {
    let key = format!("languages.{locale}");
    if translated(&key) {
        message(&key, &[])
    } else {
        native_name(locale)
    }
}

fn translated(key: &str) -> bool {
    crate::has(&format!("translations.{key}")) || crate::has(&format!("laravel_rust_lang::translations.{key}"))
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
