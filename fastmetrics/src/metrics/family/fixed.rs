use std::{
    fmt::{self, Debug},
    marker::PhantomData,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use super::MetricFactory;
use crate::{
    encoder::{EncodeLabelSet, EncodeMetric, MetricEncoder},
    error::Result,
    registry::{LabelSetSchema, MetricLabelSet, MetricType, TypedMetric},
};

/// A type with a finite, compile-time-known number of distinct values.
///
/// Types implementing this trait can be bijectively mapped to dense indices in
/// `0..Self::CARDINALITY`, enabling lock-free, hash-free storage in [`FixedFamily`].
///
/// # Invariants
///
/// Implementations must uphold:
/// - [`to_index`](Self::to_index) always returns a value strictly less than
///   [`CARDINALITY`](Self::CARDINALITY).
/// - [`from_index`](Self::from_index) returns `Some(v)` for every `index < Self::CARDINALITY` and
///   `None` for every `index >= Self::CARDINALITY`.
/// - `Self::from_index(v.to_index())` reconstructs an equivalent value for every `v`.
///
/// When the `derive` feature is enabled, use `#[derive(FixedCardinality)]` on unit-only enums and
/// structs whose fields implement `FixedCardinality`.
pub trait FixedCardinality: Sized {
    /// The total number of distinct values in this type's domain.
    const CARDINALITY: usize;

    /// Maps `self` to its unique index in `0..Self::CARDINALITY`.
    fn to_index(&self) -> usize;

    /// Reconstructs the value corresponding to `index`, or returns `None` if
    /// `index >= Self::CARDINALITY`.
    fn from_index(index: usize) -> Option<Self>;
}

impl FixedCardinality for () {
    const CARDINALITY: usize = 1;

    #[inline]
    fn to_index(&self) -> usize {
        0
    }

    #[inline]
    fn from_index(index: usize) -> Option<Self> {
        (index == 0).then_some(())
    }
}

impl FixedCardinality for bool {
    const CARDINALITY: usize = 2;

    #[inline]
    fn to_index(&self) -> usize {
        usize::from(*self)
    }

    #[inline]
    fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

impl<T: FixedCardinality> FixedCardinality for Option<T> {
    const CARDINALITY: usize =
        T::CARDINALITY.checked_add(1).expect("FixedCardinality overflow for Option<T>");

    #[inline]
    fn to_index(&self) -> usize {
        match self {
            None => 0,
            Some(value) => value.to_index() + 1,
        }
    }

    #[inline]
    fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(None),
            i => T::from_index(i - 1).map(Some),
        }
    }
}

impl<T: ?Sized> FixedCardinality for PhantomData<T> {
    const CARDINALITY: usize = 1;

    #[inline]
    fn to_index(&self) -> usize {
        0
    }

    #[inline]
    fn from_index(index: usize) -> Option<Self> {
        (index == 0).then_some(PhantomData)
    }
}

/// A lock-free, hash-free metric family for label sets with a compile-time-bounded cardinality.
///
/// Unlike [`Family`](super::Family), which stores labeled metrics in a `RwLock<HashMap<LS, M>>`,
/// `FixedFamily` maps each label set implementing [`FixedCardinality`] directly to a slot in a
/// pre-allocated `OnceLock<M>` slice:
///
/// - **Lock-free and hash-free hot path**: [`get`](Self::get) and [`get_or_new`](Self::get_or_new)
///   index directly into the slice and return `&M` with no locking, hashing, or handle cloning.
/// - **Lazy per-slot initialization**: slots are created on first access so unused or impossible
///   label combinations neither allocate metric storage (such as histogram buckets) nor emit zero
///   series during scraping. Call [`init`](Self::init) or [`init_all`](Self::init_all) to
///   pre-initialize known combinations.
/// - **Deterministic scrape order**: metrics are encoded in ascending [`FixedCardinality`] index
///   order without storing label sets in memory.
/// - **Bounded cardinality**: prevents unbounded time-series growth by construction.
///
/// Because `FixedFamily` allocates `LS::CARDINALITY` slots upfront, it is intended for modest,
/// bounded label domains (such as combinations of enums, booleans, and `Option`s). For open-ended
/// or dynamic labels (such as arbitrary strings) or when entries must be removed dynamically, use
/// [`Family`](super::Family).
///
/// # Example
///
/// ```rust
/// # use fastmetrics::{
/// #     encoder::{EncodeLabelSet, EncodeLabelValue, LabelSetEncoder, LabelValueEncoder},
/// #     error::Result,
/// #     metrics::{Counter, FixedFamily, family::FixedCardinality},
/// #     registry::{LabelSetSchema, Registry},
/// # };
/// #
/// # fn main() -> Result<()> {
/// #[derive(Clone, Copy, PartialEq, Eq)]
/// enum Method {
///     Get,
///     Post,
/// }
///
/// impl EncodeLabelValue for Method {
///     fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
///         match self {
///             Self::Get => encoder.encode_str("GET"),
///             Self::Post => encoder.encode_str("POST"),
///         }
///     }
/// }
///
/// impl FixedCardinality for Method {
///     const CARDINALITY: usize = 2;
///
///     fn to_index(&self) -> usize {
///         match self {
///             Self::Get => 0,
///             Self::Post => 1,
///         }
///     }
///
///     fn from_index(index: usize) -> Option<Self> {
///         match index {
///             0 => Some(Self::Get),
///             1 => Some(Self::Post),
///             _ => None,
///         }
///     }
/// }
///
/// struct HttpLabels {
///     method: Method,
/// }
///
/// impl LabelSetSchema for HttpLabels {
///     fn for_each_name(f: &mut dyn FnMut(&str)) {
///         f("method");
///     }
/// }
///
/// impl EncodeLabelSet for HttpLabels {
///     fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
///         encoder.encode("method", &self.method)
///     }
/// }
///
/// impl FixedCardinality for HttpLabels {
///     const CARDINALITY: usize = Method::CARDINALITY;
///
///     fn to_index(&self) -> usize {
///         self.method.to_index()
///     }
///
///     fn from_index(index: usize) -> Option<Self> {
///         Method::from_index(index).map(|method| Self { method })
///     }
/// }
///
/// let mut registry = Registry::default();
/// let http_requests = FixedFamily::<HttpLabels, Counter>::default();
/// registry.register("http_requests", "Total HTTP requests", http_requests.clone())?;
///
/// let labels = HttpLabels { method: Method::Get };
/// http_requests.get_or_new(&labels).inc();
/// assert_eq!(http_requests.get(&labels).map(Counter::total), Some(1));
/// # Ok(())
/// # }
/// ```
pub struct FixedFamily<LS, M> {
    inner: Arc<FixedFamilyInner<LS, M>>,
}

struct FixedFamilyInner<LS, M> {
    slots: Box<[OnceLock<M>]>,
    initialized: AtomicUsize,
    metric_factory: Box<MetricFactory<LS, M>>,
}

impl<LS, M> Clone for FixedFamily<LS, M> {
    fn clone(&self) -> Self {
        Self { inner: Arc::clone(&self.inner) }
    }
}

impl<LS, M> Debug for FixedFamily<LS, M>
where
    LS: FixedCardinality + Debug,
    M: Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Entries<'a, LS, M>(&'a [OnceLock<M>], PhantomData<LS>);

        impl<LS: FixedCardinality + Debug, M: Debug> Debug for Entries<'_, LS, M> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut map = f.debug_map();
                for (idx, slot) in self.0.iter().enumerate() {
                    if let Some(metric) = slot.get()
                        && let Some(labels) = LS::from_index(idx)
                    {
                        map.entry(&labels, metric);
                    }
                }
                map.finish()
            }
        }

        f.debug_struct("FixedFamily")
            .field("capacity", &LS::CARDINALITY)
            .field("metrics", &Entries(&self.inner.slots, PhantomData::<LS>))
            .finish()
    }
}

impl<LS, M> Default for FixedFamily<LS, M>
where
    LS: FixedCardinality,
    M: Default + 'static,
{
    fn default() -> Self {
        Self::new(M::default)
    }
}

impl<LS, M> FixedFamily<LS, M>
where
    LS: FixedCardinality,
{
    /// Creates a new fixed-cardinality metric family with a custom metric factory.
    pub fn new(metric_factory: impl Fn() -> M + Send + Sync + 'static) -> Self {
        Self::new_with_labels(move |_| metric_factory())
    }

    /// Creates a new fixed-cardinality metric family with a label-aware metric factory.
    pub fn new_with_labels(metric_factory: impl Fn(&LS) -> M + Send + Sync + 'static) -> Self {
        let mut slots = Vec::with_capacity(LS::CARDINALITY);
        slots.resize_with(LS::CARDINALITY, OnceLock::new);

        Self {
            inner: Arc::new(FixedFamilyInner {
                slots: slots.into_boxed_slice(),
                initialized: AtomicUsize::new(0),
                metric_factory: Box::new(metric_factory),
            }),
        }
    }

    #[inline]
    fn slot(&self, labels: &LS) -> &OnceLock<M> {
        &self.inner.slots[labels.to_index()]
    }

    #[cold]
    #[inline(never)]
    fn init_slot<'a>(&'a self, slot: &'a OnceLock<M>, labels: &LS) -> &'a M {
        slot.get_or_init(|| {
            let metric = (self.inner.metric_factory)(labels);
            self.inner.initialized.fetch_add(1, Ordering::Release);
            metric
        })
    }

    /// Returns the total number of label combinations supported by this family (`LS::CARDINALITY`).
    #[inline]
    pub const fn capacity(&self) -> usize {
        LS::CARDINALITY
    }

    /// Returns the number of label combinations currently initialized in this family.
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.initialized.load(Ordering::Acquire)
    }

    /// Returns `true` if no label combinations have been initialized in this family yet.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` if the metric for the specified labels has been initialized.
    #[inline]
    pub fn contains(&self, labels: &LS) -> bool {
        self.slot(labels).get().is_some()
    }

    /// Returns a reference to the metric for the specified labels if it has been initialized.
    #[inline]
    pub fn get(&self, labels: &LS) -> Option<&M> {
        self.slot(labels).get()
    }

    /// Returns a reference to the metric for the specified labels, initializing it with this
    /// family's metric factory if it has not been accessed yet.
    ///
    /// Once initialized, lookups are lock-free, hash-free, and zero-allocation.
    #[inline]
    pub fn get_or_new(&self, labels: &LS) -> &M {
        let slot = self.slot(labels);
        if let Some(metric) = slot.get() {
            return metric;
        }
        self.init_slot(slot, labels)
    }

    /// Ensures a metric is initialized for the specified labels.
    ///
    /// Returns `true` if this call initialized the slot, or `false` if it was already initialized.
    pub fn init(&self, labels: &LS) -> bool {
        let slot = self.slot(labels);
        if slot.get().is_some() {
            return false;
        }
        let mut created = false;
        slot.get_or_init(|| {
            created = true;
            let metric = (self.inner.metric_factory)(labels);
            self.inner.initialized.fetch_add(1, Ordering::Release);
            metric
        });
        created
    }

    /// Initializes metrics for all `LS::CARDINALITY` label combinations.
    ///
    /// Combinations that are already initialized are left untouched.
    pub fn init_all(&self) {
        for (idx, slot) in self.inner.slots.iter().enumerate() {
            if slot.get().is_none() {
                let labels = LS::from_index(idx).expect(
                    "FixedCardinality::from_index must return Some for all indices < CARDINALITY",
                );
                self.init_slot(slot, &labels);
            }
        }
    }
}

impl<LS, M: TypedMetric> TypedMetric for FixedFamily<LS, M> {
    const TYPE: MetricType = <M as TypedMetric>::TYPE;
}

impl<LS: LabelSetSchema, M> MetricLabelSet for FixedFamily<LS, M> {
    type LabelSet = LS;
}

impl<LS, M> EncodeMetric for FixedFamily<LS, M>
where
    LS: FixedCardinality + EncodeLabelSet,
    M: EncodeMetric,
{
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        if self.inner.initialized.load(Ordering::Acquire) == 0 {
            return Ok(());
        }
        for (idx, slot) in self.inner.slots.iter().enumerate() {
            if let Some(metric) = slot.get()
                && !metric.is_empty()
            {
                let labels = LS::from_index(idx).expect(
                    "FixedCardinality::from_index must return Some for all indices < CARDINALITY",
                );
                encoder.encode_with_labels(metric, &labels)?;
            }
        }
        Ok(())
    }

    fn is_empty(&self) -> bool {
        if self.inner.initialized.load(Ordering::Acquire) == 0 {
            return true;
        }
        self.inner.slots.iter().filter_map(OnceLock::get).all(EncodeMetric::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::{
        encoder::{EncodeLabelValue, GaugeValue, LabelSetEncoder, LabelValueEncoder},
        metrics::{
            check_text_encoding,
            counter::{Counter, LazyCounter},
            histogram::{Histogram, exponential_buckets},
        },
    };

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Method {
        Get,
        Put,
    }

    impl EncodeLabelValue for Method {
        fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
            match self {
                Self::Get => encoder.encode_str("GET"),
                Self::Put => encoder.encode_str("PUT"),
            }
        }
    }

    impl FixedCardinality for Method {
        const CARDINALITY: usize = 2;

        fn to_index(&self) -> usize {
            match self {
                Self::Get => 0,
                Self::Put => 1,
            }
        }

        fn from_index(index: usize) -> Option<Self> {
            match index {
                0 => Some(Self::Get),
                1 => Some(Self::Put),
                _ => None,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Labels {
        method: Method,
        error: Option<bool>,
    }

    impl LabelSetSchema for Labels {
        fn for_each_name(f: &mut dyn FnMut(&str)) {
            f("method");
            f("error");
        }
    }

    impl EncodeLabelSet for Labels {
        fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
            encoder.encode("method", &self.method)?;
            encoder.encode("error", &self.error)?;
            Ok(())
        }
    }

    impl FixedCardinality for Labels {
        const CARDINALITY: usize = Method::CARDINALITY * Option::<bool>::CARDINALITY;

        fn to_index(&self) -> usize {
            self.method.to_index() * Option::<bool>::CARDINALITY + self.error.to_index()
        }

        fn from_index(index: usize) -> Option<Self> {
            if index >= Self::CARDINALITY {
                return None;
            }
            let error_idx = index % Option::<bool>::CARDINALITY;
            let method_idx = index / Option::<bool>::CARDINALITY;
            Some(Self {
                method: Method::from_index(method_idx)?,
                error: Option::<bool>::from_index(error_idx)?,
            })
        }
    }

    #[test]
    fn test_builtin_fixed_cardinality() {
        fn assert_bijection<T: FixedCardinality + PartialEq + std::fmt::Debug>() {
            for idx in 0..T::CARDINALITY {
                let value = T::from_index(idx).expect("index within cardinality must reconstruct");
                assert_eq!(value.to_index(), idx);
            }
            assert!(T::from_index(T::CARDINALITY).is_none());
            assert!(T::from_index(usize::MAX).is_none());
        }

        assert_eq!(<()>::CARDINALITY, 1);
        assert_bijection::<()>();

        assert_eq!(bool::CARDINALITY, 2);
        assert_bijection::<bool>();

        assert_eq!(Option::<bool>::CARDINALITY, 3);
        assert_bijection::<Option<bool>>();
        assert_eq!(Option::<bool>::from_index(0), Some(None));
        assert_eq!(Option::<bool>::from_index(1), Some(Some(false)));
        assert_eq!(Option::<bool>::from_index(2), Some(Some(true)));

        assert_eq!(PhantomData::<u8>::CARDINALITY, 1);
        assert_bijection::<PhantomData<u8>>();
    }

    #[test]
    fn test_fixed_family_deterministic_encoding() {
        check_text_encoding(
            |registry| {
                let http_requests = FixedFamily::<Labels, Counter>::default();
                registry
                    .register("http_requests", "Total HTTP requests", http_requests.clone())
                    .unwrap();

                // Insert out of index order to verify deterministic output order.
                http_requests.get_or_new(&Labels { method: Method::Put, error: None }).inc_by(3);
                http_requests
                    .get_or_new(&Labels { method: Method::Get, error: Some(true) })
                    .inc_by(2);
                http_requests.get_or_new(&Labels { method: Method::Get, error: None }).inc();
            },
            |output| {
                assert_eq!(
                    output,
                    indoc::indoc! {r#"
                        # TYPE http_requests counter
                        # HELP http_requests Total HTTP requests
                        http_requests_total{method="GET"} 1
                        http_requests_total{method="GET",error="true"} 2
                        http_requests_total{method="PUT"} 3
                        # EOF
                    "#}
                );
            },
        );
    }

    #[test]
    fn test_fixed_family_empty_and_init_all() {
        check_text_encoding(
            |registry| {
                let http_requests = FixedFamily::<Labels, Counter>::default();
                assert_eq!(http_requests.capacity(), 6);
                assert_eq!(http_requests.len(), 0);
                assert!(http_requests.is_empty());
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
                let http_requests = FixedFamily::<Labels, Counter>::default();
                let get_none = Labels { method: Method::Get, error: None };
                assert!(http_requests.init(&get_none));
                assert!(!http_requests.init(&get_none));
                http_requests.get(&get_none).unwrap().inc_by(5);

                http_requests.init_all();
                assert_eq!(http_requests.len(), 6);
                assert!(!http_requests.is_empty());
                // Existing slot must not be overwritten by init_all.
                assert_eq!(http_requests.get(&get_none).unwrap().total(), 5);

                registry
                    .register("http_requests", "Total HTTP requests", http_requests)
                    .unwrap();
            },
            |output| {
                assert_eq!(
                    output,
                    indoc::indoc! {r#"
                        # TYPE http_requests counter
                        # HELP http_requests Total HTTP requests
                        http_requests_total{method="GET"} 5
                        http_requests_total{method="GET",error="false"} 0
                        http_requests_total{method="GET",error="true"} 0
                        http_requests_total{method="PUT"} 0
                        http_requests_total{method="PUT",error="false"} 0
                        http_requests_total{method="PUT",error="true"} 0
                        # EOF
                    "#}
                );
            },
        );
    }

    #[test]
    fn test_fixed_family_label_aware_and_histogram() {
        let lazy = FixedFamily::<Labels, LazyCounter<u64>>::new_with_labels(|labels| {
            let base = match labels.method {
                Method::Get => 10,
                Method::Put => 20,
            };
            let bonus = match labels.error {
                None => 0,
                Some(false) => 1,
                Some(true) => 2,
            };
            LazyCounter::new(move || base + bonus)
        });

        let get_err = Labels { method: Method::Get, error: Some(true) };
        let put_none = Labels { method: Method::Put, error: None };
        assert!(!lazy.contains(&get_err));
        assert!(lazy.get(&get_err).is_none());
        assert_eq!(lazy.get_or_new(&get_err).fetch(), 12);
        assert!(lazy.contains(&get_err));
        assert_eq!(lazy.get_or_new(&put_none).fetch(), 20);
        assert_eq!(lazy.len(), 2);

        let hists = FixedFamily::<Labels, Histogram>::new(|| {
            Histogram::new(exponential_buckets(0.005, 2.0, 4))
        });
        hists.get_or_new(&put_none).observe(0.01);
        assert_eq!(hists.get(&put_none).unwrap().with_snapshot(|s| s.count()), 1);
    }

    #[test]
    fn test_fixed_family_with_empty_children_skips_orphan_header() {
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

        let empty_a = Arc::new(AtomicBool::new(true));
        let empty_b = Arc::new(AtomicBool::new(true));
        let labels_a = Labels { method: Method::Get, error: None };
        let labels_b = Labels { method: Method::Put, error: None };

        let family = FixedFamily::<Labels, ConditionalGauge>::new_with_labels({
            let a = Arc::clone(&empty_a);
            let b = Arc::clone(&empty_b);
            move |labels| match labels.method {
                Method::Get => ConditionalGauge(Arc::clone(&a)),
                Method::Put => ConditionalGauge(Arc::clone(&b)),
            }
        });
        assert!(family.init(&labels_a));
        assert!(family.init(&labels_b));

        assert_eq!(family.len(), 2);
        assert!(!family.is_empty());
        assert!(EncodeMetric::is_empty(&family));

        check_text_encoding(
            |registry| {
                registry.register("cond_gauge", "Conditional gauge", family.clone()).unwrap();
            },
            |output| {
                assert_eq!(output, "# EOF\n");
            },
        );

        empty_a.store(false, Ordering::Relaxed);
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
                        cond_gauge{method="GET"} 42
                        # EOF
                    "#}
                );
            },
        );
    }

    #[test]
    fn test_fixed_family_concurrent_init() {
        use std::sync::Barrier;

        let invocations = Arc::new(AtomicUsize::new(0));
        let family = FixedFamily::<Labels, Counter>::new({
            let invocations = Arc::clone(&invocations);
            move || {
                invocations.fetch_add(1, Ordering::Relaxed);
                Counter::default()
            }
        });
        let labels = Labels { method: Method::Get, error: None };
        let barrier = Arc::new(Barrier::new(8));
        let created_count = Arc::new(AtomicUsize::new(0));

        std::thread::scope(|s| {
            for _ in 0..8 {
                let family = family.clone();
                let barrier = Arc::clone(&barrier);
                let created_count = Arc::clone(&created_count);
                s.spawn(move || {
                    barrier.wait();
                    if family.init(&labels) {
                        created_count.fetch_add(1, Ordering::Relaxed);
                    }
                    family.get_or_new(&labels).inc();
                });
            }
        });

        assert_eq!(invocations.load(Ordering::Relaxed), 1);
        assert_eq!(created_count.load(Ordering::Relaxed), 1);
        assert_eq!(family.len(), 1);
        assert_eq!(family.get(&labels).unwrap().total(), 8);
    }
}
