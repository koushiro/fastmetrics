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
//! unified into [`LazyGauge`] and [`LazyCounter`].
//!
//! In other words, `LazyGroup::gauge(...)` returns a `LazyGauge`, and `LazyGroup::counter(...)`
//! returns a `LazyCounter`.
//!
//! The actual grouping behavior is implemented by those types. This keeps the API ergonomic and
//! avoids exposing extra "grouped" metric types.

use std::{
    fmt::{self, Debug},
    sync::Arc,
    time::Duration,
};

use crate::{
    metrics::{
        counter::{CounterValue, LazyCounter},
        gauge::{GaugeValue, LazyGauge},
    },
    registry::scrape::{ScrapeKey, next_scrape_key},
};

mod source;

/// A group of lazily-evaluated metrics sharing a single sample per scrape.
///
/// Create a `LazyGroup` with a sampler function producing some snapshot `S`, then derive multiple
/// metrics from it via `gauge(...)` / `counter(...)`.
///
/// # Example
///
/// ```rust
/// use fastmetrics::metrics::LazyGroup;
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
    pub(crate) key: ScrapeKey,
    pub(crate) sample: Arc<dyn Fn() -> S + Send + Sync>,
}

impl<S> Clone for LazyGroup<S> {
    fn clone(&self) -> Self {
        Self { key: self.key, sample: self.sample.clone() }
    }
}

impl<S> Debug for LazyGroup<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LazyGroup").finish_non_exhaustive()
    }
}

impl<S> LazyGroup<S>
where
    S: Send + Sync + 'static,
{
    /// Creates a new `LazyGroup` with the provided sampler.
    pub fn new(sample: impl Fn() -> S + Send + Sync + 'static) -> Self {
        let key = next_scrape_key();
        Self { key, sample: Arc::new(sample) }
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
    use crate::registry::scrape::{is_active, with_scope};

    #[test]
    fn test_samples_once_per_scope_and_falls_back_outside_scope() {
        let calls = Arc::new(AtomicUsize::new(0));
        let group = LazyGroup::new({
            let calls = calls.clone();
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
            let inner_calls = inner_calls.clone();
            move || inner_calls.fetch_add(1, Ordering::Relaxed) as u64 + 10
        });
        let inner_metric = inner.counter(|v| *v);

        let outer_calls = Arc::new(AtomicUsize::new(0));
        let outer = LazyGroup::new({
            let outer_calls = outer_calls.clone();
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
            let calls = calls.clone();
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
            let calls = calls.clone();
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
        assert!(!is_active());
        with_scope(|| {
            assert_eq!(metric.fetch(), 2);
        });
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn test_registry_scrape_shares_lazy_group_sample() {
        use crate::{
            encoder::{
                Bucket, CounterValue, EncodeLabelSet, EncodeMetric, Exemplar, GaugeValue,
                MetricEncoder, Quantile, UnknownValue,
            },
            error::Result,
            registry::Registry,
        };

        #[derive(Default)]
        struct CaptureEncoder(Vec<u64>);

        impl MetricEncoder for CaptureEncoder {
            fn encode_unknown(&mut self, _: UnknownValue, _: Option<Duration>) -> Result<()> {
                Ok(())
            }
            fn encode_gauge(&mut self, v: GaugeValue, _: Option<Duration>) -> Result<()> {
                if let GaugeValue::I64(n) = v {
                    self.0.push(n as u64);
                }
                Ok(())
            }
            fn encode_counter(
                &mut self,
                total: CounterValue,
                _: Option<Exemplar<'_>>,
                _: Option<Duration>,
                _: Option<Duration>,
            ) -> Result<()> {
                if let CounterValue::U64(n) = total {
                    self.0.push(n);
                }
                Ok(())
            }
            fn encode_stateset(&mut self, _: &[(&str, bool)], _: Option<Duration>) -> Result<()> {
                Ok(())
            }
            fn encode_info(&mut self, _: &dyn EncodeLabelSet, _: Option<Duration>) -> Result<()> {
                Ok(())
            }
            fn encode_histogram(
                &mut self,
                _: &[Bucket],
                _: Option<&[Option<Exemplar<'_>>]>,
                _: u64,
                _: f64,
                _: Option<Duration>,
                _: Option<Duration>,
            ) -> Result<()> {
                Ok(())
            }
            fn encode_gauge_histogram(
                &mut self,
                _: &[Bucket],
                _: Option<&[Option<Exemplar<'_>>]>,
                _: u64,
                _: f64,
                _: Option<Duration>,
            ) -> Result<()> {
                Ok(())
            }
            fn encode_summary(
                &mut self,
                _: &[Quantile],
                _: u64,
                _: f64,
                _: Option<Duration>,
                _: Option<Duration>,
            ) -> Result<()> {
                Ok(())
            }
            fn encode_with_labels(
                &mut self,
                metric: &dyn EncodeMetric,
                _: &dyn EncodeLabelSet,
            ) -> Result<()> {
                metric.encode(self)
            }
        }

        let calls = Arc::new(AtomicUsize::new(0));
        let group = LazyGroup::new({
            let calls = calls.clone();
            move || calls.fetch_add(1, Ordering::Relaxed) as u64 + 1
        });

        let mut registry = Registry::default();
        registry.register("a_counter", "Counter", group.counter(|v| *v)).unwrap();
        registry.register("b_gauge", "Gauge", group.gauge(|v| *v as i64)).unwrap();

        let captured = registry
            .scrape(|view| -> Result<Vec<u64>> {
                let mut enc = CaptureEncoder::default();
                for (_, entry) in view {
                    entry.metric().encode(&mut enc)?;
                }
                Ok(enc.0)
            })
            .unwrap();

        assert_eq!(captured, vec![1, 1]);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }
}
