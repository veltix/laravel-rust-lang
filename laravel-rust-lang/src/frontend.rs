//! Template functions and Inertia props that carry translations to the frontend.

#[cfg(feature = "minijinja")]
pub(crate) use template::register;

#[cfg(feature = "inertia")]
pub use props::inertia_props;

#[cfg(feature = "minijinja")]
mod template {
    use laravel::view::minijinja::value::{Kwargs, Rest, ValueKind};
    use laravel::view::minijinja::{Environment, Error, ErrorKind, State, Value};

    use crate::locale::with_config;
    use crate::{Translations, choice, get, locale};

    pub(crate) fn register(environment: &mut Environment<'static>) {
        environment.add_function("t", translate);
        environment.add_function("locale", locale);
        environment.add_function("locales", || {
            with_config(|config| config.locales.clone()).unwrap_or_default()
        });
        environment.add_filter("translated", translated);
        environment.add_function("alternates", || {
            Value::from_serialize(crate::switcher::current_alternates())
        });

        // The framework's own `route` is registered before this runs.
        let builtin = environment
            .globals()
            .find_map(|(name, value)| (name == "route").then_some(value));
        match builtin {
            Some(builtin) => environment.add_function(
                "route",
                move |state: &State, name: String, args: Rest<Value>, kwargs: Kwargs| {
                    route(&builtin, state, &name, &args, kwargs)
                },
            ),
            // The built-in can't be delegated to, so leave `route()` alone.
            None => environment.add_function("lroute", |name: String, args: Rest<Value>, kwargs: Kwargs| {
                localized_route(&name, &args, &kwargs)?.ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidOperation,
                        format!("no localized route's handler is `{name}`"),
                    )
                })
            }),
        }
    }

    /// `route(name, *params, locale=.., **named)`: a localized route's URL in the current locale
    /// or `locale`; any other route is the framework's.
    fn route(builtin: &Value, state: &State, name: &str, args: &[Value], kwargs: Kwargs) -> Result<String, Error> {
        if let Some(url) = localized_route(name, args, &kwargs)? {
            return Ok(url);
        }
        let mut original = args.to_vec();
        original.insert(0, Value::from(name));
        original.push(Value::from(kwargs));
        Ok(builtin.call(state, &original)?.to_string())
    }

    /// The URL when `name` is a localized handler, `None` for any other name.
    fn localized_route(name: &str, args: &[Value], kwargs: &Kwargs) -> Result<Option<String>, Error> {
        let invalid = |message: String| Error::new(ErrorKind::InvalidOperation, message);
        let Some(handler) = crate::routing::registry::handler_named(name).map_err(invalid)? else {
            return Ok(None);
        };
        let placeholders = crate::routing::registry::placeholders(handler);
        let field_of = |name: Option<&str>, position: Option<usize>| {
            let placeholder = match (name, position) {
                (Some(name), _) => placeholders.iter().find(|(placeholder, _)| placeholder == name),
                (None, Some(position)) => placeholders.get(position),
                (None, None) => None,
            };
            placeholder.and_then(|(_, field)| field.clone())
        };
        let mut chosen = None;
        let mut values = Vec::new();
        for key in kwargs.args().map(str::to_owned).collect::<Vec<_>>() {
            let value: Value = kwargs.get(&key)?;
            if key == "locale" {
                chosen = Some(value.to_string());
            } else {
                values.push((key, value));
            }
        }
        let locale = chosen.unwrap_or_else(locale);
        let mut positional = Vec::new();
        for (position, value) in args.iter().enumerate() {
            positional.push(param(value, field_of(None, Some(position)).as_deref(), &locale)?);
        }
        let mut named = Vec::new();
        for (key, value) in values {
            let value = param(&value, field_of(Some(&key), None).as_deref(), &locale)?;
            named.push((key, value));
        }
        // Positional values fill the placeholders in order, and the named ones fill by name
        // or else make the query string.
        if !positional.is_empty() && !named.is_empty() {
            let mut filled = Vec::new();
            for (position, value) in positional.drain(..).enumerate() {
                let (name, _) = placeholders
                    .get(position)
                    .ok_or_else(|| invalid(format!("`{name}` has no parameter at position {}", position + 1)))?;
                filled.push((name.clone(), value));
            }
            named.splice(0..0, filled);
        }
        let index = crate::routing::registry::locale_index(&locale)
            .ok_or_else(|| invalid(format!("`{locale}` is not a supported locale")))?;
        crate::routing::registry::url_for_strings(handler, index, positional, named)
            .map(Some)
            .map_err(|error| invalid(error.to_string()))
    }

    /// A route parameter from a template: a string, a number, or a map, whose `field` (default
    /// `id`) fills the placeholder. A field that is itself a `{locale: text}` map, such as a
    /// translated slug, fills it with the text in `locale`, without falling back.
    fn param(value: &Value, field: Option<&str>, locale: &str) -> Result<String, Error> {
        let invalid = |message: String| Error::new(ErrorKind::InvalidOperation, message);
        match value.kind() {
            ValueKind::String | ValueKind::Number => Ok(value.to_string()),
            ValueKind::Map => {
                let field = field.unwrap_or("id");
                let found = value.get_attr(field).ok().filter(|found| !found.is_undefined());
                match found {
                    Some(found) if matches!(found.kind(), ValueKind::String | ValueKind::Number) => {
                        Ok(found.to_string())
                    }
                    Some(found) if found.kind() == ValueKind::Map => found
                        .get_item(&Value::from(locale))
                        .ok()
                        .filter(|text| text.kind() == ValueKind::String && text.as_str() != Some(""))
                        .map(|text| text.to_string())
                        .ok_or_else(|| invalid(format!("the route parameter's `{field}` has no value in `{locale}`"))),
                    _ => Err(invalid(format!(
                        "a route parameter given a map uses its `{field}`, which this one doesn't have"
                    ))),
                }
            }
            kind => Err(invalid(format!(
                "a route parameter must be a string, a number or a map with an `id`, not {kind}"
            ))),
        }
    }

    /// `{{ post.title|translated }}`: a `{locale: text}` object in the current locale, falling back
    /// as [`Translations::get`](crate::Translations::get) does. Any other value is shown as is.
    fn translated(value: Value) -> String {
        if value.is_undefined() || value.is_none() {
            return String::new();
        }
        if value.kind() != ValueKind::Map {
            return value.to_string();
        }
        let texts: Translations = value
            .try_iter()
            .into_iter()
            .flatten()
            .filter_map(|locale| {
                let text = value.get_item(&locale).ok()?;
                Some((locale.as_str()?.to_owned(), text.as_str()?.to_owned()))
            })
            .collect();
        texts.get().to_owned()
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
    use laravel::inertia::{self, Props};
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
        let messages = frontend_messages(&current, &fallback, &files);
        let alternates = crate::alternates(request);
        // Lazy, so the switcher sees the slugs `Localized` found while the handler ran.
        Props::new().with(
            "lang",
            inertia::lazy(async move || {
                let alternates = crate::switcher::published_alternates().unwrap_or(alternates);
                json!({
                    "locale": current,
                    "fallback_locale": fallback,
                    "locales": locales,
                    "alternates": alternates,
                    "messages": messages,
                })
            }),
        )
    }
}
