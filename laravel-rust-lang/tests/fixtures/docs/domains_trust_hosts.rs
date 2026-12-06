use laravel::foundation::ApplicationBuilder;

pub fn trust_locale_domains(application: ApplicationBuilder) -> ApplicationBuilder {
    application.with_middleware(|middleware, _| {
        // The list replaces the default (APP_URL's host), so it names that host too.
        middleware.trust_hosts(["example.com", "example.ee"]);
    })
}
