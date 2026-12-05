mod support;

use laravel::http::Request;
use laravel::inertia::{self, Page, RootPage, props};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::{Html, view};
use laravel_rust_lang::routing::LocalizedRoutes;
use laravel_rust_lang::{alternates, native_name};
use serde_json::{Value, json};

const ORIGIN: &str = "http://localhost";

pub async fn show(request: Request) -> String {
    serde_json::to_string(&alternates(&request)).unwrap()
}

pub async fn plain(request: Request) -> String {
    serde_json::to_string(&alternates(&request)).unwrap()
}

pub async fn page() -> impl IntoResponse {
    view("fixtures::hreflang", ())
}

pub async fn untranslated_page() -> impl IntoResponse {
    view("fixtures::hreflang", ())
}

pub async fn inertia_page() -> Page {
    inertia::render("Home", props! {})
}

pub async fn inertia_store() -> Page {
    inertia::render("Home", props! { "handler_locale" => laravel_rust_lang::locale() })
}

struct Inertia;

impl inertia::Middleware for Inertia {
    async fn share(&self, request: &Request) -> laravel::Result<inertia::Props> {
        Ok(laravel_rust_lang::inertia_props(request))
    }

    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("fixtures::app").render()
    }
}

fn app() -> Application {
    support::configure()
        .with_views(|views, _| {
            views.namespace("fixtures", "tests/fixtures/views");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(Inertia));
            });
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                    route.get("/about", page);
                    route.get("/x", inertia_page);
                    route.post("/x", inertia_store);
                    route.get("/y", untranslated_page);
                });
                route.get("/plain", plain);
                route.get("/plain-view", page);
            });
        })
        .create()
}

fn alternates_of(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

#[test]
fn native_names() {
    assert_eq!(native_name("et"), "Eesti");
    assert_eq!(native_name("en"), "English");
    assert_eq!(native_name("ru"), "Русский");
    assert_eq!(native_name("uk"), "Українська");
    assert_eq!(native_name("pt"), "Português");
    assert_eq!(native_name("xx"), "XX");
}

#[laravel::test(app = app)]
async fn alternates_on_localized_page(app: Application) {
    let response = app.get("/tooted/5?page=2").await;
    response.assert_ok();
    assert_eq!(
        alternates_of(&response.text()),
        json!([
            { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/tooted/5?page=2"), "active": true },
            { "locale": "en", "name": "English", "url": format!("{ORIGIN}/en/products/5?page=2"), "active": false },
        ])
    );
}

#[laravel::test(app = app)]
async fn alternates_on_plain_page(app: Application) {
    let response = app
        .get("/plain?page=2")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await;
    response.assert_ok();
    assert_eq!(
        alternates_of(&response.text()),
        json!([
            { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/locale/et"), "active": false },
            { "locale": "en", "name": "English", "url": format!("{ORIGIN}/locale/en"), "active": true },
        ])
    );
}

#[laravel::test(app = app)]
async fn unicode_params_round_trip(app: Application) {
    let response = app.get("/tooted/k%C3%B5ik%20asjad").await;
    response.assert_ok();
    let alternates = alternates_of(&response.text());
    assert_eq!(alternates[0]["url"], format!("{ORIGIN}/tooted/k%C3%B5ik%20asjad"));
    assert_eq!(alternates[1]["url"], format!("{ORIGIN}/en/products/k%C3%B5ik%20asjad"));
}

#[laravel::test(app = app)]
async fn switch_endpoint_sets_session_and_returns(app: Application) {
    app.get("/locale/en")
        .header("referer", format!("{ORIGIN}/tooted/5?page=2"))
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_redirect_to("/en/products/5?page=2")
        .assert_session_has("laravel_rust_lang.locale", "en");
}

#[laravel::test(app = app)]
async fn switch_endpoint_translates_unicode_referer(app: Application) {
    app.get("/locale/en")
        .header("referer", format!("{ORIGIN}/tooted/k%C3%B5ik%20asjad"))
        .await
        .assert_redirect_to("/en/products/k%C3%B5ik%20asjad");
}

#[laravel::test(app = app)]
async fn switch_endpoint_keeps_a_plain_referer(app: Application) {
    app.get("/locale/en")
        .header("referer", format!("{ORIGIN}/plain?x=1"))
        .await
        .assert_redirect_to("/plain?x=1")
        .assert_session_has("laravel_rust_lang.locale", "en");
}

#[laravel::test(app = app)]
async fn switch_endpoint_without_referer_goes_home(app: Application) {
    app.get("/locale/en").await.assert_redirect_to("/");
}

#[laravel::test(app = app)]
async fn switch_endpoint_rejects_unknown_locale(app: Application) {
    app.get("/locale/xx")
        .header("referer", format!("{ORIGIN}/tooted/5"))
        .await
        .assert_not_found()
        .assert_session_missing("laravel_rust_lang.locale");
}

#[laravel::test(app = app)]
async fn switch_endpoint_ignores_foreign_referer(app: Application) {
    for referer in [
        "https://evil.example/tooted/5",
        "http://localhost:8080/tooted/5",
        "https://localhost/tooted/5",
        "http://user@localhost/tooted/5",
        "//evil.example/x",
        "/tooted/5",
        "not a url",
        "http://localhost//evil.example/x",
    ] {
        app.get("/locale/en")
            .header("referer", referer)
            .await
            .assert_redirect_to("/")
            .assert_session_has("laravel_rust_lang.locale", "en");
    }
}

#[laravel::test(app = app)]
async fn hreflang_links_rendered(app: Application) {
    app.get("/meist?page=2")
        .await
        .assert_ok()
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/en/about?page=2" hreflang="en">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/meist?page=2" hreflang="et">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/meist?page=2" hreflang="x-default">"#
        ))
        .assert_see_html(r#"<meta property="og:locale" content="et">"#);
}

#[laravel::test(app = app)]
async fn hreflang_uses_the_route_locale(app: Application) {
    app.get("/en/about")
        .with_session(json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_ok()
        .assert_see_html(r#"<meta property="og:locale" content="en">"#)
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/meist" hreflang="x-default">"#
        ));
}

#[laravel::test(app = app)]
async fn template_alternates_function(app: Application) {
    app.get("/en/about")
        .await
        .assert_ok()
        .assert_see(&format!("[et|Eesti|{ORIGIN}/meist|false]"))
        .assert_see(&format!("[en|English|{ORIGIN}/en/about|true]"));
}

#[laravel::test(app = app)]
async fn plain_pages_have_no_hreflang(app: Application) {
    app.get("/plain-view")
        .await
        .assert_ok()
        .assert_dont_see_html("hreflang")
        .assert_see(&format!("[et|Eesti|{ORIGIN}/locale/et|true]"));
}

#[laravel::test(app = app)]
async fn inertia_alternates_prop(app: Application) {
    app.get("/en/x?x=1")
        .await
        .assert_inertia()
        .equals("lang.locale", "en")
        .equals(
            "lang.alternates",
            json!([
                { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/locale/et"), "active": false },
                { "locale": "en", "name": "English", "url": format!("{ORIGIN}/en/x?x=1"), "active": true },
            ]),
        );
}

#[laravel::test(app = app)]
async fn shared_url_switches_through_the_endpoint_but_keeps_hreflang(app: Application) {
    app.get("/en/y?page=2")
        .await
        .assert_ok()
        .assert_see(&format!("[et|Eesti|{ORIGIN}/locale/et|false]"))
        .assert_see(&format!("[en|English|{ORIGIN}/en/y?page=2|true]"))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/y?page=2" hreflang="et">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/y?page=2" hreflang="x-default">"#
        ));
}

#[laravel::test(app = app)]
async fn switching_to_a_shared_url_lands_on_it(app: Application) {
    app.get("/locale/et")
        .from("/en/x?x=1")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("lang.locale", "et");
}

#[laravel::test(app = app)]
async fn shared_url_page_agrees_with_the_handler_locale(app: Application) {
    app.get("/y")
        .await
        .assert_ok()
        .assert_see_html(r#"<meta property="og:locale" content="et">"#)
        .assert_see(&format!("[et|Eesti|{ORIGIN}/locale/et|true]"));
}

#[laravel::test(app = app)]
async fn shared_post_shares_the_handler_locale(app: Application) {
    app.post("/x")
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_inertia()
        .equals("lang.locale", "en")
        .equals("handler_locale", "en");
}
