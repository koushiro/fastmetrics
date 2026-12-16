//! Grouped lazy metrics.
//!
//! `LazyGroup` allows you to bind a set of scrape-time (lazy) metrics to a single shared sampling
//! operation *per scrape*.
//!
//! This is particularly useful for process/system metrics where one OS query can produce a full
//! snapshot struct, and multiple metrics should read different fields from that snapshot without
//! re-reading the OS for each metric.
//!
//! The sharing is scrape-scoped: it relies on the encoder entrypoint installing a scrape context
//! (e.g. `format::text::encode`).
//!
//! If no scrape context is active (e.g. calling `fetch()` directly), grouped metrics will fall back
//! to sampling on every call.
//!
//! # Note
//!
//! This module intentionally only provides the *grouping* primitive. The concrete metric types are
//! unified into `metrics::gauge::LazyGauge` and `metrics::counter::LazyCounter`.
//!
//! In other words, `LazyGroup::gauge(...)` returns a `LazyGauge`, and `LazyGroup::counter(...)`
//! returns a `LazyCounter`.
//!
//! The actual grouping behavior is implemented by those types. This keeps the API ergonomic and
//! avoids exposing extra "grouped" metric types.

use std::{sync::Arc, time::Duration};

use crate::metrics::{
    counter::{CounterValue, LazyCounter},
    gauge::{GaugeValue, LazyGauge},
};

mod id;
mod scrape_ctx;
mod source;

use self::id::LazyGroupId;

/// Runs `f` inside a crate-internal scrape scope on the current thread.
///
/// While inside `f`, grouped lazy metrics derived from [`LazyGroup`] share a single cached sample
/// per scrape.
#[inline]
pub(crate) fn with_scope<R>(f: impl FnOnce() -> R) -> R {
    scrape_ctx::with_scope(f)
}

/// A group of lazily-evaluated metrics sharing a single sample per scrape.
///
/// Create a `LazyGroup` with a sampler function producing some snapshot `S`, then derive multiple
/// metrics from it via `gauge(...)` / `counter(...)`.
///
/// # Example
///
/// ```rust
/// use fastmetrics::metrics::lazy_group::LazyGroup;
///
/// #[derive(Clone, Copy)]
/// struct Sample {
///     a: u64,
///     b: i64,
/// }
///
/// let group = LazyGroup::new(|| Sample { a: 1, b: 2 });
///
/// let a = group.counter(|s| s.a);
/// let b = group.gauge(|s| s.b);
///
/// // register `a` and `b` as usual...
/// ```
pub struct LazyGroup<S> {
    pub(crate) id: LazyGroupId,
    pub(crate) sample: Arc<dyn Fn() -> S + Send + Sync>,
}

impl<S> Clone for LazyGroup<S> {
    fn clone(&self) -> Self {
        Self { id: self.id, sample: Arc::clone(&self.sample) }
    }
}

impl<S> LazyGroup<S>
where
    S: Send + Sync + 'static,
{
    /// Creates a new `LazyGroup` with the provided sampler.
    pub fn new(sample: impl Fn() -> S + Send + Sync + 'static) -> Self {
        let id = id::next_lazy_group_id();
        Self { id, sample: Arc::new(sample) }
    }

    /// Creates a lazy counter derived from the shared sample.
    ///
    /// The returned type is the standard [`LazyCounter`], with an internal grouped source
    /// so that all metrics derived from the same `LazyGroup` share one sample per scrape.
    pub fn counter<N, M>(&self, map: M) -> LazyCounter<N>
    where
        M: Fn(&S) -> N + Send + Sync + 'static,
        N: CounterValue + 'static,
    {
        source::counter_from_group(self.clone(), map, None)
    }

    /// Creates a lazy counter derived from the shared sample, with an explicit creation timestamp.
    pub fn counter_with_created<N, M>(&self, map: M, created: Duration) -> LazyCounter<N>
    where
        M: Fn(&S) -> N + Send + Sync + 'static,
        N: CounterValue + 'static,
    {
        source::counter_from_group(self.clone(), map, Some(created))
    }

    /// Creates a lazy gauge derived from the shared sample.
    ///
    /// The returned type is the standard [`LazyGauge`], with an internal grouped source
    /// so that all metrics derived from the same `LazyGroup` share one sample per scrape.
    pub fn gauge<N, M>(&self, map: M) -> LazyGauge<N>
    where
        M: Fn(&S) -> N + Send + Sync + 'static,
        N: GaugeValue + 'static,
    {
        source::gauge_from_group(self.clone(), map)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        panic::{AssertUnwindSafe, catch_unwind},
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use super::*;

    #[test]
    fn test_samples_once_per_scope_and_falls_back_outside_scope() {
        let calls = Arc::new(AtomicUsize::new(0));
        let group = LazyGroup::new({
            let calls = Arc::clone(&calls);
            move || calls.fetch_add(1, Ordering::Relaxed) as u64 + 1
        });
        let a = group.counter(|v| *v);
        let b = group.gauge(|v| *v as i64);

        // Outside scope: every fetch samples independently
        assert_eq!(a.fetch(), 1);
        assert_eq!(b.fetch(), 2);
        assert_eq!(calls.load(Ordering::Relaxed), 2);

        // Inside scope: shared single sample
        with_scope(|| {
            assert_eq!(a.fetch(), 3);
            assert_eq!(b.fetch(), 3);
        });
        assert_eq!(calls.load(Ordering::Relaxed), 3);

        // Next scope: fresh sample
        with_scope(|| {
            assert_eq!(a.fetch(), 4);
            assert_eq!(b.fetch(), 4);
        });
        assert_eq!(calls.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn test_reentrant_sample_and_map_do_not_panic() {
        let inner_calls = Arc::new(AtomicUsize::new(0));
        let inner = LazyGroup::new({
            let inner_calls = Arc::clone(&inner_calls);
            move || inner_calls.fetch_add(1, Ordering::Relaxed) as u64 + 10
        });
        let inner_metric = inner.counter(|v| *v);

        let outer_calls = Arc::new(AtomicUsize::new(0));
        let outer = LazyGroup::new({
            let outer_calls = Arc::clone(&outer_calls);
            let inner_metric = inner_metric.clone();
            move || {
                outer_calls.fetch_add(1, Ordering::Relaxed);
                inner_metric.fetch() * 2
            }
        });

        let outer_a = outer.counter(|v| *v);
        let outer_b = outer.gauge({
            let inner_metric = inner_metric.clone();
            move |v| (*v + inner_metric.fetch()) as i64
        });

        with_scope(|| {
            assert_eq!(outer_a.fetch(), 20);
            assert_eq!(outer_b.fetch(), 30);
            assert_eq!(inner_metric.fetch(), 10);
        });

        assert_eq!(inner_calls.load(Ordering::Relaxed), 1);
        assert_eq!(outer_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_nested_scopes_are_isolated() {
        let calls = Arc::new(AtomicUsize::new(0));
        let group = LazyGroup::new({
            let calls = Arc::clone(&calls);
            move || calls.fetch_add(1, Ordering::Relaxed) as u64 + 1
        });
        let metric = group.counter(|v| *v);

        with_scope(|| {
            assert_eq!(metric.fetch(), 1);
            with_scope(|| {
                assert_eq!(metric.fetch(), 2);
                assert_eq!(metric.fetch(), 2);
            });
            // Outer scope cache is preserved after inner scope exits
            assert_eq!(metric.fetch(), 1);
        });

        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_panic_inside_scope_cleans_up_tls_stack() {
        let calls = Arc::new(AtomicUsize::new(0));
        let group = LazyGroup::new({
            let calls = Arc::clone(&calls);
            move || calls.fetch_add(1, Ordering::Relaxed) as u64 + 1
        });
        let metric = group.counter(|v| *v);

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            with_scope(|| {
                assert_eq!(metric.fetch(), 1);
                panic!("simulated failure");
            });
        }));
        assert!(panicked.is_err());

        // TLS stack must be clean; next scope gets a fresh sample
        assert!(!scrape_ctx::is_active());
        with_scope(|| {
            assert_eq!(metric.fetch(), 2);
        });
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }
}
