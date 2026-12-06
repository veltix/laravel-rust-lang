#![cfg(feature = "database")]

mod support;

use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_rust_lang::{LangServiceProvider, Translations, lang_files, rules};
use serde_json::{Value, json};

laravel::db::migrations!(fn migrations = "tests/fixtures/migrations");

#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub body: Option<Translations>,
}

#[laravel::input]
#[validate(anyone)]
struct DefaultTitle {
    #[validate(required, rules::required_default_locale())]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct EveryTitle {
    #[validate(required, rules::required_locales())]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct ShortTitle {
    #[validate(required, rules::each_locale().max_length(5), label = "headline")]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct KnownTitle {
    #[validate(required, rules::known_locales())]
    title: Translations,
}

#[laravel::input(fills = Post)]
#[validate(anyone)]
struct StorePost {
    #[validate(required, rules::required_default_locale().max_length(255))]
    title: Translations,
    body: Option<Translations>,
}

async fn default_title(Valid(_input): Valid<DefaultTitle>) -> &'static str {
    "ok"
}

async fn every_title(Valid(_input): Valid<EveryTitle>) -> &'static str {
    "ok"
}

async fn short_title(Valid(_input): Valid<ShortTitle>) -> &'static str {
    "ok"
}

async fn known_title(Valid(_input): Valid<KnownTitle>) -> &'static str {
    "ok"
}

async fn store(Valid(form): Valid<StorePost>) -> laravel::Result<String> {
    let post = create!(Post { ..form }).await?;
    Ok(post.id.to_string())
}

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(support::ESTONIAN)
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!(
                "tests/fixtures/translations-lang"
            )));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/default", default_title);
                route.post("/every", every_title);
            });
            routing.api(|route| {
                route.post("/default", default_title);
                route.post("/every", every_title);
                route.post("/short", short_title);
                route.post("/known", known_title);
                route.post("/posts", store);
            });
        })
        .create()
}

async fn post_json(app: &Application, uri: &str, locale: &str, body: Value) -> TestResponse {
    app.post(uri)
        .header("accept", "application/json")
        .header("accept-language", locale)
        .json(body)
        .await
}

fn errors(response: &TestResponse) -> Value {
    response.json()["errors"].clone()
}

#[laravel::test(app = create)]
async fn default_locale_required(app: Application) {
    // Review Focus 3: a form posting only `title[et]`, where `et` is the default locale.
    app.post("/default")
        .from("/posts/create")
        .header("accept-language", "en")
        .form([("title[et]", "Tere")])
        .await
        .assert_ok();

    let missing = post_json(&app, "/api/default", "en", json!({"title": {"en": "Hello"}})).await;
    missing.assert_unprocessable();
    assert_eq!(
        errors(&missing),
        json!({"title.et": ["The title field is required in Eesti."]})
    );

    let blank = post_json(
        &app,
        "/api/default",
        "en",
        json!({"title": {"et": "  ", "en": "Hello"}}),
    )
    .await;
    assert_eq!(
        errors(&blank),
        json!({"title.et": ["The title field is required in Eesti."]})
    );
}

#[laravel::test(app = create)]
async fn all_locales_required_reports_missing_one_keyed_by_locale(app: Application) {
    // Review Focus 3: `required_locales` with only `title[et]` fails under `title.en`.
    let response = app
        .post("/every")
        .from("/posts/create")
        .header("accept-language", "et")
        .form([("title[et]", "Tere")])
        .await;
    response.assert_redirect_back_with_errors(&["title.en"]);
    response.assert_invalid_messages(&[("title.en", "Väli pealkiri on keeles english kohustuslik.")]);

    let json = post_json(&app, "/api/every", "en", json!({"title": {"et": "Tere"}})).await;
    assert_eq!(
        errors(&json),
        json!({"title.en": ["The title field is required in English."]})
    );

    post_json(
        &app,
        "/api/every",
        "en",
        json!({"title": {"et": "Tere", "en": "Hello"}}),
    )
    .await
    .assert_ok();
}

#[laravel::test(app = create)]
async fn each_max_length_applies_per_language(app: Application) {
    let response = post_json(
        &app,
        "/api/short",
        "en",
        json!({"title": {"et": "Tere", "en": "Hello world"}}),
    )
    .await;
    response.assert_unprocessable();
    assert_eq!(
        errors(&response),
        json!({"title.en": ["The headline field in English must not be greater than 5 characters."]})
    );

    post_json(
        &app,
        "/api/short",
        "en",
        json!({"title": {"et": "Tere", "en": "Hello"}}),
    )
    .await
    .assert_ok();
}

#[laravel::test(app = create)]
async fn known_locales_rejects_unknown(app: Application) {
    let response = post_json(&app, "/api/known", "en", json!({"title": {"et": "Tere", "fi": "Moi"}})).await;
    response.assert_unprocessable();
    assert_eq!(
        errors(&response),
        json!({"title": ["The title field has text in unsupported languages: fi."]})
    );

    post_json(
        &app,
        "/api/known",
        "en",
        json!({"title": {"et": "Tere", "en": "Hello"}}),
    )
    .await
    .assert_ok();
}

#[laravel::test(app = create)]
async fn messages_in_estonian(app: Application) {
    let every = post_json(&app, "/api/every", "et", json!({"title": {"en": "Hello"}})).await;
    assert_eq!(
        errors(&every),
        json!({"title.et": ["Väli pealkiri on keeles eesti kohustuslik."]})
    );

    let short = post_json(&app, "/api/short", "et", json!({"title": {"et": "Tere hommikust"}})).await;
    assert_eq!(
        errors(&short),
        json!({"title.et": ["Väli pealkiri keeles eesti ei tohi olla pikem kui 5 tähemärki."]})
    );

    let known = post_json(&app, "/api/known", "et", json!({"title": {"et": "Tere", "fi": "Moi"}})).await;
    assert_eq!(
        errors(&known),
        json!({"title": ["Väli pealkiri sisaldab toetamata keeli: fi."]})
    );
}

#[laravel::test(app = create)]
async fn valid_input_fills_model(app: Application) -> laravel::Result<()> {
    let response = post_json(
        &app,
        "/api/posts",
        "en",
        json!({"title": {"et": "Tere", "en": "Hello"}, "body": {"et": "Sisu"}}),
    )
    .await;
    response.assert_ok();

    let id: i64 = response.text().parse().expect("post id");
    let post = Post::find(id).await?.expect("post exists");
    assert_eq!(post.title, Translations::from([("et", "Tere"), ("en", "Hello")]));
    assert_eq!(post.body, Some(Translations::from([("et", "Sisu")])));
    Ok(())
}
