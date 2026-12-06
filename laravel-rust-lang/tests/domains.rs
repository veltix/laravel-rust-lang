mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;

pub async fn show(Params(id): Params<u64>) -> String {
    format!("{} {id}", laravel_rust_lang::locale())
}

pub async fn untranslated() -> String {
    format!("x {}", laravel_rust_lang::locale())
}

pub async fn store_untranslated() -> String {
    format!("stored {}", laravel_rust_lang::locale())
}

pub async fn plain() -> String {
    format!("plain {}", laravel_rust_lang::locale())
}

pub async fn api_locale() -> String {
    laravel_rust_lang::locale()
}

pub async fn home() -> String {
    format!("home {}", laravel_rust_lang::locale())
}

fn app() -> Application {
    support::configure()
        .with_envs([("LANG_DOMAINS", "et=et.test,en=en.test")])
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                    route.get("/x", untranslated);
                    route.post("/x", store_untranslated);
                    route.get("/", home);
                });
                route.get("/plain", plain);
            });
            routing.api(|route| {
                route.get("/locale", api_locale);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn et_domain_serves_estonian_paths(app: Application) {
    app.get("/tooted/5")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see("et 5");
}

#[laravel::test(app = app)]
async fn en_domain_serves_english_paths(app: Application) {
    app.get("/products/5")
        .header("host", "en.test")
        .await
        .assert_ok()
        .assert_see("en 5");
}

#[laravel::test(app = app)]
async fn each_domain_has_its_home(app: Application) {
    app.get("/")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see("home et");
    app.get("/")
        .header("host", "en.test")
        .header("accept-language", "et")
        .await
        .assert_ok()
        .assert_see("home en");
    app.get("/")
        .header("host", "other.test")
        .header("accept-language", "en")
        .await
        .assert_redirect_to("http://en.test");
}

#[laravel::test(app = app)]
async fn prefixed_paths_dont_exist_in_domain_mode(app: Application) {
    for host in ["et.test", "en.test"] {
        app.get("/en/products/5").header("host", host).await.assert_not_found();
        app.get("/et/tooted/5").header("host", host).await.assert_not_found();
    }
}

#[laravel::test(app = app)]
async fn a_domain_doesnt_serve_another_locales_path(app: Application) {
    // The canonical route answers, and sends the visitor to the domain's own path.
    app.get("/products/5")
        .header("host", "et.test")
        .await
        .assert_redirect_to("http://et.test/tooted/5");
    app.get("/tooted/5").header("host", "en.test").await.assert_not_found();
}

#[laravel::test(app = app)]
async fn same_untranslated_path_on_both_domains(app: Application) {
    app.get("/x")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see("x et");
    app.get("/x")
        .header("host", "en.test")
        .await
        .assert_ok()
        .assert_see("x en");
    app.post("/x")
        .header("host", "en.test")
        .await
        .assert_ok()
        .assert_see("stored en");
}

#[laravel::test(app = app)]
async fn the_domain_wins_over_session_and_browser(app: Application) {
    app.get("/x")
        .header("host", "et.test")
        .header("accept-language", "en")
        .with_session(serde_json::json!({ "laravel_rust_lang": { "locale": "en" } }))
        .await
        .assert_ok()
        .assert_see("x et");
    app.get("/plain")
        .header("host", "et.test")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("plain et");
}

#[laravel::test(app = app)]
async fn unknown_host_canonical_redirects_to_negotiated_domain(app: Application) {
    let response = app
        .get("/products/5?a=1")
        .header("host", "other.test")
        .header("accept-language", "en")
        .await;
    response
        .assert_redirect_to("http://en.test/products/5?a=1")
        .assert_header("x-robots-tag", "noindex");
}

#[laravel::test(app = app)]
async fn unknown_host_uses_the_session_locale(app: Application) {
    app.get("/x")
        .header("host", "other.test")
        .with_session(serde_json::json!({ "laravel_rust_lang": { "locale": "et" } }))
        .await
        .assert_redirect_to("http://et.test/x");
}

#[laravel::test(app = app)]
async fn unknown_host_serves_writes_in_the_negotiated_locale(app: Application) {
    app.post("/x")
        .header("host", "other.test")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("stored en");
}

#[laravel::test(app = app)]
async fn host_case_and_default_port(app: Application) {
    app.get("/tooted/5")
        .header("host", "ET.Test:443")
        .await
        .assert_ok()
        .assert_see("et 5");
    app.get("/products/5")
        .header("host", "En.TEST:80")
        .await
        .assert_ok()
        .assert_see("en 5");
    app.get("/plain")
        .header("host", "ET.TEST")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("plain et");
}

fn app_with_ports() -> Application {
    support::configure()
        .with_envs([("LANG_DOMAINS", "et=et.test:443,en=EN.test:80")])
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/products/{id}", show);
                });
            });
        })
        .create()
}

#[laravel::test(app = app_with_ports)]
async fn configured_default_ports_and_case_still_route(app: Application) {
    app.get("/tooted/5")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see("et 5");
    app.get("/products/5")
        .header("host", "en.test")
        .await
        .assert_ok()
        .assert_see("en 5");
}

pub async fn shared_handler() -> &'static str {
    "shared"
}

pub async fn prefixed_handler() -> &'static str {
    "prefixed"
}

fn domain_mode() -> laravel::foundation::ApplicationBuilder {
    support::configure().with_envs([("LANG_DOMAINS", "et=et.test,en=en.test")])
}

#[laravel::test]
async fn one_handler_two_localized_routes_fails_boot_in_domain_mode() {
    let app = domain_mode()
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
async fn localized_inside_prefix_fails_boot_in_domain_mode() {
    let app = domain_mode()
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

    assert!(
        error.contains("can't be used inside a prefix or domain group"),
        "{error}"
    );
    assert!(error.contains("et.test/tooted"), "{error}");
    assert!(error.contains("prefixed_handler"), "{error}");
}

#[laravel::test(app = app)]
async fn a_domain_visit_doesnt_write_the_session(app: Application) {
    app.get("/tooted/5")
        .header("host", "et.test")
        .await
        .assert_ok()
        .assert_see("et 5")
        .assert_session_missing("laravel_rust_lang.locale");
}

#[laravel::test(app = app)]
async fn api_locale_is_the_domains(app: Application) {
    app.get("/api/locale")
        .header("host", "et.test")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("et");
    app.get("/api/locale")
        .header("host", "en.test")
        .header("accept-language", "et")
        .await
        .assert_ok()
        .assert_see("en");
    app.get("/api/locale")
        .header("host", "other.test")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see("en");
}
