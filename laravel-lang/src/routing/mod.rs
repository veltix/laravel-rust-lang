mod canonical;
mod localized;
pub(crate) mod registry;
mod variant;

pub(crate) use localized::remember_config;
pub use localized::{LocalizedRoute, LocalizedRouter, LocalizedRoutes};
pub use variant::Variant;
