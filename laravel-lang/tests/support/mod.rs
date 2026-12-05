use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel_lang::LangServiceProvider;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LangServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.health("/up");
        })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
