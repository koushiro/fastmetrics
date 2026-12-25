//! Core metric types and traits.
//!
//! This module provides the fundamental metric types specified by Prometheus/OpenMetrics:
//!
//! - [`Counter`] ([`counter`]): Monotonically increasing values (e.g., request count)
//! - [`Gauge`] ([`gauge`]): Values that can go up and down (e.g., temperature)
//! - [`StateSet`] ([`state_set`]): A set of states that can be active/inactive
//! - [`Info`] ([`info`]): Static key-value information about the target
//! - [`Histogram`] ([`histogram`]): Statistical distribution of values
//! - [`GaugeHistogram`] ([`gauge_histogram`]): Like histogram, allowing negative observations
//! - [`Unknown`] ([`unknown`]): Untyped metric for third-party values whose type is unknown
//! - [`summary`] (Not Implemented): Placeholder documenting why summaries are omitted
//!
//! The module also provides composition primitives:
//!
//! - [`Family`] ([`family`]): Dynamic hash-map-backed collections of metrics with distinct label
//!   sets
//! - [`FixedFamily`] ([`family`]): Lock-free, hash-free metric families for
//!   [`FixedCardinality`](family::FixedCardinality) label sets
//! - [`LazyGroup`] ([`lazy_group`]): Scrape-scoped shared sampling for lazy counters and gauges
//!
//! Core metric types are re-exported directly at `fastmetrics::metrics`, while each submodule
//! exposes type-specific traits and helpers (such as [`histogram::exponential_buckets`] and
//! [`state_set::StateSetValue`]).

pub mod family;
mod internal;
pub mod lazy_group;
mod types;

pub use self::{
    family::{Family, FixedFamily},
    lazy_group::LazyGroup,
    types::{
        counter::{ConstCounter, Counter, LazyCounter},
        gauge::{ConstGauge, Gauge, LazyGauge},
        gauge_histogram::GaugeHistogram,
        histogram::Histogram,
        info::Info,
        state_set::{ConstStateSet, StateSet},
        unknown::Unknown,
        *,
    },
};

#[cfg(test)]
fn check_text_encoding<S, H>(setup: S, handle: H)
where
    S: Fn(&mut crate::registry::Registry),
    H: Fn(String),
{
    use crate::{
        format::text::{self, TextProfile},
        registry::Registry,
    };

    let mut registry = Registry::default();

    setup(&mut registry);

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();

    handle(output);
}
