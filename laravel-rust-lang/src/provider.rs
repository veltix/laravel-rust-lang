use std::sync::atomic::{AtomicU64, Ordering};

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::catalog::{self, LangFiles};
use crate::config::LangConfig;
use crate::middleware::{resolve_api_locale, resolve_locale};
use crate::switcher::{hreflang, switch_locale};

pub struct LangServiceProvider {
    files: LangFiles,
    /// The application this provider registered, which tells its localized routes from those of
    /// other applications in the process.
    application: AtomicU64,
}

impl LangServiceProvider {
    /// `files` are the application's own language files, from `lang_files!("lang")`.
    #[must_use]
    pub const fn new(files: LangFiles) -> Self {
        Self {
            files,
            application: AtomicU64::new(0),
        }
    }
}

impl ServiceProvider for LangServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        catalog::add_namespace("laravel_rust_lang", crate::lang_files!("lang"));
        app.discover(env!("CARGO_CRATE_NAME"));
        catalog::set_app_files(self.files);
        if let Some(config) = app.config().get::<LangConfig>() {
            self.application
                .store(crate::routing::remember_config(config.clone()), Ordering::Relaxed);
        }
        #[cfg(feature = "minijinja")]
        app.views().minijinja(crate::frontend::register);
        app.middleware().web(|web| {
            web.append(resolve_locale);
            web.append(hreflang);
            web.append(crate::validation::translate_flashed_errors);
            web.append(crate::authorization::translate_unauthorized);
        });
        app.middleware().api(|api| {
            api.append(resolve_api_locale);
            api.append(crate::authorization::translate_unauthorized);
        });
        app.errors().render(crate::validation::render_invalid_input);
        app.routing().web(|route| {
            route.get("/locale/{locale}", switch_locale);
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<LangConfig>()
            .validate()
            .map_err(|message| laravel::abort_with(500, message))?;
        catalog::validate().map_err(|message| laravel::abort_with(500, message))?;
        crate::routing::check(self.application.load(Ordering::Relaxed))
            .map_err(|message| laravel::abort_with(500, message))
    }
}
