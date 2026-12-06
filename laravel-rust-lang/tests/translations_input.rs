#![cfg(feature = "database")]

mod support;

use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::validation::{Rules, ValidatesRequest};
use laravel_rust_lang::rules::{self, LocaleRule};
use laravel_rust_lang::{LangServiceProvider, Translations, lang_files};
use serde_json::{Value, json};

laravel::db::migrations!(fn migrations = "tests/fixtures/migrations");

#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub body: Option<Translations>,
}

/// Each language's error under its own key, through `ValidatesRequest::rules`.
macro_rules! per_locale_input {
    ($name:ident, $rule:expr $(, $setting:meta)?) => {
        #[laravel::input]
        struct $name {
            #[validate(required $(, $setting)?)]
            title: Translations,
        }

        impl ValidatesRequest for $name {
            async fn authorize(_request: &Request) -> laravel::Result<bool> {
                Ok(true)
            }

            async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
                Ok(rules::per_locale(rules, "title", $rule))
            }
        }
    };
}

per_locale_input!(DefaultTitle, LocaleRule::new().required_default());
per_locale_input!(EveryTitle, LocaleRule::new().required());
per_locale_input!(ShortTitle, LocaleRule::new().max_length(5), label = "headline");

#[laravel::input]
#[validate(anyone)]
struct AllLanguages {
    #[validate(required, rules::required_locales())]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct ShortLanguages {
    #[validate(required, rules::max_length(5), label = "headline")]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct KnownLanguages {
    #[validate(required, rules::known_locales())]
    title: Translations,
}

#[laravel::input]
#[validate(anyone)]
struct Bailing {
    #[validate(bail, required, rules::required_locales(), rules::known_locales())]
    title: Translations,
}

#[laravel::input(fills = Post)]
#[validate(anyone)]
struct StorePost {
    #[validate(required, rules::required_default_locale().max_length(255))]
    title: Translations,
    body: Option<Translations>,
}

macro_rules! ok_handler {
    ($($handler:ident: $input:ty),* $(,)?) => {$(
        async fn $handler(Valid(_input): Valid<$input>) -> &'static str {
            "ok"
        }
    )*};
}

ok_handler!(
    default_title: DefaultTitle,
    every_title: EveryTitle,
    short_title: ShortTitle,
    all_languages: AllLanguages,
    short_languages: ShortLanguages,
    known_languages: KnownLanguages,
    bailing: Bailing,
);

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
                route.post("/all", all_languages);
                route.post("/short-all", short_languages);
                route.post("/known", known_languages);
                route.post("/bail", bailing);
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
        json!({"title.et": ["The title field is required in Estonian."]})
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
        json!({"title.et": ["The title field is required in Estonian."]})
    );
}

#[laravel::test(app = create)]
async fn all_locales_required_reports_missing_one_keyed_by_locale(app: Application) {
    // Review Focus 3: every locale required, a form with only `title[et]` (and a blank
    // `title[en]`) fails under `title.en` with the translated label.
    let response = app
        .post("/every")
        .from("/posts/create")
        .header("accept-language", "et")
        .form([("title[et]", "Tere"), ("title[en]", "")])
        .await;
    response.assert_redirect_back_with_errors(&["title.en"]);
    response.assert_invalid_messages(&[("title.en", "Väli pealkiri on inglise keeles kohustuslik.")]);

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

    let estonian = post_json(&app, "/api/short", "et", json!({"title": {"et": "Tere hommikust"}})).await;
    assert_eq!(
        errors(&estonian),
        json!({"title.et": ["Väli pealkiri ei tohi eesti keeles olla pikem kui 5 tähemärki."]})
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
async fn field_rules_report_one_error_naming_the_languages(app: Application) {
    let both = post_json(&app, "/api/all", "en", json!({"title": {"fi": "Moi"}})).await;
    assert_eq!(
        errors(&both),
        json!({"title": ["The title field is required in Estonian and English."]})
    );

    let estonian = post_json(&app, "/api/all", "et", json!({"title": {"fi": "Moi"}})).await;
    assert_eq!(
        errors(&estonian),
        json!({"title": ["Väli pealkiri on eesti ja inglise keeles kohustuslik."]})
    );

    let long = post_json(
        &app,
        "/api/short-all",
        "en",
        json!({"title": {"et": "Tere hommikust", "en": "Hi"}}),
    )
    .await;
    assert_eq!(
        errors(&long),
        json!({"title": ["The headline field must not be greater than 5 characters in Estonian."]})
    );

    post_json(&app, "/api/all", "en", json!({"title": {"et": "Tere", "en": "Hello"}}))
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

    let estonian = post_json(&app, "/api/known", "et", json!({"title": {"et": "Tere", "fi": "Moi"}})).await;
    assert_eq!(
        errors(&estonian),
        json!({"title": ["Väli pealkiri sisaldab toetamata keeli: fi."]})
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
async fn a_failed_request_leaves_nothing_for_the_next(app: Application) {
    // Regression: errors from a bailed request once leaked into later, valid ones.
    for _ in 0..20 {
        let failed = post_json(&app, "/api/bail", "et", json!({"title": {"et": "Tere", "fi": "Moi"}})).await;
        failed.assert_unprocessable();
        assert_eq!(
            errors(&failed),
            json!({"title": ["Väli pealkiri on inglise keeles kohustuslik."]})
        );

        post_json(&app, "/api/bail", "en", json!({"title": {"et": "Tere", "en": "Hello"}}))
            .await
            .assert_ok();
        post_json(
            &app,
            "/api/every",
            "en",
            json!({"title": {"et": "Tere", "en": "Hello"}}),
        )
        .await
        .assert_ok();
    }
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

fn create_without_provider() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/default", default_title);
                route.post("/all", all_languages);
            });
        })
        .create()
}

#[laravel::test(app = create_without_provider)]
async fn rules_fail_closed_when_the_provider_is_not_registered(app: Application) {
    let message = json!(["laravel-rust-lang: LangServiceProvider is not registered"]);

    let field = post_json(&app, "/api/all", "en", json!({"title": {"en": "Hello"}})).await;
    assert_eq!(errors(&field), json!({"title": message}));

    let per_locale = post_json(&app, "/api/default", "en", json!({"title": {"en": "Hello"}})).await;
    assert_eq!(errors(&per_locale), json!({"title": message}));
}
