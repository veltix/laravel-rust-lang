//! Canonical URLs (`/products/5`) send a visitor to their language's URL.

use laravel::http::{IntoResponse, Method, Middleware, Next, Redirect, Request, Response};

use super::registry::Builder;
use crate::config::LangConfig;
use crate::middleware::{detected_locale, negotiated_locale, session_locale, shared_locale};

/// On a canonical registration: `GET` and `HEAD` redirect to the route in the visitor's
/// language, other methods are served in it.
#[derive(Clone)]
pub(crate) struct Canonical {
    pub(crate) config: LangConfig,
    pub(crate) build: Builder,
}

impl Middleware for Canonical {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let locale = negotiated_locale(&request, &self.config).await;
        if is_read(&request)
            && let Some(redirect) = redirect_to(&self.build, &self.config, &locale, &request)
        {
            return Ok(redirect);
        }
        let _ = crate::set_locale(&locale);
        Ok(next.run(request).await)
    }
}

/// On a canonical registration whose URI is also `locale`'s URL: `GET` and `HEAD` with another
/// remembered locale redirect to the route in it, other methods are served in it. It never
/// remembers `locale`, since framework links such as a login redirect land here.
#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) locale: String,
    pub(crate) config: LangConfig,
    pub(crate) build: Builder,
}

impl Middleware for Shared {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let locale = shared_locale(&request, &self.config, &self.locale);
        if locale != self.locale
            && is_read(&request)
            && let Some(redirect) = redirect_to(&self.build, &self.config, &locale, &request)
        {
            return Ok(redirect);
        }
        let _ = crate::set_locale(&locale);
        Ok(next.run(request).await)
    }
}

/// On the default locale's unprefixed `/`, which is also the canonical URL: a visitor with no
/// remembered language and a different browser language goes to that language's home.
#[derive(Clone)]
pub(crate) struct DetectOnRoot {
    pub(crate) config: LangConfig,
    pub(crate) build: Builder,
}

impl Middleware for DetectOnRoot {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if is_read(&request) && session_locale(&request, &self.config).is_none() {
            let locale = detected_locale(&request, &self.config).await;
            if locale != self.config.default_locale
                && let Some(redirect) = redirect_to(&self.build, &self.config, &locale, &request)
            {
                return Ok(redirect);
            }
        }
        Ok(next.run(request).await)
    }
}

fn is_read(request: &Request) -> bool {
    matches!(*request.method(), Method::GET | Method::HEAD)
}

/// A `302` to the matched route in `locale`, keeping the query string. `None` when the URL
/// can't be built, which serves the canonical route instead.
fn redirect_to(build: &Builder, config: &LangConfig, locale: &str, request: &Request) -> Option<Response> {
    let index = config.locales.iter().position(|l| l == locale)?;
    let params = request.current_route()?.params().to_vec();
    let mut url = build(index, &[], &params).ok()?;
    if let Some(query) = request.uri().query() {
        url.push('?');
        url.push_str(query);
    }
    Some(Redirect::to(url).with_header("x-robots-tag", "noindex").into_response())
}
