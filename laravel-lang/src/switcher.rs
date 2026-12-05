//! The language switcher: the current page in every locale, the `/locale/{locale}` endpoint
//! that remembers a choice, and `hreflang` links.

use laravel::axum::http::Uri;
use laravel::context;
use laravel::head::{self, Head};
use laravel::http::{Next, Redirect, Request, Response, middleware};
use laravel::routing::Params;
use serde::Serialize;

use crate::locale::with_config;
use crate::middleware::SESSION_KEY;
use crate::names::native_name;
use crate::routing::registry::{self, LocaleMatch};

/// The current page's localized URLs, kept for templates, which don't see the request.
const PAGE_URLS: &str = "laravel_lang.page_urls";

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
/// the page in that locale, with the current parameters and query string; elsewhere each links
/// to the `/locale/{locale}` endpoint, which remembers the choice and returns to the page.
#[must_use]
pub fn alternates(request: &Request) -> Vec<Alternate> {
    switcher(page_urls(request))
}

/// [`alternates`] for the request being handled, as the `hreflang` middleware saw it.
#[cfg(feature = "minijinja")]
pub(crate) fn current_alternates() -> Vec<Alternate> {
    switcher(context::get_hidden(PAGE_URLS))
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

/// Each locale's URL for the matched localized route, keeping the query string. `None` outside
/// localized routes; a locale whose URL can't be built is left out.
fn page_urls(request: &Request) -> Option<Vec<(String, String)>> {
    let route = request.current_route()?;
    let urls = registry::alternates_for_pattern(route.uri(), route.params())?;
    let query = request.uri().query();
    Some(
        urls.into_iter()
            .filter_map(|(locale, url)| Some((locale, with_query(url.ok()?, query))))
            .collect(),
    )
}

fn with_query(mut url: String, query: Option<&str>) -> String {
    if let Some(query) = query.filter(|query| !query.is_empty()) {
        url.push('?');
        url.push_str(query);
    }
    url
}

/// `GET /locale/{locale}`: remembers the locale in the session and returns to the referring
/// page in that locale. Only a same-origin `Referer` is followed; otherwise it goes to `/`.
///
/// # Errors
///
/// A `404` for a locale that isn't in `LANG_LOCALES`.
pub async fn switch_locale(Params(locale): Params<String>, request: Request) -> laravel::Result<Redirect> {
    if with_config(|config| config.supports(&locale)) != Some(true) {
        return Err(laravel::abort(404));
    }
    request.session()?.put(SESSION_KEY, &locale);
    Ok(Redirect::to(
        return_url(&request, &locale).unwrap_or_else(|| "/".to_owned()),
    ))
}

/// The referring page in `locale` when it's a localized route, else as it was.
fn return_url(request: &Request, locale: &str) -> Option<String> {
    let referer: Uri = request.header("referer")?.parse().ok()?;
    let origin = format!("{}://{}", referer.scheme_str()?, referer.authority()?);
    if !origin.eq_ignore_ascii_case(&request.origin()) {
        return None;
    }
    let path = referer.path();
    // `//host` and `/\host` are other sites to a browser.
    if path.starts_with("//") || path.contains('\\') {
        return None;
    }
    if let Some((pattern, params)) = registry::match_path(path) {
        let url = registry::alternates_for_pattern(&pattern, &params)?
            .into_iter()
            .find(|(l, _)| l == locale)
            .and_then(|(_, url)| url.ok());
        if let Some(url) = url {
            return Some(with_query(url, referer.query()));
        }
    }
    Some(with_query(path.to_owned(), referer.query()))
}

/// On a locale's URL of a localized route: `hreflang` links to every locale's URL, `x-default`
/// for the default locale's, and `og:locale`. It reads the locale from the matched route, as
/// the route's own middleware sets it only after the web middleware.
#[middleware]
pub async fn hreflang(request: Request, next: Next) -> Response {
    if let Some(urls) = page_urls(&request) {
        let route_locale = request
            .current_route()
            .and_then(|route| registry::locale_of_pattern(route.uri()));
        if let Some(LocaleMatch::Locale(locale)) = route_locale {
            head::merge(hreflang_head(&locale, &urls));
        }
        context::add_hidden(PAGE_URLS, &urls);
    }
    next.run(request).await
}

fn hreflang_head(locale: &str, urls: &[(String, String)]) -> Head {
    let mut head = Head::new().og_locale(locale.replace('-', "_"));
    for (locale, url) in urls {
        head = head.alternate(locale, url);
    }
    let default = with_config(|config| config.default_locale.clone());
    if let Some((_, url)) = urls.iter().find(|(l, _)| Some(l) == default.as_ref()) {
        head = head.alternate("x-default", url);
    }
    head
}
