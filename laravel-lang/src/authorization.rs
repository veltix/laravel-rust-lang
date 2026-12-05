//! Renders the framework's "This action is unauthorized." denial in the current locale.

use laravel::http::{Next, Request, Response, StatusCode, middleware};

/// The message of a policy denial that gives none, which the framework words in English.
const UNAUTHORIZED: &str = "This action is unauthorized.";
/// The application's own key (what `lang:publish` writes) first, then the package's, which
/// `lang/vendor/laravel_lang/{locale}/auth.json` overrides.
const KEYS: [&str; 2] = ["auth.unauthorized", "laravel_lang::auth.unauthorized"];
/// Largest error response worth reading. Error pages are far smaller.
const LIMIT: usize = 64 * 1024;

/// Swaps the framework's English denial message in a `403` response, whether JSON, an error page
/// or an Inertia error page, for the locale's `auth.unauthorized`, else the package's
/// `laravel_lang::auth.unauthorized`. The framework builds the message inside a private error
/// type, so an `errors().render` hook can't match it.
#[middleware]
pub(crate) async fn translate_unauthorized(request: Request, next: Next) -> Response {
    let response = next.run(request).await;
    if response.status() != StatusCode::FORBIDDEN {
        return response;
    }
    let Some(message) = translated() else {
        return response;
    };

    let (mut parts, body) = response.into_http().into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, LIMIT).await else {
        return Response::from_http(http::Response::from_parts(parts, axum::body::Body::empty()));
    };
    let bytes = match std::str::from_utf8(&bytes) {
        Ok(text) if text.contains(UNAUTHORIZED) => text.replace(UNAUTHORIZED, &message).into_bytes(),
        _ => bytes.to_vec(),
    };
    parts.headers.remove(http::header::CONTENT_LENGTH);
    Response::from_http(http::Response::from_parts(parts, axum::body::Body::from(bytes)))
}

/// The current locale's text, unless it is the framework's own or can't sit in JSON or HTML as is.
fn translated() -> Option<String> {
    let key = KEYS.into_iter().find(|key| crate::has(key))?;
    let text = crate::get(key, &[]);
    let safe = !text.is_empty() && text != UNAUTHORIZED && !text.contains(['<', '>', '&', '"', '\\']);
    safe.then_some(text)
}
