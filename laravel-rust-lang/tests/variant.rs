mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::Variant;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("product {id}")
}

#[laravel::input]
pub struct Item {
    sku: String,
}

pub async fn store(request: Request) -> laravel::Result<String> {
    let item: Item = request.json()?;
    Ok(format!("stored {}", item.sku))
}

async fn link() -> laravel::Result<String> {
    laravel::url::route(show, 5)
}

fn app() -> Application {
    support::configure()
        .with_routing(|routing, _| {
            routing
                .web(|route| {
                    route.get("/products/{id}", show);
                    route.get("/en/products/{id}", Variant::<_, 1>(show));
                    route.get("/tooted/{id}", Variant::<_, 0>(show));
                    route.get("/link", link);
                    route.post("/items", store);
                    route.post("/en/items", Variant::<_, 1>(store));
                })
                .health("/up");
        })
        .create()
}

#[laravel::test(app = app)]
async fn variants_serve_the_same_handler(app: Application) {
    app.get("/en/products/5").await.assert_ok().assert_see("product 5");
    app.get("/tooted/5").await.assert_ok().assert_see("product 5");
}

#[laravel::test(app = app)]
async fn framework_route_resolves_to_the_canonical_uri(app: Application) {
    app.get("/link").await.assert_ok().assert_see("/products/5");
}

#[laravel::test(app = app)]
async fn body_reading_handler_works_through_variant(app: Application) {
    app.post("/en/items")
        .json(json!({ "sku": "A1" }))
        .await
        .assert_ok()
        .assert_see("stored A1");
}

#[laravel::test(app = app)]
async fn all_registrations_boot_together(app: Application) {
    app.get("/products/5").await.assert_ok();
    app.post("/items").json(json!({ "sku": "B2" })).await.assert_ok();
}
