use std::time::Duration;

use crate::encoder::EncodeLabelSet;

/// An exemplar attached to a counter or histogram bucket sample.
#[derive(Copy, Clone)]
pub struct Exemplar<'a> {
    labels: &'a dyn EncodeLabelSet,
    value: f64,
    timestamp: Option<Duration>,
}

impl<'a> Exemplar<'a> {
    /// Creates a new [`Exemplar`] with the given labels, observed value, and optional timestamp.
    pub const fn new(
        labels: &'a dyn EncodeLabelSet,
        value: f64,
        timestamp: Option<Duration>,
    ) -> Self {
        Self { labels, value, timestamp }
    }

    /// Returns the label set associated with this exemplar.
    #[inline]
    pub const fn labels(&self) -> &'a dyn EncodeLabelSet {
        self.labels
    }

    /// Returns the observed value of this exemplar.
    #[inline]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Returns the optional timestamp when this exemplar was recorded.
    #[inline]
    pub const fn timestamp(&self) -> Option<Duration> {
        self.timestamp
    }
}
