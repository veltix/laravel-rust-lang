use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel_rust_lang::{LangServiceProvider, add_namespace, lang_files};

/// The fixtures are Estonian-first; the package defaults to English only.
pub const ESTONIAN: [(&str, &str); 3] = [
    ("LANG_DEFAULT_LOCALE", "et"),
    ("LANG_LOCALES", "et,en"),
    ("LANG_FALLBACK_LOCALE", "en"),
];

#[allow(dead_code)]
pub fn configure() -> ApplicationBuilder {
    add_namespace("shop", lang_files!("tests/fixtures/shop-lang"));
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(ESTONIAN)
        .with_providers(|providers| {
            providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/lang")));
        })
        .with_routing(|routing, _| {
            routing.health("/up");
        })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
