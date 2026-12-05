use laravel::config::{Config, Env};
use laravel::container::Container;
use laravel::foundation::ServiceProvider;

use crate::config::LangConfig;

pub struct LangServiceProvider;

impl ServiceProvider for LangServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<LangConfig>()
            .validate()
            .map_err(|message| laravel::abort_with(500, message))
    }
}
