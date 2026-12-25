//! Metric families are collections of metrics with the same name but different label values.
//!
//! Each metric within a family has the same metadata, but has a unique set of label values.
//!
//! This module provides two family implementations:
//!
//! - [`Family`]: Dynamic hash-map-backed family supporting arbitrary `Eq + Hash` label sets and
//!   runtime removal (`remove`, `retain`, `clear`).
//! - [`FixedFamily`]: Lock-free, hash-free family backed by a pre-allocated slice for label sets
//!   implementing [`FixedCardinality`].

mod dynamic;
mod fixed;

pub use self::{
    dynamic::Family,
    fixed::{FixedCardinality, FixedFamily},
};

type MetricFactory<LS, M> = dyn Fn(&LS) -> M + Send + Sync + 'static;
