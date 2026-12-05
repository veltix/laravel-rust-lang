//! The 403 message from the application's own files, which share the process-wide catalog, so
//! they get a test binary of their own.

use laravel::auth::Access;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::{LangServiceProvider, lang_files};

async fn denied() -> laravel::Result<&'static str> {
    Access::from(false).authorize()?;
    Ok("allowed")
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
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/auth-lang")));
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/denied", denied);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn the_app_key_wins_over_the_vendor_override(app: Application) {
    app.get("/api/denied")
        .header("accept-language", "et")
        .await
        .assert_forbidden()
        .assert_json_path("message", "Sul pole siia asja.");
}

#[laravel::test(app = create)]
async fn the_vendor_override_replaces_the_package_text(app: Application) {
    app.get("/api/denied")
        .header("accept-language", "en")
        .await
        .assert_forbidden()
        .assert_json_path("message", "You may not do that.");
}
