use laravel::axum::routing::{MethodFilter, MethodRouter};
use laravel::routing::{Handler, RouteHandler};

/// Serves a handler under a different handler identity, so a per-locale route doesn't make
/// `url::route(handler, ..)` ambiguous. `N` is the locale's index in `LANG_LOCALES`.
#[derive(Clone)]
pub struct Variant<H, const N: usize>(pub H);

impl<H, T, const N: usize> Handler<T> for Variant<H, N>
where
    H: Handler<T>,
    T: 'static,
{
    fn into_method_router(self, filter: MethodFilter) -> MethodRouter {
        self.0.into_method_router(filter)
    }
}

impl<H: 'static, const N: usize> RouteHandler<()> for Variant<H, N> {}
