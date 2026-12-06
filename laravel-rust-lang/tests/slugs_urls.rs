#![cfg(feature = "database")]

use laravel::http::Request;
use laravel::inertia::{self, Page, RootPage, props};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::Html;
use laravel_rust_lang::routing::LocalizedRoutes;
use laravel_rust_lang::{LangServiceProvider, Translations, alternates, lang_files, route, sluggable};
use serde_json::{Value, json};

laravel::db::migrations!(fn migrations = "tests/fixtures/slug-migrations");

const ORIGIN: &str = "http://localhost";

#[sluggable(from = title)]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

pub mod posts {
    use laravel::prelude::*;
    use laravel_rust_lang::slug::Localized;

    pub async fn show(post: Localized<super::Post>) -> impl IntoResponse {
        view("fixtures::slug-post", serde_json::json!({ "post": &*post }))
    }
}

pub async fn switcher(post: laravel_rust_lang::slug::Localized<Post>, request: Request) -> String {
    let _ = post;
    serde_json::to_string(&alternates(&request)).unwrap()
}

pub async fn links(post: Post) -> String {
    [
        route!(posts::show, &post),
        route!(posts::show, &post, locale = "en"),
        route!(posts::show, &post, locale = "et"),
    ]
    .into_iter()
    .map(|url| url.unwrap_or_else(|error| format!("error: {error}")))
    .collect::<Vec<_>>()
    .join("\n")
}

pub async fn inertia_show(post: laravel_rust_lang::slug::Localized<Post>) -> Page {
    inertia::render("Post", props! { "id" => post.id })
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

pub async fn by_id(post: Post, request: Request) -> impl IntoResponse {
    let _ = post;
    laravel_rust_lang::publish_alternates(&request);
    laravel::view::view("fixtures::hreflang", ())
}

pub async fn by_id_without_alternates(post: Post) -> impl IntoResponse {
    let _ = post;
    laravel::view::view("fixtures::hreflang", ())
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("LANG_DEFAULT_LOCALE", "et"),
            ("LANG_LOCALES", "et,en"),
            ("LANG_FALLBACK_LOCALE", "en"),
        ])
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/slug-lang")));
        })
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
                    route.get("/blog/{post:slug}/page", inertia_show);
                    route.get("/blog/by-id/{post:id}", by_id);
                    route.get("/blog/plain/{post:id}", by_id_without_alternates);
                    route.get("/blog/{post:slug}", posts::show);
                    route.get("/blog/{post:slug}/alternates", switcher);
                });
                route.get("/links/{post}", links);
            });
        })
        .create()
}

async fn winter() -> laravel::Result<Post> {
    create!(Post {
        title: Translations::from([("et", "Talv Tallinnas"), ("en", "Winter in Tallinn")])
    })
    .await
}

async fn estonian_only() -> laravel::Result<Post> {
    create!(Post {
        title: Translations::from([("et", "Ainult eesti keeles")])
    })
    .await
}

fn lines(body: &str) -> Vec<String> {
    body.lines().map(str::to_owned).collect()
}

#[laravel::test(app = app)]
async fn route_macro_uses_current_locale_slug(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    let et = app.get(format!("/links/{}", post.id)).await;
    et.assert_ok();
    assert_eq!(lines(&et.text())[0], format!("{ORIGIN}/blogi/talv-tallinnas"));

    let en = app
        .get(format!("/links/{}", post.id))
        .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await;
    en.assert_ok();
    assert_eq!(lines(&en.text())[0], format!("{ORIGIN}/en/blog/winter-in-tallinn"));
    Ok(())
}

#[laravel::test(app = app)]
async fn route_macro_explicit_locale_slug(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    let response = app.get(format!("/links/{}", post.id)).await;
    response.assert_ok();
    let body = lines(&response.text());
    assert_eq!(body[1], format!("{ORIGIN}/en/blog/winter-in-tallinn"));
    assert_eq!(body[2], format!("{ORIGIN}/blogi/talv-tallinnas"));
    Ok(())
}

#[laravel::test(app = app)]
async fn route_macro_without_a_slug_in_the_locale_fails(app: Application) -> laravel::Result<()> {
    let post = estonian_only().await?;

    let response = app.get(format!("/links/{}", post.id)).await;
    response.assert_ok();
    let body = lines(&response.text());
    assert_eq!(body[0], format!("{ORIGIN}/blogi/ainult-eesti-keeles"));
    assert!(body[1].starts_with("error: ") && body[1].contains("`en`"), "{body:?}");
    Ok(())
}

#[laravel::test(app = app)]
async fn alternates_use_each_locales_slug(app: Application) -> laravel::Result<()> {
    winter().await?;

    let response = app.get("/en/blog/winter-in-tallinn/alternates?page=2").await;
    response.assert_ok();
    let alternates: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(
        alternates,
        json!([
            { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/blogi/talv-tallinnas/alternates?page=2"), "active": false },
            { "locale": "en", "name": "English", "url": format!("{ORIGIN}/en/blog/winter-in-tallinn/alternates?page=2"), "active": true },
        ])
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn missing_english_slug_switches_via_endpoint(app: Application) -> laravel::Result<()> {
    estonian_only().await?;

    let response = app.get("/blogi/ainult-eesti-keeles").await;
    response
        .assert_ok()
        .assert_see(&format!("[et|{ORIGIN}/blogi/ainult-eesti-keeles]"))
        .assert_see(&format!("[en|{ORIGIN}/locale/en]"))
        .assert_dont_see("/en/blog/ainult-eesti-keeles");

    app.get("/locale/en")
        .from("/blogi/ainult-eesti-keeles")
        .await
        .assert_redirect_to("/en/blog/ainult-eesti-keeles");
    app.get("/locale/en")
        .from("/blogi/ainult-eesti-keeles")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("[et|");
    Ok(())
}

#[laravel::test(app = app)]
async fn hreflang_uses_per_locale_slugs(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/en/blog/winter-in-tallinn")
        .await
        .assert_ok()
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/talv-tallinnas" hreflang="et">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/en/blog/winter-in-tallinn" hreflang="en">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/talv-tallinnas" hreflang="x-default">"#
        ))
        .assert_see(&format!("[et|{ORIGIN}/blogi/talv-tallinnas]"));
    Ok(())
}

#[laravel::test(app = app)]
async fn hreflang_leaves_out_locales_without_a_slug(app: Application) -> laravel::Result<()> {
    estonian_only().await?;
    winter().await?;

    let response = app.get("/en/blog/ainult-eesti-keeles").await;
    response
        .assert_ok()
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/ainult-eesti-keeles" hreflang="et">"#
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/ainult-eesti-keeles" hreflang="x-default">"#
        ))
        .assert_dont_see_html(r#"hreflang="en""#)
        .assert_dont_see_html(r#"/en/blog/ainult-eesti-keeles" hreflang"#)
        .assert_dont_see_html(r#"/locale/en" hreflang"#)
        .assert_see(&format!("[en|{ORIGIN}/locale/en]"));

    app.get("/blogi/talv-tallinnas")
        .await
        .assert_ok()
        .assert_see_html(r#"hreflang="et""#)
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/en/blog/winter-in-tallinn" hreflang="en">"#
        ));
    Ok(())
}

#[laravel::test(app = app)]
async fn x_default_is_left_out_without_a_default_locale_slug(app: Application) -> laravel::Result<()> {
    create!(Post {
        title: Translations::from([("en", "Only English")])
    })
    .await?;

    app.get("/en/blog/only-english")
        .await
        .assert_ok()
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/en/blog/only-english" hreflang="en">"#
        ))
        .assert_dont_see_html(r#"hreflang="x-default""#)
        .assert_dont_see_html(r#"hreflang="et""#);
    Ok(())
}

#[laravel::test(app = app)]
async fn inertia_alternates_use_each_locales_slug(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/blogi/talv-tallinnas/page")
        .await
        .assert_inertia()
        .equals(
            "lang.alternates",
            json!([
                { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/blogi/talv-tallinnas/page"), "active": true },
                { "locale": "en", "name": "English", "url": format!("{ORIGIN}/en/blog/winter-in-tallinn/page"), "active": false },
            ]),
        );
    Ok(())
}

#[laravel::test(app = app)]
async fn inertia_alternates_switch_via_endpoint_without_a_slug(app: Application) -> laravel::Result<()> {
    estonian_only().await?;

    app.get("/blogi/ainult-eesti-keeles/page")
        .await
        .assert_inertia()
        .equals(
            "lang.alternates",
            json!([
                { "locale": "et", "name": "Eesti", "url": format!("{ORIGIN}/blogi/ainult-eesti-keeles/page"), "active": true },
                { "locale": "en", "name": "English", "url": format!("{ORIGIN}/locale/en"), "active": false },
            ]),
        );
    Ok(())
}

#[laravel::test(app = app)]
async fn switch_endpoint_translates_slugged_referer(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/locale/en")
        .from("/blogi/talv-tallinnas")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see(&format!("{ORIGIN}/en/blog/winter-in-tallinn|"));
    Ok(())
}

#[laravel::test(app = app)]
async fn template_route_uses_slug(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/blogi/talv-tallinnas")
        .await
        .assert_ok()
        .assert_see(&format!("{ORIGIN}/blogi/talv-tallinnas|"));
    app.get("/en/blog/winter-in-tallinn")
        .await
        .assert_ok()
        .assert_see(&format!("{ORIGIN}/en/blog/winter-in-tallinn|"));
    Ok(())
}

#[laravel::test(app = app)]
async fn concurrent_requests_build_their_own_locales_urls(app: Application) -> laravel::Result<()> {
    let post = winter().await?;
    let path = format!("/links/{}", post.id);

    let (et, en) = tokio::join!(
        app.get(&path),
        app.get(&path)
            .with_session(json!({ "laravel_rust_lang": { "locale": "en" } }))
    );
    assert_eq!(lines(&et.text())[0], format!("{ORIGIN}/blogi/talv-tallinnas"));
    assert_eq!(lines(&en.text())[0], format!("{ORIGIN}/en/blog/winter-in-tallinn"));
    Ok(())
}

#[laravel::test(app = app)]
async fn publish_alternates_adds_hreflang_on_a_field_route_without_localized(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    app.get(format!("/en/blog/by-id/{}?page=2", post.id))
        .await
        .assert_ok()
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/by-id/{}?page=2" hreflang="et">"#,
            post.id
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/en/blog/by-id/{}?page=2" hreflang="en">"#,
            post.id
        ))
        .assert_see_html(&format!(
            r#"<link rel="alternate" href="{ORIGIN}/blogi/by-id/{}?page=2" hreflang="x-default">"#,
            post.id
        ))
        .assert_see_html(r#"<meta property="og:locale" content="en">"#)
        .assert_see(&format!("[et|Eesti|{ORIGIN}/blogi/by-id/{}?page=2|false]", post.id));
    Ok(())
}

#[laravel::test(app = app)]
async fn field_route_without_localized_or_publish_alternates_has_no_hreflang(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    app.get(format!("/en/blog/plain/{}", post.id))
        .await
        .assert_ok()
        .assert_dont_see_html("hreflang")
        .assert_dont_see_html("og:locale");
    Ok(())
}
