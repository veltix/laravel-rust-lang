mod support;

use std::sync::Arc;

use async_trait::async_trait;
use laravel::http::Request;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::{PreferredLocale, negotiate};
use serde_json::json;

fn supported() -> Vec<String> {
    vec!["et".to_owned(), "en".to_owned()]
}

#[test]
fn negotiate_orders_by_quality() {
    let supported = supported();
    assert_eq!(negotiate("en-US,en;q=0.9,et;q=0.8", &supported).as_deref(), Some("en"));
    assert_eq!(negotiate("et;q=0.5, en;q=0.9", &supported).as_deref(), Some("en"));
    assert_eq!(negotiate("EN-gb", &supported).as_deref(), Some("en"));
    assert_eq!(negotiate("en;q=0,et", &supported).as_deref(), Some("et"));
    assert_eq!(negotiate("fr-FR", &supported), None);
    assert_eq!(negotiate("garbage;;q=x", &supported), None);
    assert_eq!(negotiate("en;q=x,et", &supported).as_deref(), Some("et"));
    assert_eq!(negotiate("", &supported), None);
}

async fn show() -> String {
    laravel_rust_lang::locale()
}

fn builder() -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(support::ESTONIAN)
        .with_providers(|providers| {
            providers.add(laravel_rust_lang::LangServiceProvider::new(
                laravel_rust_lang::lang_files!("tests/fixtures/lang"),
            ));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/locale", show);
            });
        })
}

fn create() -> Application {
    builder().create()
}

struct Prefers;

#[async_trait]
impl PreferredLocale for Prefers {
    async fn preferred_locale(&self, _request: &Request) -> Option<String> {
        Some("en".to_owned())
    }
}

fn create_with_hook() -> Application {
    builder()
        .with_services(|app| {
            app.singleton_as(async |_| Ok(Arc::new(Prefers) as Arc<dyn PreferredLocale>));
        })
        .create()
}

#[laravel::test(app = create)]
async fn the_default_locale_applies_without_hints(app: Application) {
    app.get("/locale").await.assert_see("et");
    app.get("/locale")
        .header("accept-language", "fr-FR")
        .await
        .assert_see("et");
    app.get("/locale")
        .header("accept-language", "garbage;;q=x")
        .await
        .assert_see("et");
}

#[laravel::test(app = create)]
async fn the_accept_language_header_is_used(app: Application) {
    app.get("/locale")
        .header("accept-language", "en-US,en;q=0.9,et;q=0.8")
        .await
        .assert_see("en");
}

#[laravel::test(app = create)]
async fn session_wins_over_header(app: Application) {
    app.get("/locale")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .header("accept-language", "et")
        .await
        .assert_see("en");
}

#[laravel::test(app = create)]
async fn unsupported_session_locale_is_ignored(app: Application) {
    app.get("/locale")
        .with_session(json!({ "laravel_rust_lang": { "locale": "fr" } }))
        .header("accept-language", "en")
        .await
        .assert_see("en");
}

#[laravel::test(app = create_with_hook)]
async fn preferred_locale_hook_is_used(app: Application) {
    app.get("/locale").await.assert_see("en");
}

#[laravel::test(app = create_with_hook)]
async fn session_wins_over_the_hook(app: Application) {
    app.get("/locale")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_see("et");
}

#[laravel::test(app = create)]
async fn negotiated_locale_is_not_stored_in_session(app: Application) {
    app.get("/locale")
        .header("accept-language", "en")
        .await
        .assert_see("en")
        .assert_session_missing("laravel_rust_lang.locale");
}

#[laravel::test(app = create_with_hook)]
async fn preferred_locale_applies_on_every_request_without_session(app: Application) {
    app.get("/locale")
        .await
        .assert_see("en")
        .assert_session_missing("laravel_rust_lang.locale");
    app.get("/locale").await.assert_see("en");
}
