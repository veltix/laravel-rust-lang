//! The registry is process-wide, so these mistakes get a test binary of their own.

mod support;

use laravel::prelude::Params;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;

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

pub async fn partial() -> &'static str {
    "partial"
}
pub async fn suffixed(Params(name): Params<String>) -> String {
    name
}
pub async fn optional() -> &'static str {
    "optional"
}
pub async fn wildcard() -> &'static str {
    "wildcard"
}
pub async fn field() -> &'static str {
    "field"
}

#[laravel::test]
async fn placeholder_shapes_boot() {
    let app = support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/posts/post-{id}", partial);
                    route.get("/files/file-{name}", suffixed);
                    route.get("/maybe/{x?}", optional);
                    route.get("/{{draft}}/{id}", escaped);
                    route.get("/rest/{*x}", wildcard);
                    route.get("/articles/{post:slug}", field);
                });
            });
        })
        .create();

    app.boot().await.unwrap();
}

pub async fn escaped() -> &'static str {
    "escaped"
}

pub async fn account_products(Params(account): Params<String>) -> String {
    account
}

#[laravel::test]
async fn localized_inside_parameterised_domain_boots_and_serves() {
    let app = support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.domain("{account}.example.com").group(|route| {
                    route.localized(|route| {
                        route.get("/products", account_products);
                    });
                });
            });
        })
        .create();

    app.boot().await.unwrap();
    app.get("http://acme.example.com/tooted")
        .await
        .assert_ok()
        .assert_see("acme");
    app.get("http://acme.example.com/en/products")
        .await
        .assert_ok()
        .assert_see("acme");
}

#[laravel::test]
async fn localized_inside_prefix_on_a_parameterised_domain_fails_boot() {
    let app = support::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.domain("{account}.example.com").prefix("/admin").group(|route| {
                    route.localized(|route| {
                        route.get("/products", account_products);
                    });
                });
            });
        })
        .create();

    let error = format!("{:#}", app.boot().await.unwrap_err());

    assert!(error.contains("can't be used inside a prefix group"), "{error}");
}
