//! Renders the MiniJinja samples of `skills/laravel-rust-lang/references/minijinja.md`, which the
//! `docs-*.html` fixtures copy verbatim.

mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::view;
use laravel_rust_lang::routing::LocalizedRoutes;
use serde_json::json;

const ORIGIN: &str = "http://localhost";

mod products {
    use laravel::prelude::*;
    use laravel::view::view;

    pub async fn index() -> impl IntoResponse {
        view("fixtures::docs-language-menu", ())
    }

    pub async fn show(Params(_id): Params<String>) -> impl IntoResponse {
        view("fixtures::docs-language-switcher", ())
    }
}

async fn plain() -> impl IntoResponse {
    view("fixtures::docs-language-switcher", ())
}

async fn translating() -> impl IntoResponse {
    view(
        "fixtures::docs-translating",
        json!({
            "user": { "name": "Mari" },
            "basket": [1, 2, 3],
            "product": { "id": 5, "name": "Hiir" },
        }),
    )
}

fn app() -> Application {
    support::configure()
        .with_views(|views, _| {
            views.namespace("fixtures", "tests/fixtures/views");
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products", products::index);
                    route.get("/products/{id}", products::show);
                });
                route.get("/plain", plain);
                route.get("/translating", translating);
            });
        })
        .create()
}

#[test]
fn fixtures_match_the_reference() {
    let reference = std::fs::read_to_string("skills/laravel-rust-lang/references/minijinja.md").unwrap();
    for fixture in ["docs-language-switcher", "docs-language-menu", "docs-translating"] {
        let source = std::fs::read_to_string(format!("tests/fixtures/views/{fixture}.html")).unwrap();
        assert!(
            reference.contains(&format!("```html\n{source}```")),
            "{fixture}.html differs from references/minijinja.md"
        );
    }
}

#[laravel::test(app = app)]
async fn inline_switcher_links_each_language(app: Application) {
    let response = app.get("/tooted/5?page=2").await;
    response.assert_ok();
    let html = response.text();
    assert!(html.contains(r#"<nav aria-label="Language">"#), "{html}");
    assert!(
        html.contains(&format!(
            r#"<a href="{ORIGIN}/tooted/5?page=2" hreflang="et" lang="et"
                aria-current="page" class="font-semibold"#
        )),
        "{html}"
    );
    assert!(
        html.contains(&format!(
            r#"<a href="{ORIGIN}/en/products/5?page=2" hreflang="en" lang="en"
                class="text-zinc-600"#
        )),
        "{html}"
    );
    assert_eq!(html.matches("aria-current").count(), 1, "{html}");
    assert!(html.contains("Eesti") && html.contains("English"), "{html}");
}

#[laravel::test(app = app)]
async fn inline_switcher_uses_the_endpoint_off_localized_routes(app: Application) {
    let html = app.get("/plain").await.assert_ok().text();
    assert!(html.contains(&format!(r#"href="{ORIGIN}/locale/en""#)), "{html}");
}

#[laravel::test(app = app)]
async fn dropdown_summarizes_the_current_language(app: Application) {
    let html = app.get("/en/products").await.assert_ok().text();
    assert!(html.contains(r#"<span lang="en">English</span>"#), "{html}");
    assert!(
        html.contains(&format!(r#"<a href="{ORIGIN}/tooted" hreflang="et" lang="et""#)),
        "{html}"
    );
    assert_eq!(html.matches("aria-current").count(), 1, "{html}");
}

#[laravel::test(app = app)]
async fn translating_sample_renders(app: Application) {
    let html = app
        .get("/translating")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .text();
    assert!(html.contains("<h1>Welcome, Mari!</h1>"), "{html}");
    assert!(html.contains("<p>3 apples</p>"), "{html}");
    assert!(
        html.contains(&format!(r#"<a href="{ORIGIN}/en/products/5">Hiir</a>"#)),
        "{html}"
    );
    assert!(
        html.contains(&format!(r#"<a href="{ORIGIN}/en/products" hreflang="en""#)),
        "{html}"
    );
}
