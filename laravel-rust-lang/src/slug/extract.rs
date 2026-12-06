//! `Localized<M>`: the record a route's slug names, in the URL's language.

use std::ops::Deref;

use laravel::axum::body::Body;
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::{self, Method, request::Parts};
use laravel::context;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Request, Response};
use laravel::model::Model;
use laravel::routing::CurrentRoute;

use super::{FoundSlugs, SLUGS, Sluggable};
use crate::routing::registry::{self, LocaleMatch};
use crate::switcher::with_query;
use crate::{TranslatedColumn, Translations};

/// A handler argument that holds the record whose slug the route's
/// [`SLUG_PARAMETER`](Sluggable::SLUG_PARAMETER) holds, in the URL's language. It dereferences
/// to the record.
///
/// ```ignore
/// // GET /blog/{post:slug}, /blogi/{post:slug}, /en/blog/{post:slug}
/// pub async fn show(post: Localized<Post>) -> String {
///     post.title.get().to_owned()
/// }
/// ```
///
/// A slug of the record in another language, such as `/en/blog/talv-tallinnas`, redirects
/// permanently to the record's URL in the URL's language, `/en/blog/winter-in-tallinn`, keeping
/// the query string. Other methods than `GET` and `HEAD` are served without a redirect. A slug
/// that no record has responds with a `404`. On the canonical URL, the slug is looked up in the
/// visitor's language first. Use at most one `Localized` per route: with two, a `hreflang` link can
/// keep another record's slug.
///
/// Once it found the record, the page's `hreflang` links, `og:locale` and language switcher
/// ([`alternates`](crate::alternates), the template `alternates()` and the Inertia `lang` prop)
/// use each language's own slug. A language the record has no slug in has no `hreflang` link
/// (nor `x-default`, for the default language), and its switcher entry goes through
/// `/locale/{locale}`. The [`hreflang`](crate::hreflang) middleware leaves these links to
/// `Localized` on any route with a field placeholder such as `{post:slug}`; a handler of such a
/// route that doesn't take `Localized` calls [`publish_alternates`](crate::publish_alternates).
#[derive(Debug, Clone)]
pub struct Localized<M>(M);

impl<M> Localized<M> {
    /// The record.
    pub fn into_inner(self) -> M {
        self.0
    }
}

impl<M> Deref for Localized<M> {
    type Target = M;

    fn deref(&self) -> &M {
        &self.0
    }
}

impl<M> AsRef<M> for Localized<M> {
    fn as_ref(&self) -> &M {
        &self.0
    }
}

impl<M: Sluggable, S: Send + Sync> FromRequestParts<S> for Localized<M> {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Response> {
        // `Request` finds the matched route where routing recorded it.
        let request = Request::from_http(http::Request::from_parts(parts.clone(), Body::empty()));
        extract(&request).await.map(Self)
    }
}

async fn extract<M: Sluggable>(request: &Request) -> Result<M, Response> {
    let route = request.current_route().ok_or_else(|| {
        laravel::abort_with(
            500,
            "laravel-rust-lang: `Localized` can only be extracted for a route's handler",
        )
        .into_response()
    })?;
    let parameter = M::SLUG_PARAMETER;
    let slug = route.param(parameter).ok_or_else(|| {
        laravel::abort_with(
            500,
            format!("laravel-rust-lang: the route has no `{parameter}` parameter for `Localized`"),
        )
        .into_response()
    })?;
    // The canonical URL's middleware already chose the visitor's language.
    let locale = match registry::locale_of(route.domain(), route.uri()) {
        Some(LocaleMatch::Locale(locale)) => locale,
        _ => crate::locale(),
    };

    let record = find::<M>(slug, &locale)
        .await
        .map_err(IntoResponse::into_response)?
        .ok_or_else(|| laravel::abort(404).into_response())?;

    if matches!(*request.method(), Method::GET | Method::HEAD)
        && let Some(own) = record.slugs().get_in(&locale)
        && own != slug
        && let Some(url) = url_in(route, parameter, own, &locale)
    {
        return Err(Redirect::to(with_query(url, request.uri().query()))
            .permanent()
            .into_response());
    }

    remember(parameter, record.slugs());
    crate::switcher::slugs_found(request);
    Ok(record)
}

/// The record whose `locale` slug is `slug`, else the record with `slug` in another language.
/// Duplicate slugs, which only explicit slugs can make, resolve to the lowest key.
async fn find<M: Sluggable>(slug: &str, locale: &str) -> laravel::Result<Option<M>> {
    if let Some(found) = first::<M>(M::slug().locale(locale).eq(slug)).await? {
        return Ok(Some(found));
    }
    let others: Vec<_> = crate::locale::with_config(|config| config.locales.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|other| other != locale)
        .map(|other| M::slug().locale(&other).eq(slug))
        .collect();
    if others.is_empty() {
        return Ok(None);
    }
    first::<M>(db::any(others)).await
}

async fn first<M: Model>(condition: impl db::IntoCondition) -> laravel::Result<Option<M>> {
    db::table(M::META.table)
        .when_some(M::META.connection, |query, connection| query.connection(connection))
        .filter(condition)
        .order_by(M::META.key.asc())
        .first::<M>()
        .await
}

/// The matched route's URL in `locale`, with `slug` for `parameter`. `None` outside localized
/// routes, and when the URL can't be built.
fn url_in(route: &CurrentRoute, parameter: &str, slug: &str, locale: &str) -> Option<String> {
    let params: Vec<(String, String)> = route
        .params()
        .iter()
        .map(|(name, value)| {
            let value = if name == parameter { slug } else { value };
            (name.clone(), value.to_owned())
        })
        .collect();
    registry::alternates_for_pattern(route.domain(), route.uri(), &params, &FoundSlugs::new())?
        .into_iter()
        .find(|found| found.locale == locale)?
        .url
        .ok()
}

/// Keeps the record's slugs for the rest of the request, in its own context.
fn remember(parameter: &str, slugs: &Translations) {
    let mut found: FoundSlugs = context::get_hidden(SLUGS).unwrap_or_default();
    found.insert(parameter.to_owned(), slugs.clone());
    context::add_hidden(SLUGS, found);
}
