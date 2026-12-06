mod support;

use laravel::http::Request;
use laravel::inertia::{self, Page, RootPage, props};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::{Html, view};

struct Inertia;

impl inertia::Middleware for Inertia {
    async fn share(&self, request: &Request) -> laravel::Result<inertia::Props> {
        Ok(laravel_rust_lang::inertia_props(request))
    }

    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("fixtures::app").render()
    }
}

async fn greeting() -> impl IntoResponse {
    view("fixtures::greeting", ())
}

async fn page() -> Page {
    inertia::render("Home", props! {})
}

fn create() -> Application {
    support::configure()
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
                route.get("/greeting", greeting);
                route.get("/page", page);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn template_t_function(app: Application) {
    app.get("/greeting")
        .header("accept-language", "et")
        .await
        .assert_see("Tere tulemast, Mari!")
        .assert_see("|et|")
        .assert_see("|et,en");
}

#[laravel::test(app = create)]
async fn template_plural_and_missing_key(app: Application) {
    app.get("/greeting")
        .header("accept-language", "en")
        .await
        .assert_see("2 apples")
        .assert_see("|missing.key|");
}

#[laravel::test(app = create)]
async fn inertia_shares_lang_props(app: Application) {
    app.get("/page")
        .header("accept-language", "et")
        .await
        .assert_inertia()
        .equals("lang.locale", "et")
        .equals("lang.fallback_locale", "en")
        .equals("lang.locales", ["et", "en"])
        .equals("lang.timezone", "UTC")
        .satisfies("lang.messages", |messages: serde_json::Value| {
            assert_eq!(messages["messages.welcome"], "Tere tulemast, :name!");
            assert_eq!(messages["Only in en"], "Only in en");
            assert_eq!(messages["messages.apples"]["one"], ":count õun");
            assert_eq!(messages["messages.items"]["other"], ":count items");
            let keys = messages.as_object().unwrap().keys();
            assert!(
                keys.clone()
                    .all(|key| !key.starts_with("routes.") && !key.starts_with("validation."))
            );
            assert!(keys.clone().all(|key| !key.contains("::")), "namespaces need listing");
            true
        });
}

fn create_with_files(files: &'static str) -> impl FnOnce() -> Application {
    create_with_env("LANG_FRONTEND_FILES", files)
}

fn create_with_env(name: &'static str, value: &'static str) -> impl FnOnce() -> Application {
    move || {
        support::configure()
            .with_env(name, value)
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
                    route.get("/page", page);
                });
            })
            .create()
    }
}

fn messages_only() -> Application {
    create_with_files("messages")()
}

fn messages_and_shop() -> Application {
    create_with_files("json,shop::cart")()
}

#[laravel::test(app = messages_only)]
async fn frontend_files_allowlist(app: Application) {
    app.get("/page")
        .await
        .assert_inertia()
        .satisfies("lang.messages", |messages: serde_json::Value| {
            let keys: Vec<&String> = messages.as_object().unwrap().keys().collect();
            assert!(!keys.is_empty());
            assert!(keys.iter().all(|key| key.starts_with("messages.")), "{keys:?}");
            true
        });
}

#[laravel::test(app = messages_and_shop)]
async fn namespaced_and_flat_files_are_listed_explicitly(app: Application) {
    app.get("/page")
        .header("accept-language", "et")
        .await
        .assert_inertia()
        .satisfies("lang.messages", |messages: serde_json::Value| {
            assert_eq!(messages["shop::cart.empty"], "Korv on tühi");
            assert_eq!(messages["shop::cart.checkout"], "Maksma");
            assert_eq!(messages["Welcome"], "Tere");
            assert!(messages.get("messages.welcome").is_none());
            true
        });
}

fn listing_package_validation() -> Application {
    create_with_files("messages,laravel_rust_lang::validation")()
}

#[laravel::test(app = listing_package_validation)]
async fn package_validation_messages_stay_on_the_server(app: Application) {
    app.get("/page")
        .header("accept-language", "et")
        .await
        .assert_inertia()
        .satisfies("lang.messages", |messages: serde_json::Value| {
            let keys: Vec<&String> = messages.as_object().unwrap().keys().collect();
            assert!(!keys.is_empty());
            assert!(
                keys.iter().all(|key| !key.starts_with("laravel_rust_lang::")),
                "{keys:?}"
            );
            true
        });
}

fn in_tallinn() -> Application {
    create_with_env("LANG_TIMEZONE", "Europe/Tallinn")()
}

#[laravel::test(app = in_tallinn)]
async fn inertia_shares_the_time_zone(app: Application) {
    app.get("/page")
        .await
        .assert_inertia()
        .equals("lang.timezone", "Europe/Tallinn");
}
