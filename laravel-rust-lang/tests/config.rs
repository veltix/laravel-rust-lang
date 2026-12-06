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
    assert_eq!(config.timezone, "UTC");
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

fn with_tallinn_time() -> Application {
    support::configure()
        .with_env("LANG_TIMEZONE", "Europe/Tallinn")
        .create()
}

#[laravel::test(app = with_tallinn_time)]
async fn timezone_comes_from_the_environment(app: Application) {
    assert_eq!(config_of(&app).timezone, "Europe/Tallinn");
}

#[laravel::test]
async fn boot_fails_when_the_timezone_is_unknown() {
    let app = support::configure()
        .with_env("LANG_TIMEZONE", "Europe/Atlantis")
        .create();

    let error = format!("{:#}", app.boot().await.unwrap_err());

    assert!(
        error.contains("LANG_TIMEZONE") && error.contains("`Europe/Atlantis`"),
        "{error}"
    );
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

fn domain_app(domains: &str) -> Application {
    support::configure()
        .with_envs([("LANG_LOCALES", "en,et"), ("LANG_DOMAINS", domains)])
        .create()
}

async fn boot_error(domains: &str) -> String {
    format!("{:#}", domain_app(domains).boot().await.unwrap_err())
}

#[laravel::test]
async fn domains_are_off_by_default() {
    let app = support::configure().create();
    let config = config_of(&app);

    assert!(!config.domain_mode());
    assert!(config.domains().is_empty());
}

#[laravel::test]
async fn domains_parse_locale_host_pairs() {
    let app = domain_app("et=example.ee, en=example.com");
    app.boot().await.unwrap();
    let config = config_of(&app);

    assert!(config.domain_mode());
    assert_eq!(config.domains().len(), 2);
    assert_eq!(config.domain_of("et"), Some("example.ee"));
    assert_eq!(config.domain_of("en"), Some("example.com"));
    assert_eq!(config.domain_of("ru"), None);
}

#[laravel::test]
async fn boot_fails_when_a_locale_has_no_domain() {
    assert!(
        boot_error("et=example.ee")
            .await
            .contains("no domain for the locale `en`")
    );
}

#[laravel::test]
async fn boot_fails_for_a_domain_of_an_unknown_locale() {
    assert!(
        boot_error("et=example.ee,en=example.com,ru=example.ru")
            .await
            .contains("`ru`")
    );
}

#[laravel::test]
async fn boot_fails_for_duplicate_hosts() {
    assert!(
        boot_error("et=Example.com,en=example.com:443")
            .await
            .contains("more than once")
    );
}

#[laravel::test]
async fn boot_fails_for_invalid_hosts() {
    for bad in [
        "et=https://example.ee,en=example.com",
        "et=example.ee/x,en=example.com",
        "et=example.ee:,en=example.com",
        "et=,en=example.com",
        "et",
        "et=a b,en=example.com",
        "=x,et=a.test,en=b.test",
    ] {
        assert!(boot_error(bad).await.contains("LANG_DOMAINS"), "{bad}");
    }
}

#[laravel::test]
async fn boot_fails_for_hosts_differing_only_by_port() {
    for bad in ["et=a.test:8000,en=a.test:9000", "et=a.test,en=A.test:8000"] {
        assert!(
            boot_error(bad)
                .await
                .contains("LANG_DOMAINS hosts must differ by more than their port"),
            "{bad}"
        );
    }
}

#[laravel::test]
async fn locale_of_host_ignores_case_and_ports() {
    let app = domain_app("et=Example.EE,en=example.com:8080");
    app.boot().await.unwrap();
    let config = config_of(&app);

    assert_eq!(config.locale_of_host("example.ee"), Some("et"));
    assert_eq!(config.locale_of_host("EXAMPLE.ee"), Some("et"));
    assert_eq!(config.locale_of_host("example.ee:443"), Some("et"));
    assert_eq!(config.locale_of_host("example.ee:80"), Some("et"));
    // As the router matches a domain route: by host, whatever the port.
    assert_eq!(config.locale_of_host("example.ee:8080"), Some("et"));
    assert_eq!(config.locale_of_host("example.com:8080"), Some("en"));
    assert_eq!(config.locale_of_host("example.com"), Some("en"));
    assert_eq!(config.locale_of_host("other.test"), None);
}

#[laravel::test]
async fn empty_domains_mean_path_mode() {
    let app = domain_app("");
    app.boot().await.unwrap();
    let config = config_of(&app);

    assert!(!config.domain_mode());
    assert!(config.domains().is_empty());
}

#[laravel::test]
async fn a_trailing_comma_in_domains_is_ignored() {
    let app = domain_app("et=a.test,en=b.test,");
    app.boot().await.unwrap();
    let config = config_of(&app);

    assert!(config.domain_mode());
    assert_eq!(config.domains().len(), 2);
    assert_eq!(config.domain_of("et"), Some("a.test"));
}

#[laravel::test]
async fn boot_fails_for_a_duplicate_locale_in_domains() {
    assert!(
        boot_error("et=a.test,et=b.test,en=c.test")
            .await
            .contains("lists `et` more than once"),
    );
}

#[laravel::test]
async fn boot_fails_for_an_entry_with_two_equals_signs() {
    assert!(boot_error("et=a=b,en=b.test").await.contains("LANG_DOMAINS"));
}

#[laravel::test]
async fn boot_names_the_unknown_locale_of_a_domain() {
    assert!(
        boot_error("et=a.test,en=b.test,ru=c.test")
            .await
            .contains("`ru`, which is not in LANG_LOCALES")
    );
}
