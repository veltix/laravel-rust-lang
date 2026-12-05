use std::future::Future;

use laravel::context::{self, Context};

use crate::config::LangConfig;

const KEY: &str = "laravel_lang.locale";

/// Reads the language configuration, or `None` outside the application or
/// when `LangServiceProvider` isn't registered.
pub(crate) fn with_config<R>(read: impl FnOnce(&LangConfig) -> R) -> Option<R> {
    Context::current()?;
    laravel::config().get::<LangConfig>().map(read)
}

/// The locale for the current request, command, or job: the one chosen with
/// [`set_locale`], else the configured default (`"en"` when the package isn't
/// configured or no application is running).
#[must_use]
pub fn locale() -> String {
    if Context::current().is_some()
        && let Some(chosen) = context::get_hidden::<String>(KEY)
    {
        return chosen;
    }
    with_config(|config| config.default_locale.clone()).unwrap_or_else(|| "en".to_owned())
}

/// Chooses the locale for the rest of the current request, command, or job.
///
/// # Errors
///
/// Returns an error when `locale` isn't in `LANG_LOCALES`, or when called
/// outside the application.
pub fn set_locale(locale: &str) -> laravel::Result<()> {
    if Context::current().is_none() {
        return Err(laravel::abort_with(
            500,
            "laravel-lang: set_locale() was called outside the application",
        ));
    }
    match with_config(|config| config.supports(locale)) {
        Some(true) => {
            context::add_hidden(KEY, locale);
            Ok(())
        }
        Some(false) => Err(laravel::abort_with(
            500,
            format!("laravel-lang: `{locale}` is not listed in LANG_LOCALES"),
        )),
        None => Err(laravel::abort_with(
            500,
            "laravel-lang: LangServiceProvider is not registered",
        )),
    }
}

/// Runs `future` with `locale` as the current locale, then restores the
/// previous one (or none). If the locale can't be set, `future` runs unchanged.
pub async fn with_locale<F: Future>(locale: &str, future: F) -> F::Output {
    if Context::current().is_none() {
        return future.await;
    }
    let previous = context::get_hidden::<String>(KEY);
    let switched = set_locale(locale).is_ok();
    let output = future.await;
    if switched {
        match previous {
            Some(previous) => context::add_hidden(KEY, previous),
            None => context::forget_hidden(KEY),
        }
    }
    output
}
