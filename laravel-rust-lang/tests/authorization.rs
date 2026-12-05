use laravel::auth::Access;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::{LangServiceProvider, lang_files};

async fn denied() -> laravel::Result<&'static str> {
    Access::from(false).authorize()?;
    Ok("allowed")
}

async fn denied_with_a_reason() -> laravel::Result<&'static str> {
    Access::deny("You do not own this post.").authorize()?;
    Ok("allowed")
}

/// A `403` page larger than the middleware reads, which names the English denial.
fn large_page() -> String {
    format!("<p>This action is unauthorized.</p>{}", "x".repeat(70 * 1024))
}

async fn large_denial() -> Response {
    Response::new(large_page())
        .with_status(StatusCode::FORBIDDEN)
        .with_header("content-type", "text/html; charset=utf-8")
}

async fn plain_denial() -> Response {
    Response::new("This action is unauthorized.").with_status(StatusCode::FORBIDDEN)
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("LANG_DEFAULT_LOCALE", "et"),
            ("LANG_LOCALES", "et,en"),
            ("LANG_FALLBACK_LOCALE", "en"),
        ])
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/lang")));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/denied", denied);
                route.get("/reason", denied_with_a_reason);
                route.get("/large", large_denial);
                route.get("/plain", plain_denial);
            });
            routing.api(|route| {
                route.get("/denied", denied);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn unauthorized_message_in_estonian(app: Application) {
    app.get("/api/denied")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_json_path("message", "Teil pole selleks toiminguks õigust.");

    app.get("/denied")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_json_path("message", "Teil pole selleks toiminguks õigust.");

    app.get("/denied")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_see("Teil pole selleks toiminguks õigust.")
        .assert_dont_see("This action is unauthorized.");
}

#[laravel::test(app = create)]
async fn english_unauthorized_untouched(app: Application) {
    app.get("/api/denied")
        .header("accept-language", "en")
        .await
        .assert_forbidden()
        .assert_json_path("message", "This action is unauthorized.");

    app.get("/denied")
        .header("accept-language", "en")
        .await
        .assert_forbidden()
        .assert_see("This action is unauthorized.");
}

#[laravel::test(app = create)]
async fn custom_denial_messages_are_untouched(app: Application) {
    app.get("/reason")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_see("You do not own this post.");
}

#[laravel::test(app = create)]
async fn large_denials_pass_through_unread(app: Application) {
    let response = app.get("/large").header("accept-language", "et").await;

    response.assert_forbidden();
    assert_eq!(response.text(), large_page());
}

#[laravel::test(app = create)]
async fn denials_that_are_not_pages_are_untouched(app: Application) {
    app.get("/plain")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_see("This action is unauthorized.");
}
