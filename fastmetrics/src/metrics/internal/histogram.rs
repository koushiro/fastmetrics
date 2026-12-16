//! Shared internal implementation for histogram-like metric types.
//!
//! It exists to reduce duplication between `Histogram` and `GaugeHistogram`
//! while keeping their externally-visible semantics intact.

use std::sync::atomic::AtomicU64;

pub use crate::raw::bucket::Bucket;
use crate::raw::{Atomic, AtomicF64};

/// Maximum number of buckets stored inline on the stack in a [`HistogramSnapshot`].
///
/// Covers [`DEFAULT_BUCKETS`](crate::raw::bucket::DEFAULT_BUCKETS) (12 buckets including `+Inf`)
/// and most common Prometheus histograms without heap allocation on every scrape.
const INLINE_BUCKETS: usize = 32;

/// Controls which bucket bounds are accepted.
#[derive(Clone, Copy, Debug)]
pub enum BoundsFilter {
    /// Reject NaN bounds; keep both negative and positive bounds.
    AllowNegative,
    /// Reject NaN bounds and also reject negative bounds.
    RejectNegative,
}

/// Histogram-like core holding bucket counters plus a `sum` accumulator.
///
/// Notes:
/// - Stored in Structure-of-Arrays (SoA) layout: immutable `upper_bounds` are kept separate from
///   mutated `counts` so binary search reads never share cache lines with concurrent atomic
///   increments.
/// - Buckets always include a `+Inf` upper bound.
/// - Bucket counts are **non-cumulative** (each observation increments exactly one bucket).
/// - Total observation count is derived by summing bucket counts in `snapshot()`, ensuring `_count`
///   always matches the cumulative `+Inf` bucket count under concurrency.
/// - `sum` is stored in an [`AtomicF64`].
pub struct HistogramCore {
    upper_bounds: Box<[f64]>,
    counts: Box<[AtomicU64]>,
    sum: AtomicF64,
}

impl HistogramCore {
    pub fn from_bounds(buckets: impl IntoIterator<Item = f64>, filter: BoundsFilter) -> Self {
        let mut upper_bounds = buckets
            .into_iter()
            .filter_map(|upper_bound| {
                if upper_bound.is_nan() {
                    return None;
                }
                match filter {
                    BoundsFilter::AllowNegative => {},
                    BoundsFilter::RejectNegative if upper_bound < 0.0 => return None,
                    BoundsFilter::RejectNegative => {},
                }
                // Normalize -0.0 to +0.0 so bounds never carry a negative zero sign bit.
                Some(if upper_bound == 0.0 { 0.0 } else { upper_bound })
            })
            .collect::<Vec<_>>();

        // sort and dedup the bounds
        upper_bounds.sort_by(|a, b| a.partial_cmp(b).expect("upper_bound must not be NaN"));
        upper_bounds.dedup();

        // ensure +Inf bucket is included
        if upper_bounds.last() != Some(&f64::INFINITY) {
            upper_bounds.push(f64::INFINITY);
        }

        let upper_bounds = upper_bounds.into_boxed_slice();
        let counts = (0..upper_bounds.len())
            .map(|_| AtomicU64::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice();

        Self { upper_bounds, counts, sum: AtomicF64::new(0.0) }
    }

    #[inline]
    pub fn observe(&self, value: f64) {
        // Increment sum
        self.sum.add(value);

        // Increment only the found bucket
        let idx = self.bucket_index(value);
        self.counts[idx].add(1);
    }

    #[inline]
    pub fn bucket_index(&self, value: f64) -> usize {
        self.upper_bounds.partition_point(|&upper_bound| upper_bound < value)
    }

    #[inline]
    pub fn snapshot(&self) -> HistogramSnapshot {
        let len = self.upper_bounds.len();
        let mut count = 0_u64;
        let buckets = if len <= INLINE_BUCKETS {
            let mut buf = [Bucket::new(0.0, 0); INLINE_BUCKETS];
            for ((dst, &upper_bound), counter) in
                buf.iter_mut().zip(self.upper_bounds.iter()).zip(self.counts.iter())
            {
                let bucket_count = counter.get();
                count = count.saturating_add(bucket_count);
                *dst = Bucket::new(upper_bound, bucket_count);
            }
            SnapshotBuckets::Inline { buckets: buf, len }
        } else {
            let mut buf = Vec::with_capacity(len);
            for (&upper_bound, counter) in self.upper_bounds.iter().zip(self.counts.iter()) {
                let bucket_count = counter.get();
                count = count.saturating_add(bucket_count);
                buf.push(Bucket::new(upper_bound, bucket_count));
            }
            SnapshotBuckets::Heap(buf)
        };
        let sum = self.sum.get();
        HistogramSnapshot { buckets, count, sum }
    }
}

// Intentionally store small snapshots inline on the stack to avoid heap allocation per scrape.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
enum SnapshotBuckets {
    Inline { buckets: [Bucket; INLINE_BUCKETS], len: usize },
    Heap(Vec<Bucket>),
}

impl SnapshotBuckets {
    #[inline]
    fn as_slice(&self) -> &[Bucket] {
        match self {
            Self::Inline { buckets, len } => &buckets[..*len],
            Self::Heap(buckets) => buckets.as_slice(),
        }
    }
}

/// A snapshot of a histogram-like metric at a point in time.
///
/// Notes:
/// - `buckets()` returns the current per-bucket counts (non-cumulative).
/// - `count()` is the total number of observations.
/// - `sum()` is the sum of all observed values.
#[derive(Clone)]
pub struct HistogramSnapshot {
    buckets: SnapshotBuckets,
    count: u64,
    sum: f64,
}

impl HistogramSnapshot {
    /// Gets the current `bucket` counts.
    #[inline]
    pub fn buckets(&self) -> &[Bucket] {
        self.buckets.as_slice()
    }

    /// Gets the current total `count` of all observations.
    #[inline]
    pub const fn count(&self) -> u64 {
        self.count
    }

    /// Gets the current `sum` of all observed values.
    #[inline]
    pub const fn sum(&self) -> f64 {
        self.sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_handles_inline_boundary_and_heap_fallback() {
        for explicit_bounds in [2, INLINE_BUCKETS - 1, INLINE_BUCKETS, INLINE_BUCKETS + 8] {
            let bounds = (1..=explicit_bounds).map(|v| v as f64);
            let core = HistogramCore::from_bounds(bounds, BoundsFilter::RejectNegative);
            core.observe(0.5);
            core.observe(explicit_bounds as f64);
            core.observe((explicit_bounds + 10) as f64);

            let snapshot = core.snapshot();
            let buckets = snapshot.buckets();
            assert_eq!(buckets.len(), explicit_bounds + 1);
            assert_eq!(buckets[0].upper_bound(), 1.0);
            assert_eq!(buckets[0].count(), 1);
            assert_eq!(buckets[explicit_bounds - 1].upper_bound(), explicit_bounds as f64);
            assert_eq!(buckets[explicit_bounds - 1].count(), 1);
            assert_eq!(buckets[explicit_bounds].upper_bound(), f64::INFINITY);
            assert_eq!(buckets[explicit_bounds].count(), 1);
            assert_eq!(snapshot.count(), 3);
            assert_eq!(
                snapshot.sum(),
                0.5 + explicit_bounds as f64 + (explicit_bounds + 10) as f64
            );
        }
    }
}
