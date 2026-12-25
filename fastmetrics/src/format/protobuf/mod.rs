//! Prometheus protobuf exposition format.

mod encoder;
#[cfg(test)]
mod tests;
mod wire;

pub use super::profile::ProtobufProfile;
use crate::{error::Result, registry::Registry};

/// Encodes metrics from a [`Registry`] into protobuf format with an explicit profile.
///
/// Grouped lazy metrics created via [`crate::metrics::LazyGroup`] automatically share
/// a single cached sample for the duration of the encoding pass.
pub fn encode(
    buffer: &mut impl bytes::BufMut,
    registry: &Registry,
    profile: ProtobufProfile,
) -> Result<()> {
    registry.scrape(|view| match profile {
        ProtobufProfile::Prometheus => encoder::encode(buffer, view),
    })
}
