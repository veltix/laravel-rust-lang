use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel_rust_lang::{LangServiceProvider, add_namespace, lang_files};

pub fn configure() -> ApplicationBuilder {
    add_namespace("shop", lang_files!("tests/fixtures/shop-lang"));
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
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
