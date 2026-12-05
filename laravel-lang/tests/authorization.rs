use laravel::auth::Access;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_lang::{LangServiceProvider, lang_files};

async fn denied() -> laravel::Result<&'static str> {
    Access::from(false).authorize()?;
    Ok("allowed")
}

async fn denied_with_a_reason() -> laravel::Result<&'static str> {
    Access::deny("You do not own this post.").authorize()?;
    Ok("allowed")
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/lang")));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/denied", denied);
                route.get("/reason", denied_with_a_reason);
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
