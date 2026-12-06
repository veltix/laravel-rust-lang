//! Chooses the locale for each web request.

use async_trait::async_trait;
use laravel::http::{Next, Request, Response, middleware};

use crate::config::LangConfig;
use crate::locale::{set_locale, with_config};
use crate::routing::registry::{self, LocaleMatch};

pub(crate) const SESSION_KEY: &str = "laravel_rust_lang.locale";

/// An optional application hook, such as a signed-in user's saved language.
/// Bind it as a trait contract with `app.singleton_as`.
#[async_trait]
pub trait PreferredLocale: Send + Sync {
    async fn preferred_locale(&self, request: &Request) -> Option<String>;
}

/// Picks the locale of the localized route's URL, else of a locale's domain in `LANG_DOMAINS`,
/// else from the session, then [`PreferredLocale`], then `Accept-Language`, then the default.
/// A URL that several locales could share, such as an unprefixed default locale's `/`, gives way
/// to the session. It only reads the session: the `laravel_rust_lang.locale` key is written by
/// an explicit choice (a language switcher), never by negotiation, so a later change to the
/// user's preference or browser language takes effect on the next request.
#[middleware]
pub async fn resolve_locale(request: Request, next: Next) -> Response {
    let Some(config) = with_config(Clone::clone) else {
        return next.run(request).await;
    };

    let locale = match route_locale(&request, &config) {
        Some(locale) => locale,
        None => negotiated_locale(&request, &config).await,
    };
    let _ = set_locale(&locale);
    next.run(request).await
}

/// Picks the locale of an API request from a locale's domain in `LANG_DOMAINS`, else from
/// `Accept-Language`, else the default. API routes have no session, so a remembered choice
/// doesn't apply.
#[middleware]
pub async fn resolve_api_locale(request: Request, next: Next) -> Response {
    let locale = with_config(|config| {
        domain_locale(&request, config).unwrap_or_else(|| {
            request
                .header("accept-language")
                .and_then(|header| negotiate(header, &config.locales))
                .unwrap_or_else(|| config.default_locale.clone())
        })
    });
    if let Some(locale) = locale {
        let _ = set_locale(&locale);
    }
    next.run(request).await
}

/// The locale a localized route's URL is served in, such as `en` for `/en/products/5`, or
/// [`shared_locale`] for a URL the locale shares with the canonical route. The route's own
/// middleware sets it too, but only after the web middleware, such as Inertia's `share`, ran.
pub(crate) fn route_locale(request: &Request, config: &LangConfig) -> Option<String> {
    let route = request.current_route()?;
    match registry::locale_of(route.domain(), route.uri())? {
        LocaleMatch::Locale(locale) => Some(locale),
        LocaleMatch::Shared(locale) => Some(shared_locale(request, config, &locale)),
        LocaleMatch::Canonical => None,
    }
}

/// The locale of a URL `locale` shares with the canonical route: the remembered choice, else
/// `locale`. A framework link lands there whatever the visitor's language, so it can't be a
/// choice.
pub(crate) fn shared_locale(request: &Request, config: &LangConfig, locale: &str) -> String {
    session_locale(request, config).unwrap_or_else(|| locale.to_owned())
}

/// The locale the Phase 1 chain picks for a request: the locale of the request's domain in
/// domain mode, else session, then [`PreferredLocale`], then `Accept-Language`, then the default.
pub(crate) async fn negotiated_locale(request: &Request, config: &LangConfig) -> String {
    if let Some(locale) = domain_locale(request, config) {
        return locale;
    }
    match session_locale(request, config) {
        Some(locale) => locale,
        None => detected_locale(request, config).await,
    }
}

/// The locale whose `LANG_DOMAINS` host the request was made to, whatever the port, as the
/// router matches the locale's domain routes.
fn domain_locale(request: &Request, config: &LangConfig) -> Option<String> {
    if !config.domain_mode() {
        return None;
    }
    config.locale_of_host(&request.host()).map(str::to_owned)
}

/// The supported locale remembered in the session by an explicit choice.
pub(crate) fn session_locale(request: &Request, config: &LangConfig) -> Option<String> {
    request
        .session()
        .ok()
        .and_then(|session| session.get::<String>(SESSION_KEY))
        .filter(|locale| config.supports(locale))
}

/// The locale for a visitor without a remembered choice: the hook, the browser, the default.
pub(crate) async fn detected_locale(request: &Request, config: &LangConfig) -> String {
    // An unbound contract is an error from the container, and means "no hook".
    if let Ok(hook) = laravel::resolve::<dyn PreferredLocale>().await
        && let Some(locale) = hook
            .preferred_locale(request)
            .await
            .filter(|locale| config.supports(locale))
    {
        return locale;
    }

    request
        .header("accept-language")
        .and_then(|header| negotiate(header, &config.locales))
        .unwrap_or_else(|| config.default_locale.clone())
}

/// Picks the best of `supported` for an `Accept-Language` header: highest
/// quality first, an exact tag before its primary language (`en-US` -> `en`).
#[must_use]
pub fn negotiate(header: &str, supported: &[String]) -> Option<String> {
    let mut requested: Vec<(&str, f32)> = header.split(',').filter_map(parse_entry).collect();
    requested.sort_by(|a, b| b.1.total_cmp(&a.1));

    requested.into_iter().find_map(|(tag, _)| {
        let primary = tag.split('-').next().unwrap_or(tag);
        find(supported, tag).or_else(|| find(supported, primary))
    })
}

fn find(supported: &[String], tag: &str) -> Option<String> {
    supported
        .iter()
        .find(|locale| locale.eq_ignore_ascii_case(tag))
        .cloned()
}

fn parse_entry(entry: &str) -> Option<(&str, f32)> {
    let mut parts = entry.split(';');
    let tag = parts.next()?.trim();
    if tag.is_empty() || tag == "*" {
        return None;
    }
    let mut quality = 1.0;
    for parameter in parts {
        let (name, value) = parameter.split_once('=')?;
        if name.trim().eq_ignore_ascii_case("q") {
            quality = value.trim().parse::<f32>().ok().filter(|q| (0.0..=1.0).contains(q))?;
        }
    }
    (quality > 0.0).then_some((tag, quality))
}
