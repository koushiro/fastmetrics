//! Prometheus protobuf exposition format using [prost](https://github.com/tokio-rs/prost) crate.

mod encoder;
#[cfg(test)]
mod tests;
mod wire;

pub use super::profile::ProtobufProfile;
use crate::{error::Result, registry::Registry};

/// Data models that are automatically generated from [Prometheus protobuf schema].
///
/// [Prometheus protobuf schema]: https://github.com/prometheus/client_model/blob/master/io/prometheus/client/metrics.proto
#[allow(missing_docs)]
#[allow(clippy::all)]
mod prometheus_data_model {
    include!(concat!(env!("OUT_DIR"), "/io.prometheus.client.rs"));
}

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
