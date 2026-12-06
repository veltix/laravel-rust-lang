use std::cell::RefCell;
use std::future::Future;
use std::marker::PhantomData;

use laravel::context::{self, Context};

use crate::config::LangConfig;

const KEY: &str = "laravel_rust_lang.locale";

tokio::task_local! {
    static LOCALE: String;
}

thread_local! {
    /// The locale a URL is being built for, and whether a translated parameter had no value in
    /// it. Only set by [`UrlScope`] around a synchronous URL build, so no other request sees it.
    static URL_LOCALE: RefCell<Option<(String, bool)>> = const { RefCell::new(None) };
}

/// While alive, translated route parameters, such as a [`Translations`](crate::Translations)
/// slug, fill URLs in its locale. Dropping it restores the enclosing scope. It isn't `Send`, so it
/// can't be held across an `.await` in a spawned task.
pub(crate) struct UrlScope {
    previous: Option<(String, bool)>,
    _not_send: PhantomData<*const ()>,
}

impl UrlScope {
    pub(crate) fn enter(locale: &str) -> Self {
        let previous = URL_LOCALE.with(|current| current.replace(Some((locale.to_owned(), false))));
        Self {
            previous,
            _not_send: PhantomData,
        }
    }

    /// Whether a translated parameter had no value in the scope's locale.
    pub(crate) fn missing(&self) -> bool {
        URL_LOCALE.with(|current| current.borrow().as_ref().is_some_and(|(_, missing)| *missing))
    }
}

impl Drop for UrlScope {
    fn drop(&mut self) {
        let previous = self.previous.take();
        URL_LOCALE.with(|current| *current.borrow_mut() = previous);
    }
}

/// The locale a URL parameter is filled in: the [`UrlScope`]'s, else the current one.
pub(crate) fn url_locale() -> String {
    URL_LOCALE
        .with(|current| current.borrow().as_ref().map(|(locale, _)| locale.clone()))
        .unwrap_or_else(locale)
}

/// Notes that a translated route parameter had no value in the [`url_locale`].
pub(crate) fn url_parameter_missing() {
    URL_LOCALE.with(|current| {
        if let Some((_, missing)) = current.borrow_mut().as_mut() {
            *missing = true;
        }
    });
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
