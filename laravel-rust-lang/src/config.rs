use std::collections::BTreeMap;

use laravel::config::Section;

use crate::routing::registry::MAX_LOCALES;

#[derive(Debug, Clone, Section)]
pub struct LangConfig {
    /// The locale used when a request does not choose one.
    #[env("LANG_DEFAULT_LOCALE", default = "en")]
    pub default_locale: String,

    /// Every locale the application supports.
    #[env("LANG_LOCALES", separator = ",", default = vec!["en".to_owned()])]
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

    /// `locale=host` pairs serving each locale from its own domain; empty means path-prefix mode.
    #[env("LANG_DOMAINS", separator = ",")]
    pub domains: Vec<String>,
}

impl LangConfig {
    #[must_use]
    pub fn supports(&self, locale: &str) -> bool {
        self.locales.iter().any(|supported| supported == locale)
    }

    /// Whether each locale is served from its own domain.
    #[must_use]
    pub fn domain_mode(&self) -> bool {
        self.domain_pairs().next().is_some()
    }

    /// The configured `locale -> host` pairs.
    #[must_use]
    pub fn domains(&self) -> BTreeMap<&str, &str> {
        self.domain_entries().collect()
    }

    /// The host configured for `locale`, as written in `LANG_DOMAINS`.
    #[must_use]
    pub fn domain_of(&self, locale: &str) -> Option<&str> {
        self.domain_entries()
            .find(|(entry, _)| *entry == locale)
            .map(|(_, host)| host)
    }

    /// The locale served from `host`, ignoring case and a default port.
    #[must_use]
    pub fn locale_of_host(&self, host: &str) -> Option<&str> {
        let host = canonical_host(host);
        self.domain_entries()
            .find(|(_, entry)| canonical_host(entry) == host)
            .map(|(locale, _)| locale)
    }

    /// The domain a locale's routes are registered on: its host in lowercase, without a port,
    /// which a route's domain can't have.
    pub(crate) fn route_domain(&self, locale: &str) -> Option<String> {
        let host = self.domain_of(locale)?.to_ascii_lowercase();
        Some(host.split(':').next().unwrap_or_default().to_owned())
    }

    /// The non-empty `LANG_DOMAINS` entries: an empty value or a trailing comma adds none.
    fn domain_pairs(&self) -> impl Iterator<Item = &String> {
        self.domains.iter().filter(|pair| !pair.trim().is_empty())
    }

    fn domain_entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.domain_pairs().filter_map(|pair| {
            let (locale, host) = pair.split_once('=')?;
            Some((locale.trim(), host.trim()))
        })
    }

    fn validate_domains(&self) -> Result<(), String> {
        if !self.domain_mode() {
            return Ok(());
        }
        let mut seen_locales: Vec<&str> = Vec::new();
        let mut seen_hosts: Vec<String> = Vec::new();
        for pair in self.domain_pairs() {
            let Some((locale, host)) = pair.split_once('=') else {
                return Err(format!("LANG_DOMAINS entry `{pair}` must look like `locale=host`."));
            };
            let (locale, host) = (locale.trim(), host.trim());
            if !self.supports(locale) {
                return Err(format!(
                    "LANG_DOMAINS lists a domain for `{locale}`, which is not in LANG_LOCALES."
                ));
            }
            if !valid_host(host) {
                return Err(format!(
                    "The domain `{host}` for `{locale}` in LANG_DOMAINS must be a bare host or `host:port`."
                ));
            }
            if seen_locales.contains(&locale) {
                return Err(format!("LANG_DOMAINS lists `{locale}` more than once."));
            }
            let canonical = canonical_host(host);
            if seen_hosts.contains(&canonical) {
                return Err(format!("LANG_DOMAINS uses the domain `{host}` more than once."));
            }
            seen_locales.push(locale);
            seen_hosts.push(canonical);
        }
        if let Some(missing) = self
            .locales
            .iter()
            .find(|locale| !seen_locales.contains(&locale.as_str()))
        {
            return Err(format!("LANG_DOMAINS has no domain for the locale `{missing}`."));
        }
        Ok(())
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
        self.validate_domains()
    }
}

fn canonical_host(host: &str) -> String {
    let host = host.to_ascii_lowercase();
    match host.strip_suffix(":443").or_else(|| host.strip_suffix(":80")) {
        Some(bare) => bare.to_owned(),
        None => host,
    }
}

fn valid_host(host: &str) -> bool {
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let name_ok = !name.is_empty()
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    let port_ok = port.is_none_or(|p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit()));
    name_ok && port_ok
}
