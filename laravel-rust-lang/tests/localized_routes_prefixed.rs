mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("{} {id}", laravel_rust_lang::locale())
}

fn app() -> Application {
    support::configure()
        .with_env("LANG_PREFIX_DEFAULT_LOCALE", "true")
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                });
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn default_locale_is_prefixed(app: Application) {
    app.get("/et/tooted/5").await.assert_ok().assert_see("et 5");
    app.get("/tooted/5").await.assert_not_found();
}

#[laravel::test(app = app)]
async fn other_locales_are_prefixed(app: Application) {
    app.get("/en/products/5").await.assert_ok().assert_see("en 5");
}
