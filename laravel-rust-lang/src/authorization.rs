//! Renders the framework's "This action is unauthorized." denial in the current locale.

use axum::body::HttpBody as _;
use laravel::http::{Next, Request, Response, StatusCode, middleware};

/// The message of a policy denial that gives none, which the framework words in English.
const UNAUTHORIZED: &str = "This action is unauthorized.";
/// The application's own key (what `lang:publish` writes) first, then the package's, which
/// `lang/vendor/laravel_rust_lang/{locale}/auth.json` overrides.
const KEYS: [&str; 2] = ["auth.unauthorized", "laravel_rust_lang::auth.unauthorized"];
/// Largest error response worth reading. Error pages are far smaller.
const LIMIT: usize = 64 * 1024;

/// Swaps the framework's English denial message in a `403` response, whether JSON, an error page
/// or an Inertia error page, for the locale's `auth.unauthorized`, else the package's
/// `laravel_rust_lang::auth.unauthorized`. The framework builds the message inside a private error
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

    if !is_small_page(&response) {
        return response;
    }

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

/// Whether the response is JSON or HTML of a known size no larger than [`LIMIT`], so reading it
/// neither holds back a stream nor cuts a large page short.
fn is_small_page(response: &Response) -> bool {
    let is_page = response
        .headers()
        .get(http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|content_type| content_type.starts_with("text/html") || content_type.contains("json"));
    let content_length = response
        .headers()
        .get(http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
    let size = content_length.or_else(|| response.body().size_hint().upper());
    is_page && size.is_some_and(|size| size <= LIMIT as u64)
}

/// The current locale's text, unless it is the framework's own or can't sit in JSON or HTML as is.
fn translated() -> Option<String> {
    let key = KEYS.into_iter().find(|key| crate::has(key))?;
    let text = crate::get(key, &[]);
    is_replacement(&text).then_some(text)
}

fn is_replacement(text: &str) -> bool {
    !text.is_empty()
        && text != UNAUTHORIZED
        && !text.contains(['<', '>', '&', '"', '\\'])
        && !text.contains(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacements_sit_in_json_and_html_as_is() {
        assert!(is_replacement("Teil pole selleks toiminguks õigust."));
        assert!(!is_replacement(""));
        assert!(!is_replacement(UNAUTHORIZED));
        assert!(!is_replacement("<b>No</b>"));
        assert!(!is_replacement("Say \"no\""));
        assert!(!is_replacement("No\nway"));
        assert!(!is_replacement("No\u{7}"));
    }
}
