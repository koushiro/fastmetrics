//! Shared internal implementation for histogram-like metric types.
//!
//! It exists to reduce duplication between `Histogram` and `GaugeHistogram`
//! while keeping their externally-visible semantics intact.

use std::{fmt, sync::atomic::AtomicU64};

use super::atomic::{Atomic, AtomicF64};
use crate::encoder::Bucket;

/// The default buckets are tailored to broadly measure the response time (in seconds) of a network
/// service.
/// Most likely, however, you will be required to define buckets customized to your use case.
pub const DEFAULT_BUCKETS: [f64; 11] =
    [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0];

/// Creates linearly spaced histogram buckets.
///
/// This function generates `count` number of buckets, where each bucket's upper bound
/// increases by `width` from the `start` value.
///
/// # Arguments
///
/// * `start` - The upper bound of the first bucket
/// * `width` - The width (linear step) between each bucket
/// * `count` - The number of buckets to generate (must be at least 1)
///
/// # Panics
///
/// Panics if:
/// * `start` is not finite
/// * `width` is not finite or not positive
/// * `count` is less than 1
///
/// # Example
///
/// ```rust
/// # use fastmetrics::metrics::histogram::linear_buckets;
///
/// let buckets: Vec<f64> = linear_buckets(0.0, 1.0, 5).collect();
/// assert_eq!(buckets, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
/// ```
pub fn linear_buckets(start: f64, width: f64, count: usize) -> impl Iterator<Item = f64> {
    assert!(start.is_finite(), "linear buckets must have a finite start value");
    assert!(
        width.is_finite() && width > 0.0,
        "linear buckets must have a finite width greater than 0"
    );
    assert!(count >= 1, "linear buckets must have at least 1 bucket");

    (0..count).map(move |step| start + (width * (step as f64)))
}

/// Creates exponentially spaced histogram buckets.
///
/// This function generates `count` number of buckets, where each bucket's upper bound
/// increases by multiplying the previous bound by `factor`.
///
/// # Arguments
///
/// * `start` - The upper bound of the first bucket (must be positive)
/// * `factor` - The factor to multiply each bucket by (must be greater than 1)
/// * `count` - The number of buckets to generate (must be at least 1)
///
/// # Panics
///
/// Panics if:
/// * `start` is not finite or not positive
/// * `factor` is not finite or not greater than 1
/// * `count` is less than 1
///
/// # Example
///
/// ```rust
/// # use fastmetrics::metrics::histogram::exponential_buckets;
///
/// let buckets: Vec<f64> = exponential_buckets(1.0, 2.0, 4).collect();
/// assert_eq!(buckets, vec![1.0, 2.0, 4.0, 8.0]);
/// ```
pub fn exponential_buckets(start: f64, factor: f64, count: usize) -> impl Iterator<Item = f64> {
    assert!(
        start.is_finite() && start > 0.0,
        "exponential buckets must have a finite positive start value"
    );
    assert!(
        factor.is_finite() && factor > 1.0,
        "exponential buckets must have a finite factor greater than 1"
    );
    assert!(count >= 1, "exponential buckets must have at least 1 bucket");

    (0..count).map(move |step| start * factor.powi(step as i32))
}

/// Creates exponentially spaced histogram buckets between a minimum and maximum value.
///
/// This function generates `count` number of buckets, where the first bucket starts at `min`,
/// the last bucket ends at `max`, and intermediate buckets are spaced exponentially.
///
/// # Arguments
///
/// * `min` - The lower bound of the first bucket (must be finite and positive)
/// * `max` - The upper bound of the last bucket (must be finite; `>= min`, and `> min` when `count
///   > 1`)
/// * `count` - The number of buckets to generate (must be at least 1)
///
/// # Panics
///
/// Panics if:
/// * `min` is not finite or not positive
/// * `max` is not finite, is less than `min`, or is equal to `min` when `count > 1`
/// * `count` is less than 1
///
/// # Example
///
/// ```rust
/// # use fastmetrics::metrics::histogram::exponential_buckets_range;
///
/// let buckets: Vec<f64> = exponential_buckets_range(1.0, 8.0, 4).collect();
/// assert_eq!(buckets, vec![1.0, 2.0, 4.0, 8.0]);
/// ```
pub fn exponential_buckets_range(min: f64, max: f64, count: usize) -> impl Iterator<Item = f64> {
    assert!(
        min.is_finite() && min > 0.0,
        "exponential buckets must have a finite positive min value"
    );
    assert!(
        max.is_finite() && max >= min,
        "exponential buckets must have a finite max value >= min"
    );
    assert!(count >= 1, "exponential buckets must have at least 1 bucket");
    if count > 1 {
        assert!(max > min, "exponential buckets with count > 1 must have max greater than min");
    }

    // max = min * growth_factor^(bucket_count-1)
    // => growth_factor = (max/min)^(1/(bucket_count - 1))
    let factor = if count == 1 { 1.0 } else { (max / min).powf(1.0 / (count - 1) as f64) };

    (0..count).map(move |step| min * factor.powi(step as i32))
}

/// Maximum number of buckets stored inline on the stack in a [`HistogramSnapshot`].
///
/// Covers [`DEFAULT_BUCKETS`] (12 buckets including `+Inf`) and most common Prometheus histograms
/// without heap allocation on every scrape.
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

impl fmt::Debug for HistogramSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HistogramSnapshot")
            .field("buckets", &self.buckets())
            .field("count", &self.count)
            .field("sum", &self.sum)
            .finish()
    }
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

    #[test]
    fn gen_linear_buckets() {
        let cases = [(
            // linear bucket params (start, width, count)
            (0.0, 1.0, 10),
            // expected linear buckets
            vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
        )];

        for ((start, width, count), expected) in cases {
            let got = linear_buckets(start, width, count).collect::<Vec<_>>();
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn gen_exponential_buckets() {
        let cases = [
            (
                // exponential bucket params (start, factor, count)
                (1.0, 2.0, 10),
                // expected exponential buckets
                vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0],
            ),
            (
                (1.0, 3.0, 10),
                vec![1.0, 3.0, 9.0, 27.0, 81.0, 243.0, 729.0, 2187.0, 6561.0, 19683.0],
            ),
            ((1.0, 2.0, 1), vec![1.0]),
        ];

        for ((start, factor, count), expected) in cases {
            let got = exponential_buckets(start, factor, count).collect::<Vec<_>>();
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn gen_exponential_buckets_range() {
        let cases = [
            (
                // exponential bucket params (min, max, count)
                (1.0, 512.0, 10),
                // expected exponential buckets
                vec![1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0],
            ),
            (
                (1.0, 19683.0, 10),
                vec![1.0, 3.0, 9.0, 27.0, 81.0, 243.0, 729.0, 2187.0, 6561.0, 19683.0],
            ),
            ((1.0, 4.0, 1), vec![1.0]),
            ((1.0, 1.0, 1), vec![1.0]),
        ];

        for ((start, factor, count), expected) in cases {
            let got = exponential_buckets_range(start, factor, count).collect::<Vec<_>>();
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn reject_invalid_exponential_buckets_range() {
        for (min, max, count) in [
            (5.0, 1.0, 4),
            (1.0, 1.0, 2),
            (1.0, f64::INFINITY, 4),
            (1.0, f64::NAN, 4),
            (f64::INFINITY, f64::INFINITY, 1),
        ] {
            assert!(
                std::panic::catch_unwind(|| {
                    let _ = exponential_buckets_range(min, max, count);
                })
                .is_err(),
                "expected panic for ({min}, {max}, {count})"
            );
        }
    }
}
