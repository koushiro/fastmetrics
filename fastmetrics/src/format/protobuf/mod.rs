//! Prometheus protobuf exposition format using [prost](https://github.com/tokio-rs/prost) crate.

mod encoder;
#[cfg(test)]
mod tests;
mod wire;

pub use super::profile::ProtobufProfile;
use crate::{error::Result, registry::Registry};

/// Encodes metrics from a [`Registry`] into protobuf format with an explicit profile.
///
/// Grouped lazy metrics created via [`crate::metrics::lazy_group::LazyGroup`] automatically share
/// a single cached sample for the duration of the encoding pass.
pub fn encode(
    buffer: &mut impl prost::bytes::BufMut,
    registry: &Registry,
    profile: ProtobufProfile,
) -> Result<()> {
    crate::metrics::lazy_group::with_scope(|| match profile {
        ProtobufProfile::Prometheus => encoder::encode(buffer, registry),
    })
}
