use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::catalog::{self, LangFiles};
use crate::config::LangConfig;
use crate::middleware::resolve_locale;
use crate::switcher::{hreflang, switch_locale};

pub struct LangServiceProvider {
    files: LangFiles,
}

impl LangServiceProvider {
    /// `files` are the application's own language files, from `lang_files!("lang")`.
    #[must_use]
    pub const fn new(files: LangFiles) -> Self {
        Self { files }
    }
}

impl ServiceProvider for LangServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        catalog::set_app_files(self.files);
        if let Some(config) = app.config().get::<LangConfig>() {
            crate::routing::remember_config(config.clone());
        }
        #[cfg(feature = "minijinja")]
        app.views().minijinja(crate::frontend::register);
        app.middleware().web(|web| {
            web.append(resolve_locale);
            web.append(hreflang);
        });
        app.routing().web(|route| {
            route.get("/locale/{locale}", switch_locale);
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<LangConfig>()
            .validate()
            .map_err(|message| laravel::abort_with(500, message))?;
        catalog::validate().map_err(|message| laravel::abort_with(500, message))
    }
}
