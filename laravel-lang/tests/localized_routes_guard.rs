//! The registry is process-wide, so these mistakes get a test binary of their own.

mod support;

use laravel_lang::routing::LocalizedRoutes;

pub async fn shared_handler() -> &'static str {
    "shared"
}

pub async fn prefixed_handler() -> &'static str {
    "prefixed"
}

#[laravel::test]
async fn one_handler_two_localized_routes_fails_boot() {
    let app = support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/first", shared_handler);
                    route.get("/second", shared_handler);
                });
            });
        })
        .create();

    let error = format!("{:#}", app.boot().await.unwrap_err());

    assert!(error.contains("shared_handler"), "{error}");
    assert!(error.contains("`/first`") && error.contains("`/second`"), "{error}");
}

#[laravel::test]
async fn localized_inside_prefix_fails_boot() {
    let app = support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.prefix("/api").group(|route| {
                    route.localized(|route| {
                        route.get("/products", prefixed_handler);
                    });
                });
            });
        })
        .create();

    let error = format!("{:#}", app.boot().await.unwrap_err());

    assert!(error.contains("can't be used inside a prefix group"), "{error}");
    assert!(
        error.contains("prefixed_handler") && error.contains("`/tooted`"),
        "{error}"
    );
}
