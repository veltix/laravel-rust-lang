//! The registry is shared by every application in the process, so a domain app built after a
//! path-prefix app still gets the domain mode's URLs.
mod support;

use laravel::http::Request;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;

pub async fn show(request: Request) -> String {
    laravel_rust_lang::alternates(&request)
        .into_iter()
        .map(|found| found.url)
        .collect::<Vec<_>>()
        .join("\n")
}

fn app_with(envs: &[(&'static str, &'static str)]) -> Application {
    support::configure()
        .with_envs(envs.iter().copied())
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                });
            });
        })
        .create()
}

#[laravel::test]
async fn a_domain_app_after_a_path_app_keeps_the_locale_ports() {
    let path_app = app_with(&[]);
    path_app.boot().await.unwrap();
    path_app.get("/tooted/5").await.assert_ok();

    let domain_app = app_with(&[("LANG_DOMAINS", "et=et.test,en=en.test:8000")]);
    domain_app.boot().await.unwrap();

    let response = domain_app.get("/products/5").header("host", "en.test:8000").await;
    response.assert_ok();
    assert_eq!(
        response.text(),
        "http://et.test/tooted/5\nhttp://en.test:8000/products/5"
    );
}
