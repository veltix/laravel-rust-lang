mod support;

use laravel::http::Request;
use laravel::inertia::{self, Page, RootPage, props};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::{Html, view};
use laravel_rust_lang::routing::LocalizedRoutes;
use laravel_rust_lang::{redirect, route};
use serde_json::{Value, json};

pub mod products {
    use laravel::prelude::*;

    pub async fn index(request: Request) -> String {
        serde_json::to_string(&laravel_rust_lang::alternates(&request)).unwrap()
    }

    pub async fn show(request: Request) -> String {
        serde_json::to_string(&laravel_rust_lang::alternates(&request)).unwrap()
    }
}

pub async fn about() -> impl IntoResponse {
    view("fixtures::hreflang", ())
}

pub async fn inertia_page() -> Page {
    inertia::render("Home", props! {})
}

pub async fn links() -> laravel::Result<String> {
    Ok([
        route!(products::show, 5)?,
        route!(products::show, 5, locale = "en")?,
        route!(products::show, 5, locale = "et")?,
    ]
    .join("\n"))
}

pub async fn go_english() -> Redirect {
    redirect!(products::show, 5, locale = "en")
}

pub async fn plain() -> &'static str {
    "plain"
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

fn app_with(domains: &'static str) -> Application {
    support::configure()
        .with_envs([("LANG_DOMAINS", domains)])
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
                    route.get("/products", products::index);
                    route.get("/products/{id}", products::show);
                    route.get("/about", about);
                    route.get("/page", inertia_page);
                });
                route.get("/links", links);
                route.get("/go", go_english);
                route.get("/plain", plain);
            });
        })
        .create()
}

fn app() -> Application {
    app_with("et=et.test,en=en.test")
}

fn app_with_port() -> Application {
    app_with("et=et.test,en=en.test:8000")
}

fn json_of(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

#[laravel::test(app = app)]
async fn route_macro_targets_locale_domain(app: Application) {
    let response = app.get("/links").header("host", "et.test").await;
    response.assert_ok();
    assert_eq!(
        response.text(),
        "http://et.test/tooted/5\nhttp://en.test/products/5\nhttp://et.test/tooted/5"
    );

    // Another domain never takes the request's port.
    let response = app.get("/links").header("host", "et.test:1234").await;
    assert_eq!(
        response.text(),
        "http://et.test:1234/tooted/5\nhttp://en.test/products/5\nhttp://et.test:1234/tooted/5"
    );

    app.get("/go")
        .header("host", "et.test:1234")
        .await
        .assert_header("location", "http://en.test/products/5");
}

#[laravel::test(app = app_with_port)]
async fn route_macro_uses_a_configured_port(app: Application) {
    let response = app.get("/links").header("host", "et.test:1234").await;
    assert_eq!(
        response.text(),
        "http://et.test:1234/tooted/5\nhttp://en.test:8000/products/5\nhttp://et.test:1234/tooted/5"
    );
    let response = app.get("/links").header("host", "en.test:8000").await;
    assert_eq!(
        response.text(),
        "http://en.test:8000/products/5\nhttp://en.test:8000/products/5\nhttp://et.test/tooted/5"
    );
}

#[laravel::test(app = app)]
async fn canonical_redirect_drops_the_request_port(app: Application) {
    app.get("/products/5?a=1")
        .header("host", "other.test:1234")
        .header("accept-language", "en")
        .await
        .assert_header("location", "http://en.test/products/5?a=1");
}

#[laravel::test(app = app_with_port)]
async fn canonical_redirect_uses_a_configured_port(app: Application) {
    app.get("/products/5")
        .header("host", "other.test:1234")
        .header("accept-language", "en")
        .await
        .assert_header("location", "http://en.test:8000/products/5");
}

#[laravel::test(app = app)]
async fn alternates_are_absolute_on_other_domain(app: Application) {
    let response = app.get("/tooted/5?page=2").header("host", "et.test:1234").await;
    response.assert_ok();
    assert_eq!(
        json_of(&response.text()),
        json!([
            { "locale": "et", "name": "Eesti", "url": "http://et.test:1234/tooted/5?page=2", "active": true },
            { "locale": "en", "name": "English", "url": "http://en.test/products/5?page=2", "active": false },
        ])
    );
}

#[laravel::test(app = app)]
async fn hreflang_points_to_each_domain(app: Application) {
    app.get("/meist?page=2")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see_html(r#"<link rel="alternate" href="http://en.test/about?page=2" hreflang="en">"#)
        .assert_see_html(r#"<link rel="alternate" href="http://et.test/meist?page=2" hreflang="et">"#)
        .assert_see_html(r#"<link rel="alternate" href="http://et.test/meist?page=2" hreflang="x-default">"#)
        .assert_see_html(r#"<meta property="og:locale" content="et">"#)
        .assert_see("[en|English|http://en.test/about?page=2|false]");
    app.get("/about")
        .header("host", "en.test")
        .await
        .assert_ok()
        .assert_see_html(r#"<link rel="alternate" href="http://et.test/meist" hreflang="x-default">"#)
        .assert_see_html(r#"<meta property="og:locale" content="en">"#);
}

#[laravel::test(app = app)]
async fn switch_from_et_domain_keeps_page_and_query(app: Application) {
    app.get("/locale/en")
        .header("host", "et.test")
        .header("referer", "http://et.test/tooted?page=2")
        .await
        .assert_header("location", "http://en.test/products?page=2")
        .assert_session_has("laravel_rust_lang.locale", "en");
    app.get("/locale/en")
        .header("host", "et.test:1234")
        .header("referer", "http://et.test:1234/tooted/5?page=2")
        .await
        .assert_header("location", "http://en.test/products/5?page=2");
    // A page that isn't localized is the same page on the other domain.
    app.get("/locale/en")
        .header("host", "et.test")
        .header("referer", "http://et.test/plain?x=1")
        .await
        .assert_header("location", "http://en.test/plain?x=1");
}

#[laravel::test(app = app)]
async fn switch_accepts_referer_from_other_locale_domain(app: Application) {
    app.get("/locale/et")
        .header("host", "et.test")
        .header("referer", "http://en.test/products/5?page=2")
        .await
        .assert_header("location", "http://et.test/tooted/5?page=2");
    app.get("/locale/et")
        .header("host", "other.test")
        .header("referer", "http://EN.test/products?page=2")
        .await
        .assert_header("location", "http://et.test/tooted?page=2");
}

#[laravel::test(app = app)]
async fn switch_rejects_foreign_referer(app: Application) {
    for referer in [
        "https://evil.example/tooted/5",
        "https://et.test/tooted/5",
        "http://user@et.test/tooted/5",
        "http://et.test//evil.example/x",
        "/tooted/5",
        "not a url",
    ] {
        app.get("/locale/en")
            .header("host", "et.test:1234")
            .header("referer", referer)
            .await
            .assert_header("location", "http://en.test/")
            .assert_session_has("laravel_rust_lang.locale", "en");
    }
    app.get("/locale/en")
        .header("host", "et.test")
        .await
        .assert_header("location", "http://en.test/");
}

#[laravel::test(app = app_with_port)]
async fn switch_goes_to_a_configured_port(app: Application) {
    app.get("/locale/en")
        .header("host", "et.test")
        .header("referer", "http://et.test/tooted/5")
        .await
        .assert_header("location", "http://en.test:8000/products/5");
    app.get("/locale/en")
        .header("host", "et.test")
        .await
        .assert_header("location", "http://en.test:8000/");
}

#[laravel::test(app = app)]
async fn inertia_lang_alternates_cross_domain(app: Application) {
    app.get("/page?x=1")
        .header("host", "en.test")
        .await
        .assert_inertia()
        .equals("lang.locale", "en")
        .equals(
            "lang.alternates",
            json!([
                { "locale": "et", "name": "Eesti", "url": "http://et.test/page?x=1", "active": false },
                { "locale": "en", "name": "English", "url": "http://en.test/page?x=1", "active": true },
            ]),
        );
}

#[cfg(feature = "database")]
mod slugs {
    use laravel::model::{create, model};
    use laravel::prelude::*;
    use laravel::testing::prelude::*;
    use laravel_rust_lang::routing::LocalizedRoutes;
    use laravel_rust_lang::slug::Localized;
    use laravel_rust_lang::{Translations, sluggable};

    laravel::db::migrations!(fn migrations = "tests/fixtures/slug-migrations");

    #[sluggable(from = title)]
    #[model]
    pub struct Post {
        pub id: i64,
        pub title: Translations,
        pub slug: Translations,
    }

    pub async fn show(post: Localized<Post>) -> String {
        post.title.get().to_owned()
    }

    // The same translations as the other tests here: the process shares one catalog.
    fn app() -> Application {
        crate::support::configure()
            .with_envs([("LANG_DOMAINS", "et=et.test,en=en.test")])
            .with_env("DATABASE_URL", "sqlite::memory:")
            .with_migrations(migrations())
            .refresh_database()
            .with_routing(|routing, _| {
                routing.web(|route| {
                    route.localized(|route| {
                        route.get("/blog/{post:slug}", show);
                    });
                });
            })
            .create()
    }

    #[laravel::test(app = app)]
    async fn slug_wrong_language_redirects_within_domain(app: Application) -> laravel::Result<()> {
        create!(Post {
            title: Translations::from([("et", "Talv Tallinnas"), ("en", "Winter in Tallinn")])
        })
        .await?;

        app.get("/blog/talv-tallinnas?ref=x")
            .header("host", "en.test:1234")
            .await
            .assert_status(301)
            .assert_header("location", "http://en.test:1234/blog/winter-in-tallinn?ref=x");
        app.get("/blog/winter-in-tallinn")
            .header("host", "et.test")
            .await
            .assert_status(301)
            .assert_header("location", "http://et.test/blog/talv-tallinnas");
        app.get("/blog/winter-in-tallinn")
            .header("host", "en.test")
            .await
            .assert_ok()
            .assert_see("Winter in Tallinn");
        Ok(())
    }
}
