use laravel::Application;
use laravel_rust_lang::{LangServiceProvider, Translations, lang_files, set_locale, with_locale};

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("LANG_LOCALES", "en,et,fi"),
            ("LANG_DEFAULT_LOCALE", "en"),
            ("LANG_FALLBACK_LOCALE", "et"),
        ])
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/lang")));
        })
        .create()
}

#[laravel::test(app = create)]
async fn fallback_locale_comes_before_other_locales(_app: Application) {
    let text = Translations::from([("fi", "Moi"), ("et", "Tere")]);
    assert_eq!(text.get_or_fallback_in("en"), "Tere");
}

#[laravel::test(app = create)]
async fn locales_order_beats_key_order(_app: Application) {
    let text = Translations::from([("fi", "Moi"), ("en", "Hi")]);
    assert_eq!(text.get_or_fallback_in("et"), "Hi");
}

#[laravel::test(app = create)]
async fn any_text_is_the_last_resort(_app: Application) {
    let text = Translations::from([("de", "Hallo")]);
    assert_eq!(text.get_or_fallback_in("en"), "Hallo");
    assert_eq!(text.get(), "Hallo");
}

#[laravel::test(app = create)]
async fn get_follows_the_current_locale(_app: Application) {
    let text = Translations::from([("en", "Hi"), ("et", "Tere"), ("fi", "Moi")]);
    assert_eq!(text.get(), "Hi");

    let inside = with_locale("et", async { text.get().to_owned() }).await;
    assert_eq!(inside, "Tere");
    assert_eq!(text.get(), "Hi");

    set_locale("fi").unwrap();
    assert_eq!(text.get(), "Moi");
}

#[laravel::test(app = create)]
async fn empty_fallback_text_counts_as_missing(_app: Application) {
    let text = Translations::from([("et", ""), ("en", "Hi")]);
    assert_eq!(text.get_or_fallback_in("fi"), "Hi");
}
