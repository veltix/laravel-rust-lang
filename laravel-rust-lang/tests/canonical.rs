mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;
use serde_json::json;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("{} {id}", laravel_rust_lang::locale())
}

pub async fn store() -> String {
    laravel_rust_lang::locale()
}

pub async fn home() -> String {
    format!("home {}", laravel_rust_lang::locale())
}

#[laravel::auth::page(login)]
pub async fn login() -> String {
    format!("login {}", laravel_rust_lang::locale())
}

async fn link() -> laravel::Result<String> {
    laravel::url::route(login, ())
}

fn routes(root: bool) -> Application {
    support::configure()
        .with_env("LANG_DETECT_ON_ROOT", if root { "true" } else { "false" })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/", home);
                    route.get("/products/{id}", show);
                    route.post("/products/{id}", store);
                    route.get("/login", login);
                });
                route.get("/link", link);
            });
        })
        .create()
}

fn app() -> Application {
    routes(true)
}

fn app_without_detection() -> Application {
    routes(false)
}

#[laravel::test(app = app)]
async fn canonical_get_redirects_to_negotiated_locale(app: Application) {
    app.get("/products/5?x=1")
        .header("accept-language", "en")
        .await
        .assert_found()
        .assert_redirect_to("/en/products/5?x=1")
        .assert_header("x-robots-tag", "noindex");
}

#[laravel::test(app = app)]
async fn canonical_uses_session_locale(app: Application) {
    app.get("/products/5")
        .header("accept-language", "en")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_found()
        .assert_redirect_to("/tooted/5");
}

#[laravel::test(app = app)]
async fn canonical_post_is_served(app: Application) {
    app.post("/products/5")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("en");
}

#[laravel::test(app = app)]
async fn framework_link_lands_on_localized_url(app: Application) {
    app.get("/link").await.assert_ok().assert_see("/login");
    app.get("/login")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_found()
        .assert_redirect_to("/sisene");
}

#[laravel::test(app = app)]
async fn root_detects_browser_language_once(app: Application) {
    app.get("/")
        .header("accept-language", "en")
        .await
        .assert_found()
        .assert_redirect_to("/en")
        .assert_header("x-robots-tag", "noindex");
    app.get("/")
        .header("accept-language", "en")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_ok()
        .assert_see("home et");
    app.get("/").await.assert_ok().assert_see("home et");
}

#[laravel::test(app = app_without_detection)]
async fn root_detection_can_be_disabled(app: Application) {
    app.get("/")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("home et");
}
