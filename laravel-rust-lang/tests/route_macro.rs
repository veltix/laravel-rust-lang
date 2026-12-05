mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;
use laravel_rust_lang::{redirect, route};

pub mod products {
    use laravel::prelude::*;

    pub async fn index() -> String {
        laravel_rust_lang::locale()
    }

    pub async fn show(Params(product): Params<u64>) -> String {
        product.to_string()
    }
}

pub async fn untranslated() {}

pub async fn other(Params(id): Params<u64>) -> String {
    id.to_string()
}

pub async fn link() -> laravel::Result<String> {
    route!(products::show, 5)
}

pub async fn shared() -> laravel::Result<String> {
    route!(untranslated)
}

pub async fn explicit() -> laravel::Result<String> {
    let english = String::from("en");
    Ok([
        route!(products::show, 5, locale = "en")?,
        route!(locale = "en", products::show, 5)?,
        route!(products::show, locale = english, 5)?,
    ]
    .join("\n"))
}

pub async fn named() -> laravel::Result<String> {
    Ok([
        route!(products::show, product = 5, tab = "x")?,
        route!(products::show, product = 5, "utm-source" = "news", r#locale = "fr")?,
    ]
    .join("\n"))
}

pub async fn non_localized() -> laravel::Result<String> {
    let ours = route!(other, 1)?;
    let framework = laravel::url::route(other, 1)?;
    Ok(format!("{}", ours == framework))
}

pub async fn unsupported() -> String {
    match route!(products::show, 5, locale = "fr") {
        Ok(url) => format!("unexpected {url}"),
        Err(error) => error.to_string(),
    }
}

pub async fn go() -> Redirect {
    redirect!(products::index)
}

pub async fn go_unsupported() -> Redirect {
    redirect!(products::index, locale = "fr")
}

fn app() -> Application {
    support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products", products::index);
                    route.get("/products/{product}", products::show);
                    route.get("/x", untranslated);
                    route.get("/link", link);
                    route.get("/shared", shared);
                    route.get("/go", go);
                });
                route.get("/other/{id}", other);
                route.get("/explicit", explicit);
                route.get("/named", named);
                route.get("/non-localized", non_localized);
                route.get("/unsupported", unsupported);
                route.get("/go-unsupported", go_unsupported);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn route_uses_current_locale(app: Application) {
    let estonian = app.get("/link").await;
    estonian.assert_ok();
    assert!(estonian.text().ends_with("/tooted/5"), "{}", estonian.text());

    let english = app.get("/en/link").await;
    english.assert_ok();
    assert!(english.text().ends_with("/en/products/5"), "{}", english.text());
}

#[laravel::test(app = app)]
async fn locale_sharing_the_canonical_route_links_to_it(app: Application) {
    let estonian = app.get("/shared").await;
    estonian.assert_ok();
    assert!(estonian.text().ends_with("/x"), "{}", estonian.text());

    let english = app.get("/en/shared").await;
    english.assert_ok();
    assert!(english.text().ends_with("/en/x"), "{}", english.text());
}

#[laravel::test(app = app)]
async fn explicit_locale_argument(app: Application) {
    let response = app.get("/explicit").await;
    response.assert_ok();
    let urls = response.text();
    for url in urls.lines() {
        assert!(url.ends_with("/en/products/5"), "{urls}");
    }
    assert_eq!(urls.lines().count(), 3);
}

#[laravel::test(app = app)]
async fn named_and_query_params_pass_through(app: Application) {
    let response = app.get("/named").await;
    response.assert_ok();
    let urls = response.text();
    let urls: Vec<&str> = urls.lines().collect();
    assert!(urls[0].ends_with("/tooted/5?tab=x"), "{urls:?}");
    assert!(urls[1].ends_with("/tooted/5?utm-source=news&locale=fr"), "{urls:?}");
}

#[laravel::test(app = app)]
async fn non_localized_handler_matches_framework(app: Application) {
    app.get("/non-localized").await.assert_ok().assert_see("true");
}

#[laravel::test(app = app)]
async fn unsupported_explicit_locale_is_error(app: Application) {
    app.get("/unsupported").await.assert_ok().assert_see("`fr`");
}

#[laravel::test(app = app)]
async fn redirect_uses_current_locale(app: Application) {
    app.get("/go").await.assert_redirect_to("/tooted");
    app.get("/en/go").await.assert_redirect_to("/en/products");
}

#[laravel::test(app = app)]
async fn redirect_to_unsupported_locale_is_server_error(app: Application) {
    app.get("/go-unsupported").await.assert_server_error();
}
