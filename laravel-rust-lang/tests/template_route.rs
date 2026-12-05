mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::view;
use laravel_rust_lang::routing::LocalizedRoutes;

mod products {
    use laravel::prelude::*;

    pub async fn show(Params(id): Params<String>) -> String {
        id
    }

    pub async fn index() -> &'static str {
        "index"
    }
}

mod posts {
    use laravel::prelude::*;

    pub async fn show(Params(post): Params<String>) -> String {
        post
    }
}

mod plain {
    use laravel::prelude::*;

    pub async fn show(Params(id): Params<String>) -> String {
        id
    }
}

async fn render(Params(kind): Params<String>) -> impl IntoResponse {
    view(
        "fixtures::route",
        serde_json::json!({ "kind": kind, "post": { "id": 1, "slug": "tere" } }),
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
                    route.get("/posts/{post:slug}", posts::show);
                });
                route.get("/plain/{id}", plain::show);
                route.get("/render/{kind}", render);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn template_route_is_localized(app: Application) {
    app.get("/render/localized")
        .header("accept-language", "et")
        .await
        .assert_see("/tooted/5");
    app.get("/render/localized")
        .header("accept-language", "en")
        .await
        .assert_see("/en/products/5");
}

#[laravel::test(app = app)]
async fn template_route_explicit_locale(app: Application) {
    app.get("/render/locale")
        .header("accept-language", "et")
        .await
        .assert_see("/en/products/5");
}

#[laravel::test(app = app)]
async fn template_route_non_localized_unchanged(app: Application) {
    app.get("/render/plain")
        .header("accept-language", "en")
        .await
        .assert_see("http://localhost/plain/1");
}

#[laravel::test(app = app)]
async fn template_route_query_kwargs(app: Application) {
    app.get("/render/query")
        .header("accept-language", "et")
        .await
        .assert_see("/en/products?page=2");
}

#[laravel::test(app = app)]
async fn template_route_bare_name_and_unsupported_locale(app: Application) {
    app.get("/render/named")
        .header("accept-language", "en")
        .await
        .assert_see("/en/products?page=3");
    app.get("/render/bad").await.assert_status(500);
}

#[laravel::test(app = app)]
async fn template_route_positional_with_query_kwargs(app: Application) {
    app.get("/render/mixed")
        .header("accept-language", "et")
        .await
        .assert_see("/tooted/5?page=2");
    app.get("/render/mixed")
        .header("accept-language", "en")
        .await
        .assert_see("/en/products/5?page=2");
}

#[laravel::test(app = app)]
async fn template_route_map_param_uses_the_placeholders_field(app: Application) {
    app.get("/render/map")
        .header("accept-language", "en")
        .await
        .assert_see("/en/posts/tere");
}

#[laravel::test(app = app)]
async fn template_route_ambiguous_name_is_an_error(app: Application) {
    app.get("/render/ambiguous")
        .await
        .assert_status(500)
        .assert_see("could be the handler of more than one route");
}
