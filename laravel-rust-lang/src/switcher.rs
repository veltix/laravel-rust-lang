//! The language switcher: the current page in every locale, the `/locale/{locale}` endpoint
//! that remembers a choice, and `hreflang` links.

use laravel::axum::http::Uri;
use laravel::context;
use laravel::head::{self, Head};
use laravel::http::{Next, Redirect, Request, Response, middleware};
use laravel::routing::Params;
use serde::Serialize;

use crate::locale::with_config;
use crate::middleware::{SESSION_KEY, route_locale};
use crate::names::native_name;
use crate::routing::registry;
use crate::slug::{self, FoundSlugs};

/// The current page's localized URLs, kept for templates, which don't see the request.
const PAGE_URLS: &str = "laravel_rust_lang.page_urls";

/// One entry of a language switcher.
#[derive(Debug, Clone, Serialize)]
pub struct Alternate {
    pub locale: String,
    /// The language's own name, such as `Eesti`.
    pub name: String,
    pub url: String,
    /// Whether this is the current locale.
    pub active: bool,
}

/// A language switcher's entries, in `LANG_LOCALES` order. On a localized route each links to
/// the page in that locale, with the current parameters and query string; elsewhere, and for a
/// locale whose URL is the canonical one, which doesn't choose a locale, each links to the
/// `/locale/{locale}` endpoint, which remembers the choice and returns to the page.
#[must_use]
pub fn alternates(request: &Request) -> Vec<Alternate> {
    switcher(page_urls(request).map(|urls| switcher_urls(&urls)))
}

/// [`alternates`] for the request being handled, as the `hreflang` middleware saw it.
#[cfg(feature = "minijinja")]
pub(crate) fn current_alternates() -> Vec<Alternate> {
    switcher(context::get_hidden(PAGE_URLS))
}

/// [`alternates`] as the `hreflang` middleware, or [`Localized`](crate::slug::Localized) once it
/// found a record, published them. `None` where the middleware didn't publish any.
#[cfg(feature = "inertia")]
pub(crate) fn published_alternates() -> Option<Vec<Alternate>> {
    laravel::context::Context::current()?;
    context::get_hidden(PAGE_URLS).map(|page| switcher(Some(page)))
}

fn switcher(page: Option<Vec<(String, String)>>) -> Vec<Alternate> {
    let Some(locales) = with_config(|config| config.locales.clone()) else {
        return Vec::new();
    };
    let current = crate::locale();
    locales
        .into_iter()
        .filter_map(|locale| {
            let url = page
                .iter()
                .flatten()
                .find(|(l, _)| *l == locale)
                .map(|(_, url)| url.clone())
                .or_else(|| laravel::url::route(switch_locale, locale.as_str()).ok())?;
            Some(Alternate {
                name: native_name(&locale),
                active: locale == current,
                locale,
                url,
            })
        })
        .collect()
}

/// A locale's URL for the current page.
struct PageUrl {
    locale: String,
    url: String,
    /// Whether the URL doesn't choose the locale by itself: the canonical one, which follows the
    /// session's locale, or the switch endpoint, for a record with no slug in the locale.
    shared: bool,
    /// Whether the page's record has no slug in the locale, so the page has no URL in it.
    untranslated: bool,
}

/// Each locale's URL for the matched localized route, keeping the query string. A found
/// record's slug parameter takes each locale's own slug; a locale the record has no slug in gets
/// the switch endpoint. `None` outside localized routes; a locale whose URL can't be built is
/// left out.
fn page_urls(request: &Request) -> Option<Vec<PageUrl>> {
    let route = request.current_route()?;
    let slugs = slug::found_for(route);
    let urls = registry::alternates_for_pattern(route.domain(), route.uri(), route.params(), &slugs)?;
    let query = request.uri().query();
    Some(
        urls.into_iter()
            .filter_map(|found| {
                if found.untranslated {
                    return Some(PageUrl {
                        url: laravel::url::route(switch_locale, found.locale.as_str()).ok()?,
                        locale: found.locale,
                        shared: true,
                        untranslated: true,
                    });
                }
                Some(PageUrl {
                    url: with_query(found.url.ok()?, query),
                    locale: found.locale,
                    shared: found.shared,
                    untranslated: false,
                })
            })
            .collect(),
    )
}

/// The page URLs a switcher links to directly, leaving shared ones to the switch endpoint.
fn switcher_urls(urls: &[PageUrl]) -> Vec<(String, String)> {
    urls.iter()
        .filter(|page| !page.shared)
        .map(|page| (page.locale.clone(), page.url.clone()))
        .collect()
}

pub(crate) fn with_query(mut url: String, query: Option<&str>) -> String {
    if let Some(query) = query.filter(|query| !query.is_empty()) {
        url.push('?');
        url.push_str(query);
    }
    url
}

/// `GET /locale/{locale}`: remembers the locale in the session and returns to the referring
/// page in that locale. Only a same-origin `Referer` is followed; otherwise it goes to `/`.
///
/// With `LANG_DOMAINS`, it goes to the locale's domain: a `Referer` from the current origin or
/// from any locale's domain, on the request's scheme, is followed there, and anything else
/// goes to that domain's `/`.
///
/// # Errors
///
/// A `404` for a locale that isn't in `LANG_LOCALES`.
pub async fn switch_locale(Params(locale): Params<String>, request: Request) -> laravel::Result<Redirect> {
    let Some(origin) = with_config(|config| {
        config
            .supports(&locale)
            .then(|| config.locale_origin(&locale, &request.origin()).unwrap_or_default())
    })
    .flatten() else {
        return Err(laravel::abort(404));
    };
    request.session()?.put(SESSION_KEY, &locale);
    Ok(Redirect::to(
        return_url(&request, &locale, &origin).unwrap_or_else(|| format!("{origin}/")),
    ))
}

/// The referring page in `locale` when it's a localized route, else as it was, on `origin`,
/// the locale's domain or, in path-prefix mode, empty.
fn return_url(request: &Request, locale: &str, origin: &str) -> Option<String> {
    let referer: Uri = request.header("referer")?.parse().ok()?;
    let scheme = referer.scheme_str()?;
    let authority = referer.authority()?;
    if !trusted_referer(request, scheme, authority.as_str()) {
        return None;
    }
    let path = referer.path();
    // `//host` and `/\host` are other sites to a browser.
    if path.starts_with("//") || path.contains('\\') {
        return None;
    }
    if let Some(found) = registry::match_path(authority.host(), path) {
        let url = registry::alternates_for_pattern(
            found.domain.as_deref(),
            &found.pattern,
            &found.params,
            &FoundSlugs::new(),
        )?
        .into_iter()
        .find(|found| found.locale == locale)
        .and_then(|found| found.url.ok());
        if let Some(url) = url {
            return Some(with_query(url, referer.query()));
        }
    }
    Some(with_query(format!("{origin}{path}"), referer.query()))
}

/// Whether a `Referer` from `scheme://authority` is the application's own page: the current
/// origin, or with `LANG_DOMAINS` a locale's domain on the request's scheme.
fn trusted_referer(request: &Request, scheme: &str, authority: &str) -> bool {
    let current = request.origin();
    if format!("{scheme}://{authority}").eq_ignore_ascii_case(&current) {
        return true;
    }
    // `user@host` isn't a page of `host`.
    !authority.contains('@')
        && current
            .split_once("://")
            .is_some_and(|(current, _)| current.eq_ignore_ascii_case(scheme))
        && with_config(|config| config.domain_mode() && config.locale_of_host(authority).is_some()) == Some(true)
}

/// On a locale's URL of a localized route: `hreflang` links to every locale's URL, `x-default`
/// for the default locale's, and `og:locale`. It reads the locale from the matched route, as
/// the route's own middleware sets it only after the web middleware.
#[middleware]
pub async fn hreflang(request: Request, next: Next) -> Response {
    // A field placeholder, such as `{post:slug}`, may hold a slug whose URL differs per locale:
    // `Localized` adds the links once it found the record, as a head link can't be taken back.
    let with_head = request
        .current_route()
        .is_none_or(|route| !has_field_placeholder(route.uri()));
    publish(&request, with_head);
    let response = next.run(request).await;
    slug::forget_found();
    response
}

fn has_field_placeholder(pattern: &str) -> bool {
    pattern
        .split('{')
        .skip(1)
        .any(|placeholder| placeholder.split('}').next().is_some_and(|inner| inner.contains(':')))
}

/// Adds the page's `hreflang` links and `og:locale` to the head and publishes its switcher URLs,
/// on a localized route whose URI has a field placeholder, such as `{post:id}`, but whose handler
/// doesn't take [`Localized`](crate::slug::Localized). The [`hreflang`](crate::hreflang)
/// middleware leaves those routes alone, since such a placeholder may hold a slug that differs
/// per language; without this call they have no `hreflang` links. The URLs keep the route's
/// parameters as they are in the URL. Does nothing outside localized routes.
///
/// ```ignore
/// // GET /tooted/{product:id}, /en/products/{product:id}
/// pub async fn show(product: Product, request: Request) -> impl IntoResponse {
///     laravel_rust_lang::publish_alternates(&request);
///     view("products.show", product)
/// }
/// ```
pub fn publish_alternates(request: &Request) {
    publish(request, true);
}

/// Puts the page's `hreflang` links in the head, when `with_head`, and keeps its switcher URLs
/// for templates.
fn publish(request: &Request, with_head: bool) {
    if let Some(urls) = page_urls(request) {
        let locale = with_config(|config| route_locale(request, config)).flatten();
        if with_head && let Some(locale) = locale {
            head::merge(hreflang_head(&locale, &urls));
        }
        context::add_hidden(PAGE_URLS, switcher_urls(&urls));
    }
}

/// Once [`Localized`](crate::slug::Localized) found a record, the page's links use its slugs.
/// Only where the `hreflang` middleware runs.
#[cfg(feature = "database")]
pub(crate) fn slugs_found(request: &Request) {
    if context::get_hidden::<Vec<(String, String)>>(PAGE_URLS).is_some() {
        publish(request, true);
    }
}

/// `hreflang` links for the locales the page has a URL in: a locale the page's record has no
/// slug in is left out, and so is `x-default` when that's the default locale.
fn hreflang_head(locale: &str, urls: &[PageUrl]) -> Head {
    let mut head = Head::new().og_locale(locale.replace('-', "_"));
    let urls: Vec<&PageUrl> = urls.iter().filter(|page| !page.untranslated).collect();
    for page in &urls {
        head = head.alternate(&page.locale, &page.url);
    }
    let default = with_config(|config| config.default_locale.clone());
    if let Some(page) = urls.iter().find(|page| Some(&page.locale) == default.as_ref()) {
        head = head.alternate("x-default", &page.url);
    }
    head
}
