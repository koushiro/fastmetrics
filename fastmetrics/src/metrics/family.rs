//! A metric family is a collection of metrics with the same name but different label values.
//!
//! Each metric within a family has the same metadata, but has a unique set of label values.
//!
//! See [`Family`] for more details.

use std::{
    borrow::Borrow,
    collections::{HashMap, hash_map::Entry},
    fmt::{self, Debug},
    hash::{BuildHasher, Hash},
    sync::Arc,
};

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::{
    encoder::{EncodeLabelSet, EncodeMetric, MetricEncoder},
    error::Result,
    registry::{LabelSetSchema, MetricLabelSet, MetricType, TypedMetric},
};

type MetricFactory<LS, M> = dyn Fn(&LS) -> M + Send + Sync + 'static;

cfg_if::cfg_if! {
    if #[cfg(feature = "foldhash")] {
        type RandomState = foldhash::fast::RandomState;
    } else {
        type RandomState = std::hash::RandomState;
    }
}

/// A collection of metrics that share the same name but have different label values.
///
/// The type parameters are:
/// - `LS`: The label set type that uniquely identifies a metric within the family
/// - `M`: The specific metric type (e.g., Counter, Gauge) stored in this family
/// - `S`: The hash algorithm of internal HashMap type.
///
/// A metric family maintains a map of label sets to metric instances. Each combination
/// of label values maps to a unique metric instance. This allows tracking metrics
/// across different dimensions (e.g., request counts by method and status code).
///
/// # Example
///
/// A counter metric family named "http_requests_total" might contain multiple individual counters
/// for different HTTP methods (GET, POST) and status codes (200, 404, etc.).
///
/// ```rust
/// # use fastmetrics::{
/// #     encoder::{EncodeLabelSet, LabelSetEncoder},
/// #     error::Result,
/// #     metrics::{Counter, Family},
/// #     registry::{LabelSetSchema, Registry},
/// # };
/// #
/// # fn main() -> Result<()> {
/// let mut registry = Registry::default();
///
/// #[derive(Clone, Eq, PartialEq, Hash)]
/// struct HttpLabels {
///     method: &'static str,
///     status: &'static str,
/// }
///
/// impl LabelSetSchema for HttpLabels {
///     fn for_each_name(f: &mut dyn FnMut(&str)) {
///         f("method");
///         f("status");
///     }
/// }
///
/// impl EncodeLabelSet for HttpLabels {
///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
///         encoder.encode("method", &self.method)?;
///         encoder.encode("status", &self.status)?;
///         Ok(())
///     }
/// }
///
/// let http_requests = Family::<HttpLabels, Counter>::default();
///
/// registry.register("http_requests", "Total HTTP requests", http_requests.clone())?;
///
/// // Create metrics with different labels
/// let labels = HttpLabels { method: "GET", status: "200" };
/// http_requests.with_or_new(&labels, |metric| metric.inc());
///
/// # Ok(())
/// # }
/// ```
pub struct Family<LS, M, S = RandomState> {
    inner: Arc<FamilyInner<LS, M, S>>,
}

struct FamilyInner<LS, M, S> {
    // label set => metric points
    metrics: RwLock<HashMap<LS, M, S>>,
    metric_factory: Box<MetricFactory<LS, M>>,
}

impl<LS, M, S> Clone for Family<LS, M, S> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<LS, M, S> Debug for Family<LS, M, S>
where
    LS: Debug,
    M: Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Family").field("metrics", &self.inner.metrics).finish()
    }
}

impl<LS, M, S> Default for Family<LS, M, S>
where
    M: Default + 'static,
    S: Default,
{
    fn default() -> Self {
        Self::new(M::default)
    }
}

impl<LS, M, S> Family<LS, M, S> {
    fn read(&self) -> RwLockReadGuard<'_, HashMap<LS, M, S>> {
        self.inner.metrics.read()
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<LS, M, S>> {
        self.inner.metrics.write()
    }
}

impl<LS, M, S> Family<LS, M, S> {
    /// Creates a new metric family with a custom metric factory.
    ///
    /// The factory is used to create new metric instances when they are needed.
    ///
    /// # Parameters
    ///
    /// - `factory`: A factory function or closure that creates new metric instances
    ///
    /// # Returns
    ///
    /// A new `Family` instance that uses the provided factory to create metrics.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     encoder::{EncodeLabelSet, LabelSetEncoder},
    /// #     error::Result,
    /// #     metrics::{Family, Gauge, Histogram, histogram::exponential_buckets},
    /// #     registry::LabelSetSchema,
    /// # };
    /// #
    /// // Create a family with a custom factory function
    /// #[derive(Clone, Eq, PartialEq, Hash)]
    /// struct Labels {
    ///     region: &'static str,
    ///     status: &'static str,
    /// }
    ///
    /// impl LabelSetSchema for Labels {
    ///     fn for_each_name(f: &mut dyn FnMut(&str)) {
    ///         f("region");
    ///         f("status");
    ///     }
    /// }
    ///
    /// impl EncodeLabelSet for Labels {
    ///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
    ///         encoder.encode("region", &self.region)?;
    ///         encoder.encode("status", &self.status)?;
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let gauge_family: Family<Labels, Gauge> = Family::new(|| Gauge::new(100));
    /// let histogram_family: Family<Labels, Histogram> = Family::new(|| {
    ///     Histogram::new(exponential_buckets(1.0, 2.0, 10))
    /// });
    /// ```
    pub fn new(metric_factory: impl Fn() -> M + Send + Sync + 'static) -> Self
    where
        S: Default,
    {
        Self::new_with_labels(move |_| metric_factory())
    }

    /// Creates a new metric family with a label-aware factory.
    ///
    /// This is useful for metric types whose constructor needs label values.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     encoder::{EncodeLabelSet, LabelSetEncoder},
    /// #     error::Result,
    /// #     metrics::{Family, LazyCounter},
    /// #     registry::LabelSetSchema,
    /// # };
    /// #
    /// #[derive(Clone, Eq, PartialEq, Hash)]
    /// struct Labels {
    ///     method: &'static str,
    /// }
    ///
    /// impl LabelSetSchema for Labels {
    ///     fn for_each_name(f: &mut dyn FnMut(&str)) {
    ///         f("method");
    ///     }
    /// }
    ///
    /// impl EncodeLabelSet for Labels {
    ///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
    ///         encoder.encode("method", &self.method)?;
    ///         Ok(())
    ///     }
    /// }
    ///
    /// # fn main() -> Result<()> {
    /// let family = Family::<Labels, LazyCounter<u64>>::new_with_labels(|labels| {
    ///     let method = labels.method;
    ///     LazyCounter::new(move || if method == "GET" { 1u64 } else { 2u64 })
    /// });
    ///
    /// let labels = Labels { method: "GET" };
    /// let value = family.with_or_new(&labels, |counter| counter.fetch());
    /// assert_eq!(value, 1);
    /// # Ok(())
    /// # }
    /// ```
    pub fn new_with_labels(metric_factory: impl Fn(&LS) -> M + Send + Sync + 'static) -> Self
    where
        S: Default,
    {
        Self::with_hasher_and_labels(S::default(), metric_factory)
    }

    /// Creates a new metric family with a custom hasher and metric factory.
    ///
    /// Use this when you want to supply a stateful or custom [`BuildHasher`] implementation.
    pub fn with_hasher(hasher: S, metric_factory: impl Fn() -> M + Send + Sync + 'static) -> Self {
        Self::with_hasher_and_labels(hasher, move |_| metric_factory())
    }

    /// Creates a new metric family with a custom hasher and a label-aware metric factory.
    pub fn with_hasher_and_labels(
        hasher: S,
        metric_factory: impl Fn(&LS) -> M + Send + Sync + 'static,
    ) -> Self {
        Self {
            inner: Arc::new(FamilyInner {
                metrics: RwLock::new(HashMap::with_hasher(hasher)),
                metric_factory: Box::new(metric_factory),
            }),
        }
    }

    /// Returns the number of labeled metrics currently stored in this family.
    pub fn len(&self) -> usize {
        self.read().len()
    }

    /// Returns `true` if this family currently contains no labeled metrics.
    pub fn is_empty(&self) -> bool {
        self.read().is_empty()
    }

    /// Returns `true` if a metric exists for the specified labels.
    ///
    /// Supports borrowed key lookups via [`Borrow`].
    pub fn contains<Q>(&self, labels: &Q) -> bool
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash,
        S: BuildHasher,
    {
        self.read().contains_key(labels)
    }

    /// Gets a reference to the metric with the specified labels and applies a function to it.
    ///
    /// Supports borrowed key lookups via [`Borrow`] (for example, passing `&[(&str, &str)]` when
    /// `LS` is `Vec<(&str, &str)>`) to avoid allocating owned label sets on lookup.
    ///
    /// # Parameters
    ///
    /// - `labels`: The labels to identify the metric
    /// - `func`: Function to apply to the metric if it exists
    ///
    /// # Returns
    ///
    /// Returns `Some(R)` where R is the return value of `func` if the metric exists, or `None`
    /// if no metric exists for the given label set.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     encoder::{EncodeLabelSet, LabelSetEncoder},
    /// #     error::Result,
    /// #     registry::LabelSetSchema,
    /// #     metrics::{Counter, Family},
    /// #     registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    ///
    /// #[derive(Clone, Eq, PartialEq, Hash)]
    /// struct Labels {
    ///     method: &'static str,
    ///     status: &'static str,
    /// }
    ///
    /// impl LabelSetSchema for Labels {
    ///     fn for_each_name(f: &mut dyn FnMut(&str)) {
    ///         f("method");
    ///         f("status");
    ///     }
    /// }
    ///
    /// impl EncodeLabelSet for Labels {
    ///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
    ///         encoder.encode("method", &self.method)?;
    ///         encoder.encode("status", &self.status)?;
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let http_requests = Family::<Labels, Counter>::default();
    ///
    /// registry.register("http_requests", "Total HTTP requests", http_requests.clone())?;
    ///
    /// let labels = Labels { method: "GET", status: "200" };
    /// assert_eq!(http_requests.with(&labels, |req| req.total()), None);
    ///
    /// http_requests.with_or_new(&labels, |req| req.inc());
    /// assert_eq!(http_requests.with(&labels, |req| req.total()), Some(1));
    ///
    /// http_requests.with(&labels, |req| req.inc());
    /// assert_eq!(http_requests.with(&labels, |req| req.total()), Some(2));
    /// # Ok(())
    /// # }
    /// ```
    pub fn with<Q, R, F>(&self, labels: &Q, func: F) -> Option<R>
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash,
        F: FnOnce(&M) -> R,
        S: BuildHasher,
    {
        let guard = self.read();
        guard.get(labels).map(func)
    }

    /// Gets a reference to an existing metric or creates a new one using this family's metric
    /// factory if it doesn't exist, then applies a function to it.
    ///
    /// Supports borrowed key lookups via [`Borrow`] and [`ToOwned`] so lookups on existing entries
    /// do not allocate; `to_owned()` is only called when inserting a new label set.
    ///
    /// This method will:
    /// 1. Check if a metric exists for the given labels
    /// 2. If it exists, apply the function to it
    /// 3. If it doesn't exist, create a metric using this family's metric factory and then apply
    ///    the function
    ///
    /// # Parameters
    ///
    /// - `labels`: The labels to identify the metric
    /// - `func`: Function to apply to the metric
    ///
    /// # Returns
    ///
    /// Returns the value `R` produced by `func` after applying it to either the existing or newly
    /// created metric.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     encoder::{EncodeLabelSet, LabelSetEncoder},
    /// #     error::Result,
    /// #     registry::LabelSetSchema,
    /// #     metrics::{Counter, Family},
    /// #     registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    ///
    /// #[derive(Clone, Eq, PartialEq, Hash)]
    /// struct Labels {
    ///     method: &'static str,
    ///     status: &'static str,
    /// }
    ///
    /// impl LabelSetSchema for Labels {
    ///     fn for_each_name(f: &mut dyn FnMut(&str)) {
    ///         f("method");
    ///         f("status");
    ///     }
    /// }
    ///
    /// impl EncodeLabelSet for Labels {
    ///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
    ///         encoder.encode("method", &self.method)?;
    ///         encoder.encode("status", &self.status)?;
    ///         Ok(())
    ///     }
    /// }
    ///
    /// let http_requests = Family::<Labels, Counter>::default();
    ///
    /// registry.register("http_requests", "Total HTTP requests", http_requests.clone())?;
    ///
    /// let labels = Labels { method: "GET", status: "200" };
    /// http_requests.with_or_new(&labels, |req| req.inc());
    /// assert_eq!(http_requests.with(&labels, |req| req.total()), Some(1));
    /// # Ok(())
    /// # }
    /// ```
    pub fn with_or_new<Q, R, F>(&self, labels: &Q, func: F) -> R
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash + ToOwned<Owned = LS>,
        F: FnOnce(&M) -> R,
        S: BuildHasher,
    {
        {
            let read_guard = self.read();
            if let Some(metric) = read_guard.get(labels) {
                return func(metric);
            }
        }

        // Construct the owned label set and metric outside the write lock so expensive
        // constructors cannot stall readers or other writers.
        let owned_labels = labels.to_owned();
        let new_metric = (self.inner.metric_factory)(&owned_labels);

        let mut write_guard = self.write();
        let metric = write_guard.entry(owned_labels).or_insert(new_metric);
        func(metric)
    }

    /// Returns a cloned handle to the metric for the specified labels if it exists.
    ///
    /// Supports borrowed key lookups via [`Borrow`]. The returned handle does not hold any lock
    /// on the family and is safe to store or hold across `.await` points.
    ///
    /// For frequent dynamic lookups where you do not cache the returned handle, prefer
    /// [`with`](Self::with) to avoid cloning the metric handle on every call.
    pub fn get<Q>(&self, labels: &Q) -> Option<M>
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash,
        M: Clone,
        S: BuildHasher,
    {
        self.with(labels, Clone::clone)
    }

    /// Returns a cloned handle to the metric for the specified labels, creating it with this
    /// family's metric factory if it does not exist.
    ///
    /// Supports borrowed key lookups via [`Borrow`] and [`ToOwned`] so lookups on existing entries
    /// do not allocate; `to_owned()` is only called when inserting a new label set.
    ///
    /// The returned handle does not hold any lock on the family and is safe to cache or hold across
    /// `.await` points. For frequent dynamic updates without caching the handle, prefer
    /// [`with_or_new`](Self::with_or_new) to avoid cloning the metric handle on every call.
    pub fn get_or_new<Q>(&self, labels: &Q) -> M
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash + ToOwned<Owned = LS>,
        M: Clone,
        S: BuildHasher,
    {
        self.with_or_new(labels, Clone::clone)
    }

    /// Ensures a metric exists for the specified labels, creating it with this family's metric
    /// factory if it does not already exist.
    ///
    /// Returns `true` if a new metric was inserted, or `false` if one already existed for the
    /// given labels.
    ///
    /// This is useful for pre-initializing known label combinations (e.g., to expose zero-valued
    /// series before the first event occurs) without requiring `M: Clone`.
    ///
    /// Supports borrowed key lookups via [`Borrow`] and [`ToOwned`].
    pub fn init<Q>(&self, labels: &Q) -> bool
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash + ToOwned<Owned = LS>,
        S: BuildHasher,
    {
        {
            let read_guard = self.read();
            if read_guard.contains_key(labels) {
                return false;
            }
        }

        // Construct the owned label set and metric outside the write lock so expensive
        // constructors cannot stall readers or other writers.
        let owned_labels = labels.to_owned();
        let new_metric = (self.inner.metric_factory)(&owned_labels);

        let mut write_guard = self.write();
        match write_guard.entry(owned_labels) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(new_metric);
                true
            },
        }
    }

    /// Removes the metric for the specified labels from this family, returning it if it existed.
    ///
    /// Supports borrowed key lookups via [`Borrow`].
    pub fn remove<Q>(&self, labels: &Q) -> Option<M>
    where
        LS: Borrow<Q> + Eq + Hash,
        Q: ?Sized + Eq + Hash,
        S: BuildHasher,
    {
        self.write().remove(labels)
    }

    /// Retains only the labeled metrics for which the predicate returns `true`.
    pub fn retain<F>(&self, mut f: F)
    where
        F: FnMut(&LS, &M) -> bool,
    {
        self.write().retain(|labels, metric| f(labels, metric));
    }

    /// Removes all labeled metrics from this family.
    pub fn clear(&self) {
        self.write().clear();
    }
}

impl<LS, M: TypedMetric, S> TypedMetric for Family<LS, M, S> {
    const TYPE: MetricType = <M as TypedMetric>::TYPE;
}

impl<LS: LabelSetSchema, M, S> MetricLabelSet for Family<LS, M, S> {
    type LabelSet = LS;
}

impl<LS, M, S> EncodeMetric for Family<LS, M, S>
where
    LS: EncodeLabelSet + Send + Sync,
    M: EncodeMetric,
    S: Send + Sync,
{
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let guard = self.read();
        for (labels, metric) in guard.iter() {
            if !metric.is_empty() {
                encoder.encode_with_labels(metric, labels)?;
            }
        }
        Ok(())
    }

    fn is_empty(&self) -> bool {
        self.read().values().all(EncodeMetric::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        encoder::{EncodeLabelSet, EncodeLabelValue, LabelSetEncoder, LabelValueEncoder},
        metrics::{
            check_text_encoding,
            counter::{Counter, LazyCounter},
            histogram::{Histogram, exponential_buckets},
        },
    };

    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Labels {
        method: Method,
        status: u16,
        error: Option<bool>,
    }

    #[derive(Clone, PartialEq, Eq, Hash)]
    enum Method {
        Get,
        Put,
    }

    impl LabelSetSchema for Labels {
        fn for_each_name(f: &mut dyn FnMut(&str)) {
            f("method");
            f("status");
            f("error");
        }
    }

    impl EncodeLabelSet for Labels {
        fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
            encoder.encode("method", &self.method)?;
            encoder.encode("status", &self.status)?;
            encoder.encode("error", &self.error)?;
            Ok(())
        }
    }

    impl EncodeLabelValue for Method {
        fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
            match self {
                Self::Get => encoder.encode_str("GET"),
                Self::Put => encoder.encode_str("PUT"),
            }
        }
    }

    #[test]
    fn test_metric_family() {
        check_text_encoding(
            |registry| {
                let http_requests = Family::<Labels, Counter>::default();
                registry
                    .register("http_requests", "Total HTTP requests", http_requests.clone())
                    .unwrap();

                // Create metrics with different labels
                let labels = Labels { method: Method::Get, status: 200, error: None };
                http_requests.with_or_new(&labels, |metric| metric.inc());
                let labels = Labels { method: Method::Get, status: 404, error: Some(true) };
                http_requests.with_or_new(&labels, |metric| metric.inc());
                let labels = Labels { method: Method::Put, status: 200, error: None };
                http_requests.with_or_new(&labels, |metric| metric.inc());
            },
            |output| {
                // println!("{}", output);
                assert!(output.contains(r#"http_requests_total{method="GET",status="200"} 1"#));
                assert!(
                    output.contains(
                        r#"http_requests_total{method="GET",status="404",error="true"} 1"#
                    )
                );
                assert!(output.contains(r#"http_requests_total{method="PUT",status="200"} 1"#));
            },
        );

        check_text_encoding(
            |registry| {
                let http_requests_duration_seconds = Family::<Labels, Histogram>::new(|| {
                    Histogram::new(exponential_buckets(0.005, 2.0, 10))
                });

                registry
                    .register(
                        "http_requests_duration_seconds",
                        "Duration of HTTP requests",
                        http_requests_duration_seconds.clone(),
                    )
                    .unwrap();

                // Create metrics with different labels
                let labels = Labels { method: Method::Get, status: 200, error: None };
                http_requests_duration_seconds.with_or_new(&labels, |hist| hist.observe(0.1));
                let labels = Labels { method: Method::Get, status: 404, error: Some(true) };
                http_requests_duration_seconds.with_or_new(&labels, |hist| hist.observe(0.1));
                let labels = Labels { method: Method::Put, status: 200, error: None };
                http_requests_duration_seconds.with_or_new(&labels, |hist| hist.observe(2.0));
            },
            |output| {
                // println!("{}", output);
                assert!(output.contains(
                    r#"http_requests_duration_seconds_count{method="GET",status="200"} 1"#
                ));
                assert!(output.contains(
                    r#"http_requests_duration_seconds_sum{method="GET",status="200"} 0.1"#
                ));
                assert!(output.contains(
                    r#"http_requests_duration_seconds_count{method="GET",status="404",error="true"} 1"#
                ));
                assert!(output.contains(
                    r#"http_requests_duration_seconds_sum{method="GET",status="404",error="true"} 0.1"#
                ));
                assert!(output.contains(
                    r#"http_requests_duration_seconds_count{method="PUT",status="200"} 1"#
                ));
                assert!(output.contains(
                    r#"http_requests_duration_seconds_sum{method="PUT",status="200"} 2.0"#
                ));
            },
        );
    }

    #[test]
    fn test_empty_metric_family() {
        check_text_encoding(
            |registry| {
                let http_requests = Family::<Labels, Counter>::default();
                registry
                    .register("http_requests", "Total HTTP requests", http_requests)
                    .unwrap();
            },
            |output| {
                assert_eq!(output, "# EOF\n");
            },
        );

        check_text_encoding(
            |registry| {
                let http_requests = Family::<Labels, Counter>::default();
                registry
                    .register("http_requests", "Total HTTP requests", http_requests.clone())
                    .unwrap();

                let labels = Labels { method: Method::Get, status: 200, error: None };
                assert!(http_requests.init(&labels));
            },
            |output| {
                assert_eq!(
                    output,
                    indoc::indoc! {r#"
                        # TYPE http_requests counter
                        # HELP http_requests Total HTTP requests
                        http_requests_total{method="GET",status="200"} 0
                        # EOF
                    "#}
                );
            },
        );
    }

    #[test]
    fn test_new_uses_label_aware_factory() {
        let family = Family::<Labels, LazyCounter<u64>>::new_with_labels(|labels| {
            let method = labels.method.clone();
            let status = u64::from(labels.status);
            let error = labels.error.unwrap_or(false);
            LazyCounter::new(move || {
                let method_value = match method {
                    Method::Get => 1_000_u64,
                    Method::Put => 2_000_u64,
                };
                let error_value = if error { 10_000_u64 } else { 0_u64 };
                method_value + error_value + status
            })
        });

        let labels_get = Labels { method: Method::Get, status: 200, error: None };
        let labels_put = Labels { method: Method::Put, status: 404, error: Some(true) };

        let get_total = family.with_or_new(&labels_get, |counter| counter.fetch());
        assert_eq!(get_total, 1_200_u64);

        let get_total_reused = family.with_or_new(&labels_get, |counter| counter.fetch());
        assert_eq!(get_total_reused, 1_200_u64);

        let put_total = family.with_or_new(&labels_put, |counter| counter.fetch());
        assert_eq!(put_total, 12_404_u64);

        assert_eq!(family.with(&labels_get, |counter| counter.fetch()), Some(1_200_u64));
    }

    #[test]
    fn test_family_lifecycle_methods() {
        let family = Family::<Labels, Counter>::default();
        assert!(family.is_empty());
        assert_eq!(family.len(), 0);

        let get_200 = Labels { method: Method::Get, status: 200, error: None };
        let get_404 = Labels { method: Method::Get, status: 404, error: Some(true) };
        let put_200 = Labels { method: Method::Put, status: 200, error: None };

        family.with_or_new(&get_200, |c| c.inc_by(5));
        family.with_or_new(&get_404, |c| c.inc_by(2));
        family.with_or_new(&put_200, |c| c.inc_by(1));
        assert!(!family.is_empty());
        assert_eq!(family.len(), 3);

        // remove returns the removed metric and drops it from the family
        let removed = family.remove(&get_404).expect("entry should exist");
        assert_eq!(removed.total(), 2);
        assert!(family.remove(&get_404).is_none());
        assert_eq!(family.len(), 2);
        assert_eq!(family.with(&get_404, |c| c.total()), None);

        // retain filters by labels and metric value
        family.retain(|labels, counter| labels.method == Method::Get && counter.total() >= 5);
        assert_eq!(family.len(), 1);
        assert_eq!(family.with(&get_200, |c| c.total()), Some(5));
        assert_eq!(family.with(&put_200, |c| c.total()), None);

        // clear removes all remaining entries
        family.clear();
        assert!(family.is_empty());
        assert_eq!(family.len(), 0);

        // recreating a previously removed label starts fresh
        family.with_or_new(&get_200, |c| c.inc());
        assert_eq!(family.with(&get_200, |c| c.total()), Some(1));
    }

    #[test]
    fn test_family_borrowed_key_lookup() {
        type VecLabels = Vec<(&'static str, &'static str)>;

        let family = Family::<VecLabels, Counter>::default();
        let slice_key: &[(&'static str, &'static str)] = &[("method", "GET"), ("status", "200")];

        assert!(!family.contains(slice_key));
        assert!(family.get(slice_key).is_none());
        assert_eq!(family.with(slice_key, |c| c.total()), None);

        assert!(family.init(slice_key));
        assert!(!family.init(slice_key));
        assert!(family.contains(slice_key));

        let handle = family.get(slice_key).expect("borrowed get should find entry");
        handle.inc_by(2);
        family.with_or_new(slice_key, |c| c.inc());
        assert_eq!(family.get_or_new(slice_key).total(), 3);
        assert_eq!(family.with(slice_key, |c| c.total()), Some(3));

        let removed = family.remove(slice_key).expect("borrowed remove should find entry");
        assert_eq!(removed.total(), 3);
        assert!(!family.contains(slice_key));
        assert!(family.is_empty());
    }

    #[test]
    fn test_family_with_empty_children_skips_orphan_header() {
        use std::sync::atomic::{AtomicBool, Ordering};

        use crate::encoder::GaugeValue;

        struct ConditionalGauge(Arc<AtomicBool>);

        impl TypedMetric for ConditionalGauge {
            const TYPE: MetricType = MetricType::Gauge;
        }

        impl MetricLabelSet for ConditionalGauge {
            type LabelSet = ();
        }

        impl EncodeMetric for ConditionalGauge {
            fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
                encoder.encode_gauge(GaugeValue::I64(42), None)
            }

            fn is_empty(&self) -> bool {
                self.0.load(Ordering::Relaxed)
            }
        }

        let empty_flag_a = Arc::new(AtomicBool::new(true));
        let empty_flag_b = Arc::new(AtomicBool::new(true));
        let labels_a = Labels { method: Method::Get, status: 200, error: None };
        let labels_b = Labels { method: Method::Put, status: 200, error: None };

        let family = Family::<Labels, ConditionalGauge>::new_with_labels({
            let a = Arc::clone(&empty_flag_a);
            let b = Arc::clone(&empty_flag_b);
            move |labels| match labels.method {
                Method::Get => ConditionalGauge(Arc::clone(&a)),
                Method::Put => ConditionalGauge(Arc::clone(&b)),
            }
        });
        assert!(family.init(&labels_a));
        assert!(family.init(&labels_b));

        // Both entries exist in the map, yet all child metrics are empty.
        assert_eq!(family.len(), 2);
        assert!(!family.is_empty());
        assert!(EncodeMetric::is_empty(&family));

        // Encoding must not emit an orphan `# TYPE` / `# HELP` header.
        check_text_encoding(
            |registry| {
                registry.register("cond_gauge", "Conditional gauge", family.clone()).unwrap();
            },
            |output| {
                assert_eq!(output, "# EOF\n");
            },
        );

        // Once one child becomes non-empty, only that child is encoded.
        empty_flag_a.store(false, Ordering::Relaxed);
        assert!(!EncodeMetric::is_empty(&family));
        check_text_encoding(
            |registry| {
                registry.register("cond_gauge", "Conditional gauge", family.clone()).unwrap();
            },
            |output| {
                assert_eq!(
                    output,
                    indoc::indoc! {r#"
                        # TYPE cond_gauge gauge
                        # HELP cond_gauge Conditional gauge
                        cond_gauge{method="GET",status="200"} 42
                        # EOF
                    "#}
                );
            },
        );
    }
}
