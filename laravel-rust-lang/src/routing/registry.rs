//! What [`localized`](super::LocalizedRoutes::localized) registered: each handler's URI per
//! locale, and how to build its URLs. Process-wide, since one application runs per process.

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use laravel::context::Context;
use laravel::routing::RouteHandler;
use laravel::url::__private::{box_param, positional as positional_params};
use percent_encoding::percent_decode_str;

use crate::slug::FoundSlugs;

/// Locale indexes are const generics on [`Variant`](super::Variant), so their number is fixed.
pub(crate) const MAX_LOCALES: usize = 16;

/// Runs `$body` with `$n` bound to `$index` as a `const usize`, for `$index` below
/// [`MAX_LOCALES`], else `$otherwise`.
macro_rules! dispatch_locale_index {
    ($index:expr, $n:ident => $body:expr, _ => $otherwise:expr $(,)?) => {
        $crate::routing::registry::dispatch_locale_index!(
            @arms $index, $n, $body, $otherwise; 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15
        )
    };
    (@arms $index:expr, $n:ident, $body:expr, $otherwise:expr; $($i:literal)*) => {
        match $index {
            $($i => {
                const $n: usize = $i;
                $body
            })*
            _ => $otherwise,
        }
    };
}
pub(crate) use dispatch_locale_index;

/// Which registration a URI pattern belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LocaleMatch {
    /// A locale's own URL.
    Locale(String),
    /// The canonical URL, which is also this locale's URL.
    Shared(String),
    /// The canonical URL, which no locale shares.
    Canonical,
}

/// Where `localized` registered a handler in a locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocaleRoute {
    pub(crate) locale: String,
    /// The URI pattern.
    pub(crate) uri: String,
    /// The route's domain in domain mode, as the framework stores it.
    pub(crate) domain: Option<String>,
}

impl LocaleRoute {
    /// Whether the locale serves the canonical registration rather than a `Variant` of its own.
    fn shares(&self, canonical: &str) -> bool {
        self.domain.is_none() && self.uri == canonical
    }
}

/// A URI pattern on a domain, `None` for a route on any host.
type PatternKey = (Option<String>, String);

/// Builds a handler's URL for a locale index from positional or named string parameters.
pub(crate) type Builder = Arc<dyn Fn(usize, &[String], &[(String, String)]) -> laravel::Result<String> + Send + Sync>;

struct Localized {
    /// `type_name` of the handler, which is what the framework names routes by.
    #[cfg_attr(
        not(feature = "minijinja"),
        expect(dead_code, reason = "only template `route()` looks handlers up by name")
    )]
    name: &'static str,
    canonical: String,
    /// In `LANG_LOCALES` order.
    routes: Vec<LocaleRoute>,
    build: Builder,
}

#[derive(Default)]
struct Registry {
    handlers: HashMap<TypeId, Localized>,
    patterns: HashMap<PatternKey, (TypeId, LocaleMatch)>,
    /// Every registration with the application that made it, which `handlers` and `patterns`
    /// don't keep when several applications share the process, as tests do.
    registrations: Vec<Recorded>,
}

#[derive(Clone)]
struct Recorded {
    application: u64,
    handler: TypeId,
    name: &'static str,
    canonical: String,
    routes: Vec<LocaleRoute>,
    build: Builder,
}

static REGISTRY: LazyLock<RwLock<Registry>> = LazyLock::new(RwLock::default);

fn read<R>(f: impl FnOnce(&Registry) -> R) -> R {
    f(&REGISTRY.read().unwrap_or_else(PoisonError::into_inner))
}

/// Records a localized route. A pattern already recorded, such as a `POST` route on a `GET`
/// route's URI, keeps its first handler.
pub(crate) fn record(handler: TypeId, name: &'static str, canonical: &str, routes: Vec<LocaleRoute>, build: Builder) {
    let mut registry = REGISTRY.write().unwrap_or_else(PoisonError::into_inner);
    registry.registrations.push(Recorded {
        application: crate::routing::localized::application(),
        handler,
        name,
        canonical: canonical.to_owned(),
        routes: routes.clone(),
        build: Arc::clone(&build),
    });
    for route in &routes {
        let found = if route.shares(canonical) {
            LocaleMatch::Shared(route.locale.clone())
        } else {
            LocaleMatch::Locale(route.locale.clone())
        };
        registry
            .patterns
            .entry((route.domain.clone(), route.uri.clone()))
            .or_insert((handler, found));
    }
    registry
        .patterns
        .entry((None, canonical.to_owned()))
        .or_insert((handler, LocaleMatch::Canonical));
    registry.handlers.entry(handler).or_insert(Localized {
        name,
        canonical: canonical.to_owned(),
        routes,
        build,
    });
}

/// Checks the localized routes that `application` registered against the routes the framework
/// serves.
///
/// # Errors
///
/// Names a handler that two localized routes share, since a handler has one set of URLs, and a
/// localized route that an enclosing `prefix` group moved off its URI.
pub(crate) fn check(application: u64) -> Result<(), String> {
    let ours: Vec<Recorded> = read(|registry| {
        let mut seen: Vec<&Recorded> = Vec::new();
        let mut ours = Vec::new();
        for found in registry
            .registrations
            .iter()
            .filter(|found| found.application == application)
        {
            match seen.iter().find(|before| before.handler == found.handler) {
                Some(before) if before.canonical != found.canonical => {
                    return Err(format!(
                        "laravel-rust-lang: `{}` is the handler of two localized routes, `{}` and `{}`: give each route its own handler function",
                        found.name, before.canonical, found.canonical
                    ));
                }
                Some(_) => continue,
                None => seen.push(found),
            }
            ours.push(found.clone());
        }
        Ok(ours)
    })?;

    let base = path_of(&laravel::url::to("/"));
    for Recorded {
        name, routes, build, ..
    } in ours
    {
        for (index, LocaleRoute { locale, uri, domain }) in routes.iter().enumerate() {
            let (positional, expected) = filled(uri);
            let url = build_with_domain(&build, index, positional)
                .map_err(|error| format!("laravel-rust-lang: can't build the `{locale}` URL of `{name}`: {error}"))?;
            let served = percent_decode_str(&path_of(&url)).decode_utf8_lossy().into_owned();
            // A domain route's URL has the domain's root, not `APP_URL`'s path.
            let (expected, served, groups) = match domain {
                Some(domain) => (
                    format!("{domain}{expected}"),
                    format!("{}{served}", host_of(&url)),
                    "a prefix or domain group",
                ),
                None => (
                    format!("{}{expected}", base.trim_end_matches('/')),
                    served,
                    "a prefix group",
                ),
            };
            if served.trim_end_matches('/') != expected.trim_end_matches('/') {
                return Err(format!(
                    "laravel-rust-lang: localized() can't be used inside {groups}: `{name}` was registered at `{}{uri}` but is served at `{served}`",
                    domain.as_deref().unwrap_or_default()
                ));
            }
        }
    }
    Ok(())
}

/// Most parameters a route's domain, such as `{account}.example.com`, is checked with.
const MAX_DOMAIN_PARAMETERS: usize = 8;

/// Builds a URL from the URI's `positional` values. The registry doesn't know the route's domain,
/// whose parameters take positional values before the path's, so each try fills one more domain
/// parameter, until the count fits. Every value is the same, so the order doesn't matter.
fn build_with_domain(build: &Builder, index: usize, mut positional: Vec<String>) -> laravel::Result<String> {
    let first = build(index, &positional, &[]);
    if first.is_ok() {
        return first;
    }
    for _ in 0..MAX_DOMAIN_PARAMETERS {
        positional.push("x".to_owned());
        if let Ok(url) = build(index, &positional, &[]) {
            return Ok(url);
        }
    }
    first
}

/// A URI with each placeholder filled in, wherever it sits in a segment: the values in order,
/// and the path the framework builds. `{{` and `}}` are literal braces.
fn filled(uri: &str) -> (Vec<String>, String) {
    let mut values = Vec::new();
    let mut path = String::new();
    let mut chars = uri.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                path.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                path.push('}');
            }
            '{' => {
                for inner in chars.by_ref() {
                    if inner == '}' {
                        break;
                    }
                }
                values.push("x".to_owned());
                path.push('x');
            }
            _ => path.push(c),
        }
    }
    (values, path)
}

/// The host of an absolute URL, in lowercase and without its port.
fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.split(':').next().unwrap_or_default().to_ascii_lowercase()
}

/// The path of an absolute URL, without its query or fragment.
fn path_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = rest.find('/').map_or("", |start| &rest[start..]);
    path.split(['?', '#']).next().unwrap_or_default().to_owned()
}

/// The localized handler a template's `route("..")` name means, by the framework's naming rule:
/// the handler's whole path, or an end of it that starts right after a `::`. `Ok(None)` when no
/// localized handler has the name.
///
/// # Errors
///
/// Names the candidates when several localized handlers have the name.
#[cfg(feature = "minijinja")]
pub(crate) fn handler_named(name: &str) -> Result<Option<TypeId>, String> {
    let ends_with =
        |handler: &str| handler == name || handler.strip_suffix(name).is_some_and(|parent| parent.ends_with("::"));
    let mut found: Vec<(&'static str, TypeId)> = read(|registry| {
        registry
            .handlers
            .iter()
            .filter(|(_, localized)| ends_with(localized.name))
            .map(|(id, localized)| (localized.name, *id))
            .collect()
    });
    found.sort_unstable();
    match found.as_slice() {
        [] => Ok(None),
        [(_, id)] => Ok(Some(*id)),
        _ => Err(format!(
            "`{name}` could be the handler of more than one route: name more of its path, such as {}",
            found
                .iter()
                .map(|(name, _)| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(" or ")
        )),
    }
}

/// A handler's URI placeholders in order, each as its name and the field it names, as
/// `{post:slug}` does. Wildcards and optional markers are dropped from the name.
#[cfg(feature = "minijinja")]
pub(crate) fn placeholders(handler: TypeId) -> Vec<(String, Option<String>)> {
    read(|registry| {
        let Some(found) = registry.handlers.get(&handler) else {
            return Vec::new();
        };
        found
            .canonical
            .split('/')
            .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
            .map(|placeholder| {
                let placeholder = placeholder.trim_start_matches('*').trim_end_matches('?');
                match placeholder.split_once(':') {
                    Some((name, field)) => (name.to_owned(), Some(field.to_owned())),
                    None => (placeholder.to_owned(), None),
                }
            })
            .collect()
    })
}

/// Which registration serves a localized handler in a locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Registration {
    /// The handler itself, at the canonical URI the locale shares.
    Canonical,
    /// `Variant<H, N>` with `N` the locale's index.
    Variant(usize),
}

/// How a handler is localized in `locale`: `None` when `localized` didn't register the handler,
/// `Some(None)` when it has no URL in that locale.
pub(crate) fn registration(handler: TypeId, locale: &str) -> Option<Option<Registration>> {
    read(|registry| {
        let found = registry.handlers.get(&handler)?;
        Some(
            found
                .routes
                .iter()
                .position(|route| route.locale == locale)
                .map(|index| {
                    if found.routes[index].shares(&found.canonical) {
                        Registration::Canonical
                    } else {
                        Registration::Variant(index)
                    }
                }),
        )
    })
}

/// The URI pattern a localized handler has in `locale`.
#[cfg(test)]
pub(crate) fn uri(handler: TypeId, locale: &str) -> Option<String> {
    read(|registry| {
        registry
            .handlers
            .get(&handler)?
            .routes
            .iter()
            .find(|route| route.locale == locale)
            .map(|route| route.uri.clone())
    })
}

/// Whether a matched route's domain and pattern are a locale's URL or the canonical one. `None`
/// for routes outside `localized`.
pub(crate) fn locale_of(domain: Option<&str>, uri_pattern: &str) -> Option<LocaleMatch> {
    read(|registry| {
        registry
            .patterns
            .get(&(domain.map(str::to_owned), uri_pattern.to_owned()))
            .map(|(_, found)| found.clone())
    })
}

/// The index of `locale` in `LANG_LOCALES`, when it has a localized URL.
#[cfg_attr(
    not(any(test, feature = "minijinja")),
    expect(dead_code, reason = "only template `route()` builds URLs from strings")
)]
pub(crate) fn locale_index(locale: &str) -> Option<usize> {
    crate::locale::with_config(|config| config.locales.iter().position(|l| l == locale))
        .flatten()
        .filter(|index| *index < MAX_LOCALES)
}

/// The URL of a localized handler in the locale at `locale_index`. Parameters are positional
/// or named, not both.
///
/// # Errors
///
/// Fails with a `500` outside the application, for a handler `localized` didn't register, or
/// when [`laravel::url::route`] fails.
#[cfg_attr(
    not(any(test, feature = "minijinja")),
    expect(dead_code, reason = "only template `route()` builds URLs from strings")
)]
pub(crate) fn url_for_strings(
    handler: TypeId,
    locale_index: usize,
    positional: Vec<String>,
    named: Vec<(String, String)>,
) -> laravel::Result<String> {
    let build = read(|registry| registry.handlers.get(&handler).map(|found| Arc::clone(&found.build)))
        .ok_or_else(|| laravel::abort_with(500, "laravel-rust-lang: the handler has no localized routes"))?;
    build(locale_index, &positional, &named)
}

/// A locale's URL for a localized route.
pub(crate) struct LocaleUrl {
    pub(crate) locale: String,
    pub(crate) url: laravel::Result<String>,
    /// Whether the URL is the canonical one, which doesn't choose the locale.
    pub(crate) shared: bool,
    /// Whether a found record has no slug in the locale, so the page has no URL in it.
    pub(crate) untranslated: bool,
}

/// Every locale's URL for the route with `pattern` on `domain`, filled with the current request's
/// `params`. A parameter in `slugs` takes each locale's own slug instead.
pub(crate) fn alternates_for_pattern(
    domain: Option<&str>,
    pattern: &str,
    params: &[(String, String)],
    slugs: &FoundSlugs,
) -> Option<Vec<LocaleUrl>> {
    let (locales, build) = read(|registry| {
        let (handler, _) = registry
            .patterns
            .get(&(domain.map(str::to_owned), pattern.to_owned()))?;
        let found = registry.handlers.get(handler)?;
        let locales: Vec<(String, bool)> = found
            .routes
            .iter()
            .map(|route| (route.locale.clone(), route.shares(&found.canonical)))
            .collect();
        Some((locales, Arc::clone(&found.build)))
    })?;
    Some(
        locales
            .into_iter()
            .enumerate()
            .map(|(index, (locale, shared))| {
                let localized: Option<Vec<(String, String)>> = params
                    .iter()
                    .map(|(name, value)| match slugs.get(name) {
                        Some(slugs) => Some((name.clone(), slugs.get_in(&locale)?.to_owned())),
                        None => Some((name.clone(), value.clone())),
                    })
                    .collect();
                let url = match &localized {
                    // The builder may come from another application's registration.
                    Some(localized) => build(index, &[], localized).map(|url| on_locale_domain(url, &locale)),
                    None => Err(laravel::abort_with(
                        500,
                        format!("laravel-rust-lang: the page's record has no slug in `{locale}`"),
                    )),
                };
                LocaleUrl {
                    untranslated: localized.is_none(),
                    locale,
                    url,
                    shared,
                }
            })
            .collect(),
    )
}

/// Route parameter names and values.
type Captured = Vec<(String, String)>;

/// A localized route a request path on `host` matches.
pub(crate) struct PathMatch {
    pub(crate) domain: Option<String>,
    pub(crate) pattern: String,
    pub(crate) params: Captured,
}

/// The localized route pattern a request path on `host` matches, with its decoded parameters,
/// such as `/tooted/{id}` and `[("id", "kõik asjad")]` for `/tooted/k%C3%B5ik%20asjad`. When
/// several patterns match, the router's order wins: a route on the host's domain over one on any
/// host, then a literal segment over a parameter, a parameter over a wildcard.
pub(crate) fn match_path(host: &str, path: &str) -> Option<PathMatch> {
    let segments: Option<Vec<String>> = path
        .trim_matches('/')
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| percent_decode_str(segment).decode_utf8().ok().map(String::from))
        .collect();
    let segments = segments?;
    read(|registry| {
        registry
            .patterns
            .keys()
            .filter(|(domain, _)| domain.as_ref().is_none_or(|domain| domain.eq_ignore_ascii_case(host)))
            .filter_map(|(domain, pattern)| {
                let (ranks, params) = match_pattern(pattern, &segments)?;
                Some(((domain.is_some(), ranks), domain, pattern, params))
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, domain, pattern, params)| PathMatch {
                domain: domain.clone(),
                pattern: pattern.clone(),
                params,
            })
    })
}

/// Matches decoded path segments against a pattern: per segment a rank (literal 2, parameter 1,
/// wildcard 0) for ordering, and the captured parameters.
fn match_pattern(pattern: &str, segments: &[String]) -> Option<(Vec<u8>, Captured)> {
    let parts: Vec<&str> = pattern.split('/').filter(|part| !part.is_empty()).collect();
    let mut ranks = Vec::new();
    let mut params = Vec::new();
    let mut remaining = segments;
    for part in &parts {
        let Some(placeholder) = part.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else {
            let (segment, rest) = remaining.split_first()?;
            if segment != part {
                return None;
            }
            ranks.push(2);
            remaining = rest;
            continue;
        };
        if let Some(name) = placeholder.strip_prefix('*') {
            if remaining.is_empty() {
                return None;
            }
            params.push((name.to_owned(), remaining.join("/")));
            ranks.push(0);
            remaining = &[];
            continue;
        }
        let (name, optional) = match placeholder.strip_suffix('?') {
            Some(name) => (name, true),
            None => (placeholder, false),
        };
        let name = name.split(':').next().unwrap_or(name);
        match remaining.split_first() {
            Some((segment, rest)) => {
                params.push((name.to_owned(), segment.clone()));
                remaining = rest;
            }
            None if optional => {}
            None => return None,
        }
        ranks.push(1);
    }
    remaining.is_empty().then_some((ranks, params))
}

/// `url`, which `localized` built for `locale` in domain mode, on the origin that locale's links
/// use: the framework puts a domain route's URL on the request's port, which another domain
/// doesn't share. Unchanged in path-prefix mode.
pub(crate) fn on_locale_domain(url: String, locale: &str) -> String {
    let current = laravel::url::to("/");
    let Some(origin) = crate::locale::with_config(|config| config.locale_origin(locale, &current)).flatten() else {
        return url;
    };
    let Some((_, rest)) = url.split_once("://") else {
        return url;
    };
    let path = rest.find(['/', '?', '#']).map_or("", |start| &rest[start..]);
    format!("{origin}{path}")
}

/// The URL of `handler`'s route, from positional or named string parameters.
pub(crate) fn url<H: RouteHandler<T>, T>(
    handler: H,
    positional: &[String],
    named: &[(String, String)],
) -> laravel::Result<String> {
    if Context::current().is_none() {
        return Err(laravel::abort_with(
            500,
            "laravel-rust-lang: localized URLs are only available inside the application",
        ));
    }
    if named.is_empty() {
        let params = positional_params(positional.iter().map(|value| box_param(value.as_str())).collect());
        return laravel::url::route(handler, params);
    }
    if !positional.is_empty() {
        return Err(laravel::abort_with(
            500,
            "laravel-rust-lang: route parameters are either positional or named, not both",
        ));
    }
    let named: Vec<(&str, &str)> = named
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    laravel::url::route(handler, named)
}

#[cfg(test)]
mod tests {
    use laravel::Application;
    use laravel::prelude::*;

    use super::*;
    use crate::routing::LocalizedRoutes;

    pub async fn show(Params(id): Params<String>) -> String {
        id
    }

    pub async fn untranslated() {}

    fn type_id<H: 'static>(_: &H) -> TypeId {
        TypeId::of::<H>()
    }

    fn app() -> Application {
        Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_envs([
                ("LANG_DEFAULT_LOCALE", "et"),
                ("LANG_LOCALES", "et,en"),
                ("LANG_FALLBACK_LOCALE", "en"),
            ])
            .with_providers(|providers| {
                providers.add(crate::LangServiceProvider::new(crate::lang_files!(
                    "tests/fixtures/lang"
                )));
            })
            .with_routing(|routing, _| {
                routing.web(|route| {
                    route.localized(|route| {
                        route.get("/products/{id}", show);
                        route.get("/x", untranslated);
                    });
                });
            })
            .create()
    }

    #[test]
    fn records_each_locale_uri_and_pattern() {
        let _app = app();

        assert_eq!(uri(type_id(&show), "et").as_deref(), Some("/tooted/{id}"));
        assert_eq!(uri(type_id(&show), "en").as_deref(), Some("/en/products/{id}"));
        assert_eq!(uri(type_id(&untranslated), "et").as_deref(), Some("/x"));
        assert_eq!(locale_of(None, "/tooted/{id}"), Some(LocaleMatch::Locale("et".into())));
        assert_eq!(locale_of(None, "/products/{id}"), Some(LocaleMatch::Canonical));
        assert_eq!(locale_of(None, "/x"), Some(LocaleMatch::Shared("et".into())));
        assert_eq!(locale_of(None, "/nope"), None);
    }

    #[tokio::test]
    async fn builds_urls_per_locale_index() {
        let app = app();
        app.boot().await.unwrap();

        app.scope(async || {
            let et = url_for_strings(type_id(&show), 0, vec!["kõik asjad".into()], vec![]).unwrap();
            assert!(et.ends_with("/tooted/k%C3%B5ik%20asjad"), "{et}");
            let en = url_for_strings(type_id(&show), 1, vec![], vec![("id".into(), "5".into())]).unwrap();
            assert!(en.ends_with("/en/products/5"), "{en}");
            let shared = url_for_strings(type_id(&untranslated), 0, vec![], vec![]).unwrap();
            assert!(shared.ends_with("/x"), "{shared}");
            assert!(url_for_strings(type_id(&show), 16, vec!["5".into()], vec![]).is_err());
            assert_eq!(locale_index("en"), Some(1));
            assert_eq!(locale_index("fr"), None);

            let alternates =
                alternates_for_pattern(None, "/tooted/{id}", &[("id".into(), "5".into())], &FoundSlugs::new()).unwrap();
            let alternates: Vec<(String, String)> = alternates
                .into_iter()
                .map(|found| (found.locale, found.url.unwrap()))
                .collect();
            assert_eq!(alternates[0].0, "et");
            assert!(alternates[0].1.ends_with("/tooted/5"), "{alternates:?}");
            assert_eq!(alternates[1].0, "en");
            assert!(alternates[1].1.ends_with("/en/products/5"), "{alternates:?}");

            let shared: Vec<(String, bool)> = alternates_for_pattern(None, "/x", &[], &FoundSlugs::new())
                .unwrap()
                .into_iter()
                .map(|found| (found.locale, found.shared))
                .collect();
            assert_eq!(shared, [("et".to_owned(), true), ("en".to_owned(), false)]);
        })
        .await;
    }

    #[test]
    fn urls_need_the_application() {
        assert!(url(show, &["5".into()], &[]).is_err());
    }
}
