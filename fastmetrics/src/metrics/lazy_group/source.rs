//! Grouped source implementations for [`LazyGroup`](crate::metrics::lazy_group::LazyGroup).
//!
//! These types power "sample once per scrape" behavior for lazy metrics derived from the same
//! [`LazyGroup`]. They are crate-private and constructed by crate-internal glue.
//
// NOTE: This module is intentionally *not* user-facing. Users should only interact with `LazyGroup`
// and `LazyGauge`/`LazyCounter`.

use std::{marker::PhantomData, rc::Rc, sync::Arc, time::Duration};

use crate::{
    metrics::{
        counter::{CounterValue, LazyCounter},
        gauge::{GaugeValue, LazyGauge},
        internal::lazy::LazySource,
        lazy_group::LazyGroup,
    },
    registry::scrape,
};

/// Constructs a `LazyCounter` derived from the shared `LazyGroup` sample.
///
/// `created` controls whether the counter should expose a `_created` timestamp in the OpenMetrics
/// output.
pub(crate) fn counter_from_group<S, N, M>(
    group: LazyGroup<S>,
    map: M,
    created: Option<Duration>,
) -> LazyCounter<N>
where
    S: Send + Sync + 'static,
    M: Fn(&S) -> N + Send + Sync + 'static,
    N: CounterValue + 'static,
{
    LazyCounter::from_source(Arc::new(GroupedLazySource::<S, N, _>::new(group, map)), created)
}

/// Constructs a `LazyGauge` derived from the shared `LazyGroup` sample.
///
/// This lives in the `lazy_group` module so the "grouped" wiring remains localized and the
/// `LazyGauge` type stays focused on encoding behavior.
pub(crate) fn gauge_from_group<S, N, M>(group: LazyGroup<S>, map: M) -> LazyGauge<N>
where
    S: Send + Sync + 'static,
    M: Fn(&S) -> N + Send + Sync + 'static,
    N: GaugeValue + 'static,
{
    LazyGauge::from_source(Arc::new(GroupedLazySource::<S, N, _>::new(group, map)))
}

/// A lazy source whose value is derived from a shared per-scrape sample.
pub(crate) struct GroupedLazySource<S, N, M> {
    pub(crate) group: LazyGroup<S>,
    pub(crate) map: M,
    pub(crate) _marker: PhantomData<N>,
}

impl<S, N, M> GroupedLazySource<S, N, M> {
    #[inline]
    pub(crate) fn new(group: LazyGroup<S>, map: M) -> Self {
        Self { group, map, _marker: PhantomData }
    }
}

impl<S, N, M> LazySource<N> for GroupedLazySource<S, N, M>
where
    S: Send + Sync + 'static,
    M: Fn(&S) -> N + Send + Sync + 'static,
    N: Send + Sync + 'static,
{
    #[inline]
    fn load(&self) -> N {
        if !scrape::is_active() {
            let sample = (self.group.sample.as_ref())();
            return (self.map)(&sample);
        }

        if let Some(cached) = scrape::get::<S>(self.group.key) {
            return (self.map)(&cached);
        }

        // Execute user sampler outside any TLS `RefCell` borrow so re-entrant
        // `LazyGroup` fetches or nested scrapes cannot trigger `BorrowMutError`.
        let sample = Rc::new((self.group.sample.as_ref())());
        let sample = scrape::insert_if_absent(self.group.key, sample);
        (self.map)(&sample)
    }
}
