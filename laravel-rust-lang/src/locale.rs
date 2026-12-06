use std::cell::Cell;
use std::future::Future;

use laravel::context::{self, Context};

use crate::config::LangConfig;

const KEY: &str = "laravel_rust_lang.locale";

tokio::task_local! {
    static LOCALE: String;
    static URL_LOCALE: UrlLocale;
}

/// The locale a URL is being built for, and whether a translated parameter had no value in it.
struct UrlLocale {
    locale: String,
    missing: Cell<bool>,
}

/// Runs `build` with `locale` as the locale that translated route parameters, such as a
/// [`Translations`](crate::Translations) slug, fill a URL in. Also returns whether one of them had
/// no value in `locale`. The scope is the synchronous call itself, so nothing outlives it and no
/// other request or task sees it.
pub(crate) fn building_url_in<R>(locale: &str, build: impl FnOnce() -> R) -> (R, bool) {
    let scope = UrlLocale {
        locale: locale.to_owned(),
        missing: Cell::new(false),
    };
    URL_LOCALE.sync_scope(scope, || {
        let built = build();
        (built, URL_LOCALE.with(|scope| scope.missing.get()))
    })
}

/// The locale a URL parameter is filled in: the one a URL is being built for, else the current one.
pub(crate) fn url_locale() -> String {
    URL_LOCALE
        .try_with(|scope| scope.locale.clone())
        .unwrap_or_else(|_| locale())
}

/// Notes that a translated route parameter had no value in the [`url_locale`].
pub(crate) fn url_parameter_missing() {
    let _ = URL_LOCALE.try_with(|scope| scope.missing.set(true));
}

/// Reads the language configuration, or `None` outside the application or
/// when `LangServiceProvider` isn't registered.
pub(crate) fn with_config<R>(read: impl FnOnce(&LangConfig) -> R) -> Option<R> {
    Context::current()?;
    laravel::config().get::<LangConfig>().map(read)
}

/// The locale for the current request, command, or job: the innermost
/// [`with_locale`] scope, else the one chosen with [`set_locale`], else the
/// configured default.
///
/// Outside an application context the default is unknown and this returns
/// `"en"`. That includes a bare `tokio::spawn`, which doesn't carry the
/// context: wrap spawned work in [`with_locale`] (inside the application) or
/// spawn it in a way that keeps the context.
#[must_use]
pub fn locale() -> String {
    if let Ok(scoped) = LOCALE.try_with(Clone::clone) {
        return scoped;
    }
    if Context::current().is_some()
        && let Some(chosen) = context::get_hidden::<String>(KEY)
    {
        return chosen;
    }
    with_config(|config| config.default_locale.clone()).unwrap_or_else(|| "en".to_owned())
}

/// Chooses the locale for the rest of the current request, command, or job.
/// An enclosing [`with_locale`] scope still wins within its future.
///
/// # Errors
///
/// Returns an error when `locale` isn't in `LANG_LOCALES`, or when called
/// outside the application.
pub fn set_locale(locale: &str) -> laravel::Result<()> {
    if Context::current().is_none() {
        return Err(laravel::abort_with(
            500,
            "laravel-rust-lang: set_locale() was called outside the application",
        ));
    }
    match with_config(|config| config.supports(locale)) {
        Some(true) => {
            context::add_hidden(KEY, locale);
            Ok(())
        }
        Some(false) => Err(laravel::abort_with(
            500,
            format!("laravel-rust-lang: `{locale}` is not listed in LANG_LOCALES"),
        )),
        None => Err(laravel::abort_with(
            500,
            "laravel-rust-lang: LangServiceProvider is not registered",
        )),
    }
}

/// Runs `future` with `locale` as the current locale. The locale is scoped to
/// `future` itself, so concurrent futures in one task don't see each other's
/// locale and a dropped future leaves nothing behind. If the locale isn't
/// supported or no application is running, `future` runs unchanged.
///
/// Inside the scope this wins over [`set_locale`], which changes the
/// request-level locale that applies again once the scope ends. Work moved to
/// a new task with `tokio::spawn` needs its own `with_locale`.
pub async fn with_locale<F: Future>(locale: &str, future: F) -> F::Output {
    if with_config(|config| config.supports(locale)) != Some(true) {
        return future.await;
    }
    LOCALE.scope(locale.to_owned(), future).await
}
