#![cfg(feature = "database")]

use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_rust_lang::routing::LocalizedRoutes;
use laravel_rust_lang::slug::Localized;
use laravel_rust_lang::{LangServiceProvider, Translations, lang_files, sluggable};

laravel::db::migrations!(fn migrations = "tests/fixtures/slug-migrations");

#[sluggable(from = title)]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

/// The key the extractor keeps the bound record's slugs under, for the language switcher.
const SLUGS: &str = "laravel_rust_lang.slugs";

pub async fn show(post: Localized<Post>) -> String {
    let locale = laravel_rust_lang::locale();
    // Requests run concurrently in `concurrent_requests_isolated` interleave here.
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let slugs: Option<serde_json::Value> = laravel::context::get_hidden(SLUGS);
    format!(
        "{locale} {} | {}",
        post.title.get_in(&locale).unwrap_or_default(),
        serde_json::to_string(&slugs).unwrap_or_default()
    )
}

pub async fn update(post: Localized<Post>) -> String {
    format!("updated {} {}", laravel_rust_lang::locale(), post.id)
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("LANG_DEFAULT_LOCALE", "et"),
            ("LANG_LOCALES", "et,en"),
            ("LANG_FALLBACK_LOCALE", "en"),
        ])
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/slug-lang")));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.localized(|route| {
                    route.get("/blog/{post:slug}", show);
                    route.post("/blog/{post:slug}", update);
                });
            });
        })
        .create()
}

async fn winter() -> laravel::Result<Post> {
    create!(Post {
        title: Translations::from([("et", "Talv Tallinnas"), ("en", "Winter in Tallinn")])
    })
    .await
}

#[laravel::test(app = app)]
async fn finds_by_slug_in_url_locale(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/blogi/talv-tallinnas")
        .await
        .assert_ok()
        .assert_see("et Talv Tallinnas");
    app.get("/en/blog/winter-in-tallinn")
        .await
        .assert_ok()
        .assert_see("en Winter in Tallinn");
    Ok(())
}

#[laravel::test(app = app)]
async fn english_url_with_estonian_slug_redirects_301(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/en/blog/talv-tallinnas?ref=x")
        .await
        .assert_status(301)
        .assert_redirect_to("/en/blog/winter-in-tallinn?ref=x");
    app.get("/blogi/winter-in-tallinn")
        .await
        .assert_status(301)
        .assert_redirect_to("/blogi/talv-tallinnas");
    Ok(())
}

#[laravel::test(app = app)]
async fn unknown_slug_is_404(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/en/blog/no-such-post").await.assert_not_found();
    app.get("/blogi/no-such-post").await.assert_not_found();
    Ok(())
}

#[laravel::test(app = app)]
async fn post_without_a_slug_in_the_url_locale_is_served(app: Application) -> laravel::Result<()> {
    create!(Post {
        title: Translations::from([("et", "Ainult eesti keeles")])
    })
    .await?;

    app.get("/en/blog/ainult-eesti-keeles")
        .await
        .assert_ok()
        .assert_see("en ");
    Ok(())
}

#[laravel::test(app = app)]
async fn duplicate_explicit_slugs_resolve_to_the_lowest_key(app: Application) -> laravel::Result<()> {
    let first = create!(Post {
        title: Translations::from([("et", "Esimene")]),
        slug: Translations::from([("et", "sama")])
    })
    .await?;
    create!(Post {
        title: Translations::from([("et", "Teine")]),
        slug: Translations::from([("et", "sama")])
    })
    .await?;

    app.post("/blogi/sama")
        .await
        .assert_ok()
        .assert_see(&format!("updated et {}", first.id));
    Ok(())
}

#[laravel::test(app = app)]
async fn canonical_url_with_slug_redirects_to_negotiated_locale(app: Application) -> laravel::Result<()> {
    winter().await?;

    app.get("/blog/talv-tallinnas")
        .header("accept-language", "et")
        .await
        .assert_found()
        .assert_redirect_to("/blogi/talv-tallinnas");
    app.get("/blog/talv-tallinnas")
        .header("accept-language", "en")
        .await
        .assert_found()
        .assert_redirect_to("/en/blog/talv-tallinnas");
    app.get("/en/blog/talv-tallinnas")
        .await
        .assert_status(301)
        .assert_redirect_to("/en/blog/winter-in-tallinn");
    Ok(())
}

#[laravel::test(app = app)]
async fn canonical_post_finds_the_slug_in_any_locale(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    app.post("/blog/talv-tallinnas")
        .header("accept-language", "en")
        .await
        .assert_ok()
        .assert_see(&format!("updated en {}", post.id));
    Ok(())
}

#[laravel::test(app = app)]
async fn wrong_language_slug_on_a_post_is_served_without_a_redirect(app: Application) -> laravel::Result<()> {
    let post = winter().await?;

    app.post("/en/blog/talv-tallinnas")
        .await
        .assert_ok()
        .assert_see(&format!("updated en {}", post.id));
    Ok(())
}

#[laravel::test(app = app)]
async fn concurrent_requests_isolated(app: Application) -> laravel::Result<()> {
    winter().await?;
    create!(Post {
        title: Translations::from([("et", "Kevad"), ("en", "Spring")])
    })
    .await?;

    let (et, en) = tokio::join!(app.get("/blogi/talv-tallinnas"), app.get("/en/blog/spring"));

    et.assert_ok()
        .assert_see(r#"et Talv Tallinnas | {"post":{"en":"winter-in-tallinn","et":"talv-tallinnas"}}"#);
    en.assert_ok()
        .assert_see(r#"en Spring | {"post":{"en":"spring","et":"kevad"}}"#);
    Ok(())
}
