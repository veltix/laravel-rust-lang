mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::LangConfig;
use laravel_rust_lang::routing::LocalizedRoutes;
use serde_json::json;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("{} {id}", laravel_rust_lang::locale())
}

pub async fn contact() -> String {
    laravel_rust_lang::locale()
}

pub async fn untranslated() -> String {
    laravel_rust_lang::locale()
}

pub async fn store_untranslated() -> String {
    format!("stored {}", laravel_rust_lang::locale())
}

pub async fn home() -> String {
    format!("home {}", laravel_rust_lang::locale())
}

async fn link() -> laravel::Result<String> {
    laravel::url::route(show, 5)
}

fn app() -> Application {
    support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                    route.get("/contact", contact);
                    route.get("/x", untranslated);
                    route.post("/x", store_untranslated);
                    route.get("/", home);
                });
                route.get("/link", link);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn estonian_url_serves_with_estonian_locale(app: Application) {
    app.get("/tooted/5").await.assert_ok().assert_see("et 5");
}

#[laravel::test(app = app)]
async fn english_url_serves_with_english_locale(app: Application) {
    app.get("/en/products/5").await.assert_ok().assert_see("en 5");
}

#[laravel::test(app = app)]
async fn canonical_url_is_registered_with_the_real_handler(app: Application) {
    // A canonical POST is served by the real handler; GET redirects (see tests/canonical.rs).
    app.get("/products/5").await.assert_redirect_to("/tooted/5");
}

#[laravel::test(app = app)]
async fn framework_route_links_to_the_canonical_uri(app: Application) {
    app.get("/link").await.assert_ok().assert_see("/products/5");
}

#[laravel::test(app = app)]
async fn wrong_combination_is_404(app: Application) {
    app.get("/en/tooted/5").await.assert_not_found();
    app.get("/et/tooted/5").await.assert_not_found();
}

#[laravel::test(app = app)]
async fn url_locale_wins_over_session_and_is_stored(app: Application) {
    app.get("/tooted/5")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_ok()
        .assert_see("et 5")
        .assert_session_has("laravel_rust_lang.locale", "et");
}

#[laravel::test(app = app)]
async fn untranslated_segment_uses_fallback_then_key(app: Application) {
    // `contact` is only in en/routes.json, so Estonian falls back to the English translation.
    app.get("/get-in-touch").await.assert_ok().assert_see("et");
    app.get("/en/get-in-touch").await.assert_ok().assert_see("en");
    // `x` is in neither file, so the segment itself is kept.
    app.get("/en/x").await.assert_ok().assert_see("en");
}

#[laravel::test(app = app)]
async fn shared_url_redirects_to_the_remembered_locale(app: Application) {
    app.get("/x?q=1&b=%20")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_found()
        .assert_redirect_to("/en/x?q=1&b=%20")
        .assert_header("x-robots-tag", "noindex")
        .assert_session_has("laravel_rust_lang.locale", "en");
}

#[laravel::test(app = app)]
async fn shared_root_redirects_to_the_remembered_locale(app: Application) {
    app.get("/")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_found()
        .assert_redirect_to("/en")
        .assert_session_has("laravel_rust_lang.locale", "en");
}

#[laravel::test(app = app)]
async fn shared_url_without_a_choice_is_served_and_not_remembered(app: Application) {
    app.get("/x")
        .await
        .assert_ok()
        .assert_see("et")
        .assert_session_missing("laravel_rust_lang.locale");
}

#[laravel::test(app = app)]
async fn shared_url_in_its_own_locale_is_served(app: Application) {
    app.get("/x")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_ok()
        .assert_see("et");
}

#[laravel::test(app = app)]
async fn shared_post_is_served_in_the_remembered_locale(app: Application) {
    app.post("/x")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_ok()
        .assert_see("stored en")
        .assert_session_has("laravel_rust_lang.locale", "en");
    app.post("/x")
        .await
        .assert_ok()
        .assert_see("stored et")
        .assert_session_missing("laravel_rust_lang.locale");
}

#[laravel::test(app = app)]
async fn switching_back_to_a_shared_url_is_served(app: Application) {
    app.get("/locale/et")
        .from("/en/x")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_redirect_to("/x");
    app.get("/locale/et")
        .from("/en/x")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("et")
        .assert_session_has("laravel_rust_lang.locale", "et");
}

#[laravel::test]
async fn more_than_16_locales_fails_boot() {
    let app = support::configure()
        .with_config(|config, _| {
            let locales = &mut config.section_mut::<LangConfig>().locales;
            locales.extend((0..15).map(|n| format!("l{n}")));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                });
            });
        })
        .create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("16"), "{error:#}");
}
