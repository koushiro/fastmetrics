//! Text exposition format.

mod collision;
mod config;
mod encoder;
mod names;
#[cfg(test)]
mod tests;
mod write;

use std::fmt;

pub use super::profile::{EscapingScheme, TextProfile};
use crate::{error::Result, registry::Registry};

/// Encodes metrics from a [`Registry`] into text format with an explicit profile.
///
/// Grouped lazy metrics created via [`crate::metrics::lazy_group::LazyGroup`] automatically share
/// a single cached sample for the duration of the encoding pass.
///
/// # Arguments
///
/// - `writer`: Output destination implementing [`fmt::Write`].
/// - `registry`: Source registry.
/// - `profile`: Text format profile selection.
///
/// # Returns
///
/// Returns `Ok(())` on success, or an [`Error`](crate::error::Error) if writing fails.
///
/// # Examples
///
/// ```rust
/// # use fastmetrics::{
/// #     error::Result,
/// #     format::text::{self, TextProfile},
/// #     metrics::counter::Counter,
/// #     registry::Registry,
/// # };
/// #
/// # fn main() -> Result<()> {
/// let mut registry = Registry::default();
///
/// // Register a counter
/// let requests = <Counter>::default();
/// registry.register(
///     "http_requests_total",
///     "Total number of HTTP requests",
///     requests.clone(),
/// )?;
/// // Update a counter
/// requests.inc();
///
/// // Encode metrics in Prometheus text format
/// let mut output = String::new();
/// text::encode(&mut output, &registry, TextProfile::PrometheusV0_0_4)?;
///
/// // Encode metrics in OpenMetrics text format
/// let mut output = String::new();
/// text::encode(&mut output, &registry, TextProfile::default())?;
/// # Ok(())
/// # }
/// ```
pub fn encode(
    writer: &mut impl fmt::Write,
    registry: &Registry,
    profile: TextProfile,
) -> Result<()> {
    crate::metrics::lazy_group::with_scope(|| encoder::encode(writer, registry, profile.into()))
}
