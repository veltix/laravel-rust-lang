use laravel::config::Section;

use crate::routing::registry::MAX_LOCALES;

#[derive(Debug, Clone, Section)]
pub struct LangConfig {
    /// The locale used when a request does not choose one.
    #[env("LANG_DEFAULT_LOCALE", default = "et")]
    pub default_locale: String,

    /// Every locale the application supports.
    #[env("LANG_LOCALES", separator = ",", default = vec!["et".to_owned(), "en".to_owned()])]
    pub locales: Vec<String>,

    /// The locale consulted when a key is missing in the current one.
    #[env("LANG_FALLBACK_LOCALE", default = "en")]
    pub fallback_locale: String,

    /// Whether the default locale also gets a URL prefix.
    #[env("LANG_PREFIX_DEFAULT_LOCALE", default = false)]
    pub prefix_default_locale: bool,

    /// Whether `/` redirects to the detected locale.
    #[env("LANG_DETECT_ON_ROOT", default = true)]
    pub detect_on_root: bool,

    /// App files sent to the frontend; empty means all except `routes` and `validation`.
    #[env("LANG_FRONTEND_FILES", separator = ",")]
    pub frontend_files: Vec<String>,
}

impl LangConfig {
    #[must_use]
    pub fn supports(&self, locale: &str) -> bool {
        self.locales.iter().any(|supported| supported == locale)
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.locales.is_empty() {
            return Err("LANG_LOCALES must list at least one locale".into());
        }
        if self.locales.len() > MAX_LOCALES {
            return Err(format!(
                "LANG_LOCALES lists {} locales; laravel-rust-lang supports at most {MAX_LOCALES}.",
                self.locales.len()
            ));
        }
        for (index, locale) in self.locales.iter().enumerate() {
            if locale.is_empty() {
                return Err("LANG_LOCALES lists an empty locale.".into());
            }
            if locale.contains('/') {
                return Err(format!("The locale `{locale}` in LANG_LOCALES can't contain `/`."));
            }
            if self.locales[..index].contains(locale) {
                return Err(format!("LANG_LOCALES lists `{locale}` more than once."));
            }
        }
        for (setting, locale) in [("default", &self.default_locale), ("fallback", &self.fallback_locale)] {
            if !self.supports(locale) {
                return Err(format!(
                    "The {setting} locale `{locale}` is not listed in LANG_LOCALES."
                ));
            }
        }
        Ok(())
    }
}
