//! Template functions and Inertia props that carry translations to the frontend.

#[cfg(feature = "minijinja")]
pub(crate) use template::register;

#[cfg(feature = "inertia")]
pub use props::inertia_props;

#[cfg(feature = "minijinja")]
mod template {
    use laravel::view::minijinja::value::Kwargs;
    use laravel::view::minijinja::{Environment, Error, Value};

    use crate::locale::with_config;
    use crate::{choice, get, locale};

    pub(crate) fn register(environment: &mut Environment<'static>) {
        environment.add_function("t", translate);
        environment.add_function("locale", locale);
        environment.add_function("locales", || {
            with_config(|config| config.locales.clone()).unwrap_or_default()
        });
        environment.add_function("alternates", || {
            Value::from_serialize(crate::switcher::current_alternates())
        });
    }

    /// `t(key, name=value, ..)`; an integer `count` picks the plural form.
    fn translate(key: String, kwargs: Kwargs) -> Result<String, Error> {
        let mut params = Vec::new();
        let mut count = None;
        for name in kwargs.args().map(str::to_owned).collect::<Vec<_>>() {
            let value: Value = kwargs.get(&name)?;
            if name == "count"
                && let Ok(number) = i64::try_from(value.clone())
            {
                count = Some(number);
            }
            params.push((name, value.to_string()));
        }
        let params: Vec<(&str, String)> = params
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        match count {
            Some(count) => Ok(choice(&key, count, &params)),
            None => Ok(get(&key, &params)),
        }
    }
}

#[cfg(feature = "inertia")]
mod props {
    use laravel::http::Request;
    use laravel::inertia::Props;
    use serde_json::json;

    use crate::catalog::frontend_messages;
    use crate::locale;
    use crate::locale::with_config;

    /// The `lang` prop (`locale`, `fallback_locale`, `locales`, `alternates`, `messages`) for the
    /// current locale. `alternates` is the language switcher's [`alternates`](crate::alternates).
    ///
    /// Return it from `HandleInertiaRequests::share`. The app's Inertia middleware runs after the
    /// package's `resolve_locale`, so the locale is already chosen when `share` runs.
    ///
    /// `messages` holds the current locale's strings over the fallback locale's. Plural entries are
    /// objects keyed by category. Files `routes` and `validation` are never included. With
    /// `LANG_FRONTEND_FILES` empty, every other app file and the flat `{locale}.json` are sent;
    /// otherwise only the listed files, `json` standing for the flat file, and `ns::file` for a
    /// package namespace's file.
    #[must_use]
    pub fn inertia_props(request: &Request) -> Props {
        let Some((fallback, locales, files)) =
            with_config(|c| (c.fallback_locale.clone(), c.locales.clone(), c.frontend_files.clone()))
        else {
            return Props::new();
        };
        let current = locale();
        Props::new().with(
            "lang",
            json!({
                "locale": current,
                "fallback_locale": fallback,
                "locales": locales,
                "alternates": crate::alternates(request),
                "messages": frontend_messages(&current, &fallback, &files),
            }),
        )
    }
}
