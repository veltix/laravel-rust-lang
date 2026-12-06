//! The `translated` filter, over the fixture the JS package runs too.

mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::view::view;
use laravel_rust_lang::Translations;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../tests-shared/translated.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

async fn show(request: Request) -> laravel::Result<impl IntoResponse> {
    let value: Value = request.json()?;
    Ok(view("fixtures::translated", json!({ "value": value })))
}

fn create() -> Application {
    let config = &fixture()["config"];
    let locales = config["locales"].as_array().unwrap();
    let locales = locales
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(",");
    support::configure()
        .with_envs([
            ("LANG_LOCALES", locales.as_str()),
            ("LANG_DEFAULT_LOCALE", "en"),
            ("LANG_FALLBACK_LOCALE", config["fallback_locale"].as_str().unwrap()),
        ])
        .with_views(|views, _| {
            views.namespace("fixtures", "tests/fixtures/views");
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/translated", show);
            });
        })
        .create()
}

#[laravel::test(app = create)]
async fn filter_matches_the_shared_fixture(app: Application) {
    for case in fixture()["cases"].as_array().unwrap() {
        let locale = case["locale"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        let response = app
            .post("/translated")
            .header("accept-language", locale)
            .json(&case["value"])
            .await;
        assert_eq!(response.text().trim(), expected, "{case}");
    }
}

#[laravel::test(app = create)]
async fn get_or_fallback_in_matches_the_shared_fixture(_app: Application) {
    for case in fixture()["cases"].as_array().unwrap() {
        let Some(map) = case["value"].as_object() else { continue };
        let value: Translations = serde_json::from_value(Value::Object(map.clone())).unwrap();
        let locale = case["locale"].as_str().unwrap();
        assert_eq!(
            value.get_or_fallback_in(locale),
            case["expected"].as_str().unwrap(),
            "{case}"
        );
    }
}
