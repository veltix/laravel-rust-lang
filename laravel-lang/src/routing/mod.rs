mod canonical;
pub(crate) mod localized;
pub(crate) mod registry;
mod variant;

pub(crate) use localized::remember_config;
pub use localized::{LocalizedRoute, LocalizedRouter, LocalizedRoutes};
pub(crate) use registry::check;
pub use variant::Variant;
