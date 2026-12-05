use laravel::axum::routing::{MethodFilter, MethodRouter};
use laravel::routing::Handler;

/// Serves a handler under a different handler identity, so a per-locale route doesn't make
/// `url::route(handler, ..)` ambiguous.
#[derive(Clone)]
pub struct Variant<H>(pub H);

impl<H, T> Handler<T> for Variant<H>
where
    H: Handler<T>,
    T: 'static,
{
    fn into_method_router(self, filter: MethodFilter) -> MethodRouter {
        self.0.into_method_router(filter)
    }
}
