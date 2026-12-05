mod support;

use laravel::testing::prelude::*;
use laravel_rust_lang::{LangConfig, LangServiceProvider, lang_files};

fn config_of(app: &Application) -> LangConfig {
    app.config().section::<LangConfig>().clone()
}

fn with_package_defaults() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/lang")));
        })
        .create()
}

#[laravel::test(app = with_package_defaults)]
async fn defaults_match_the_spec(app: Application) {
    let config = config_of(&app);

    assert_eq!(config.default_locale, "en");
    assert_eq!(config.locales, ["en"]);
    assert_eq!(config.fallback_locale, "en");
    assert!(!config.prefix_default_locale);
    assert!(config.detect_on_root);
    assert!(config.frontend_files.is_empty());
}

fn with_overrides() -> Application {
    support::configure()
        .with_envs([("LANG_LOCALES", "en,et,ru"), ("LANG_DEFAULT_LOCALE", "en")])
        .create()
}

#[laravel::test(app = with_overrides)]
async fn env_overrides_apply(app: Application) {
    let config = config_of(&app);

    assert_eq!(config.locales, ["en", "et", "ru"]);
    assert_eq!(config.default_locale, "en");
    assert!(config.supports("ru"));
    assert!(!config.supports("fr"));
}

fn with_prefix() -> Application {
    support::configure()
        .with_config(|config, _| {
            config.section_mut::<LangConfig>().prefix_default_locale = true;
        })
        .create()
}

#[laravel::test(app = with_prefix)]
async fn app_can_override_in_with_config(app: Application) {
    assert!(config_of(&app).prefix_default_locale);
}

#[laravel::test]
async fn boot_fails_when_default_locale_is_not_in_locales() {
    let app = support::configure().with_env("LANG_DEFAULT_LOCALE", "fr").create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("`fr`"), "{error:#}");
}

#[laravel::test]
async fn boot_fails_when_fallback_locale_is_not_in_locales() {
    let app = support::configure().with_env("LANG_FALLBACK_LOCALE", "de").create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("`de`"), "{error:#}");
}

#[laravel::test]
async fn boot_fails_when_locales_is_empty() {
    let app = support::configure()
        .with_config(|config, _| config.section_mut::<LangConfig>().locales.clear())
        .create();

    assert!(app.boot().await.is_err());
}

#[laravel::test]
async fn boot_fails_when_a_locale_is_listed_twice() {
    let app = support::configure().with_env("LANG_LOCALES", "et,en,et").create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("`et` more than once"), "{error:#}");
}

#[laravel::test]
async fn boot_fails_when_a_locale_has_a_slash() {
    let app = support::configure().with_env("LANG_LOCALES", "et,en/gb").create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("`en/gb`"), "{error:#}");
}

#[laravel::test]
async fn boot_fails_when_a_locale_is_empty() {
    let app = support::configure()
        .with_config(|config, _| config.section_mut::<LangConfig>().locales.push(String::new()))
        .create();

    let error = app.boot().await.unwrap_err();

    assert!(format!("{error:#}").contains("empty"), "{error:#}");
}
