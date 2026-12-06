//! The functions behind the [`route!`](crate::route) and [`redirect!`](crate::redirect) macros.

use std::any::TypeId;

use laravel::http::Redirect;
use laravel::routing::RouteHandler;
use laravel::url::RouteParams;

use crate::locale::UrlScope;
use crate::routing::Variant;
use crate::routing::registry::{self, Registration, dispatch_locale_index, on_locale_domain};

/// The URL of `handler`'s route in `locale`, else the current locale, for a handler registered
/// in [`localized`](crate::routing::LocalizedRoutes::localized); the framework's URL otherwise.
///
/// # Errors
///
/// Fails with a `500` when the handler has no URL in the locale, or when
/// [`laravel::url::route`] fails.
#[doc(hidden)]
#[track_caller]
pub fn __route<H, T>(handler: H, locale: Option<&str>, params: impl RouteParams) -> laravel::Result<String>
where
    H: RouteHandler<T> + Copy + 'static,
{
    let locale = target_locale(locale);
    let registration = target::<H>(&locale)?;
    let scope = UrlScope::enter(&locale);
    let url = match registration {
        Registration::Canonical => laravel::url::route(handler, params),
        Registration::Variant(index) => dispatch_locale_index!(
            index,
            N => laravel::url::route(Variant::<H, N>(handler), params),
            _ => Err(no_url(&format!("index {index}"))),
        )
        .map(|url| on_locale_domain(url, &locale)),
    };
    if scope.missing() {
        return Err(no_translated_param(&locale));
    }
    url
}

/// A redirect to the URL [`__route`] builds. As with [`Redirect::route`], a URL that can't be
/// built makes the response that error.
#[doc(hidden)]
#[track_caller]
pub fn __redirect<H, T>(handler: H, locale: Option<&str>, params: impl RouteParams) -> Redirect
where
    H: RouteHandler<T> + Copy + 'static,
{
    let locale = target_locale(locale);
    let registration = match target::<H>(&locale) {
        Ok(registration) => registration,
        Err(error) => return failed_redirect(&error),
    };
    let scope = UrlScope::enter(&locale);
    let redirect = match registration {
        Registration::Canonical => Redirect::route(handler, params),
        Registration::Variant(index) => dispatch_locale_index!(
            index,
            N => match laravel::url::route(Variant::<H, N>(handler), params) {
                Ok(url) => Redirect::to(on_locale_domain(url, &locale)),
                Err(error) => failed_redirect(&error),
            },
            _ => failed_redirect(&no_url(&format!("index {index}"))),
        ),
    };
    if scope.missing() {
        return failed_redirect(&no_translated_param(&locale));
    }
    redirect
}

fn target_locale(locale: Option<&str>) -> String {
    locale.map_or_else(crate::locale, str::to_owned)
}

/// Which registration builds the URL: the handler itself unless `localized` registered it.
#[track_caller]
fn target<H: 'static>(locale: &str) -> laravel::Result<Registration> {
    match registry::registration(TypeId::of::<H>(), locale) {
        None => Ok(Registration::Canonical),
        Some(Some(registration)) => Ok(registration),
        Some(None) => Err(no_url(&format!("`{locale}`"))),
    }
}

/// A translated parameter, such as a record's slug, has no text in `locale`.
#[track_caller]
fn no_translated_param(locale: &str) -> laravel::Error {
    laravel::Error::msg(format!(
        "laravel-rust-lang: a translated route parameter, such as a slug, has no value in `{locale}`"
    ))
}

#[track_caller]
fn no_url(locale: &str) -> laravel::Error {
    laravel::Error::msg(format!(
        "laravel-rust-lang: the route has no localized URL for locale {locale}"
    ))
}

/// `Redirect` can't hold an error from outside the framework, but a `Location` that isn't a
/// valid header value makes its response a reported `500` naming the target, as
/// `Redirect::route`'s errors do.
fn failed_redirect(error: &laravel::Error) -> Redirect {
    Redirect::to(format!("\n{error}"))
}
