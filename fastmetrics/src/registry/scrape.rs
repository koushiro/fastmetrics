use std::{
    any::Any,
    borrow::Cow,
    cell::RefCell,
    collections::{HashMap, btree_map, hash_map},
    iter::FusedIterator,
    marker::PhantomData,
    num::NonZeroU64,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use super::{MetricEntry, NameRule, Registry};

/// A read-only view of a [`Registry`] active for the duration of a [`Registry::scrape`] call.
///
/// The view can be iterated multiple times (for example, when an encoder performs a pre-pass
/// validation or collision check before emitting output) and always yields entries in deterministic
/// alphabetical order by canonical family name (`[namespace_]name[_unit]`).
///
/// This type is `!Send` and `!Sync` so it stays on the scraping thread where any scrape-scoped
/// sampling caches are active.
#[derive(Clone, Copy)]
pub struct ScrapeView<'a> {
    registry: &'a Registry,
    _not_send_sync: PhantomData<*const ()>,
}

impl<'a> ScrapeView<'a> {
    #[inline]
    pub(super) const fn new(registry: &'a Registry) -> Self {
        Self { registry, _not_send_sync: PhantomData }
    }

    /// Returns the [`NameRule`] configured on the scraped [`Registry`].
    #[inline]
    pub fn name_rule(&self) -> NameRule {
        self.registry.name_rule()
    }

    /// Returns the number of registered metric families in this view.
    #[inline]
    pub fn len(&self) -> usize {
        self.registry.len()
    }

    /// Returns `true` if no metric families are registered in this view.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.registry.is_empty()
    }

    /// Returns an iterator over `(family_name, &MetricEntry)` pairs in deterministic alphabetical
    /// order.
    #[inline]
    pub fn iter(&self) -> ScrapeIter<'a> {
        ScrapeIter(self.registry.metrics.iter())
    }
}

impl<'a> IntoIterator for ScrapeView<'a> {
    type Item = (&'a str, &'a MetricEntry);
    type IntoIter = ScrapeIter<'a>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &ScrapeView<'a> {
    type Item = (&'a str, &'a MetricEntry);
    type IntoIter = ScrapeIter<'a>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over `(family_name, &MetricEntry)` pairs produced by [`ScrapeView::iter`].
#[derive(Clone)]
pub struct ScrapeIter<'a>(btree_map::Iter<'a, Cow<'static, str>, MetricEntry>);

impl<'a> Iterator for ScrapeIter<'a> {
    type Item = (&'a str, &'a MetricEntry);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(name, entry)| (name.as_ref(), entry))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for ScrapeIter<'_> {
    #[inline]
    fn len(&self) -> usize {
        self.0.len()
    }
}

impl DoubleEndedIterator for ScrapeIter<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(|(name, entry)| (name.as_ref(), entry))
    }
}

impl FusedIterator for ScrapeIter<'_> {}

////////////////////////////////////////////////////////////////////////////////
// Crate-internal scrape-scoped cache (used by scrape-time shared samplers such as LazyGroup)

/// A unique key for an entry stored in the current thread's scrape-scoped cache.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct ScrapeKey(NonZeroU64);

static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

/// Generates a fresh, globally unique [`ScrapeKey`].
#[inline]
pub(crate) fn next_scrape_key() -> ScrapeKey {
    // Starts at 1 and never wraps in practice (~1.8e19 calls).
    let id = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
    ScrapeKey(NonZeroU64::new(id).expect("ScrapeKey must be non-zero"))
}

#[derive(Default)]
struct ScrapeContext {
    entries: HashMap<ScrapeKey, Rc<dyn Any>>,
}

thread_local! {
    static STACK: RefCell<Vec<ScrapeContext>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` inside a fresh scrape scope on the current thread.
///
/// The scope is automatically popped when `f` returns or unwinds.
#[inline]
pub(crate) fn with_scope<R>(f: impl FnOnce() -> R) -> R {
    struct ScrapeGuard {
        _not_send_sync: PhantomData<*const ()>,
    }

    impl Drop for ScrapeGuard {
        fn drop(&mut self) {
            STACK.with(|stack| {
                let mut stack = stack.borrow_mut();
                let _ = stack.pop();
            });
        }
    }

    STACK.with(|stack| stack.borrow_mut().push(ScrapeContext::default()));
    let _guard = ScrapeGuard { _not_send_sync: PhantomData };
    f()
}

/// Returns `true` if a scrape scope is currently active on the current thread.
#[inline]
pub(crate) fn is_active() -> bool {
    STACK.with(|stack| !stack.borrow().is_empty())
}

/// Looks up a cached value for `key` in the current scrape scope.
///
/// Releases the `RefCell` borrow before returning so caller callbacks can safely re-enter the
/// scrape cache without triggering `BorrowMutError`.
#[inline]
pub(crate) fn get<T: 'static>(key: ScrapeKey) -> Option<Rc<T>> {
    STACK.with(|stack| {
        let stack = stack.borrow();
        let ctx = stack.last()?;
        let value = ctx.entries.get(&key)?;
        // Correctness: a given `ScrapeKey` must only ever be used with a single value type `T`.
        Some(
            value
                .clone()
                .downcast::<T>()
                .expect("registry::scrape: cached entry type mismatch"),
        )
    })
}

/// Inserts `value` for `key` in the current scrape scope if absent, returning the cached handle.
///
/// Releases the `RefCell` borrow before returning so caller callbacks can safely re-enter the
/// scrape cache without triggering `BorrowMutError`.
#[inline]
pub(crate) fn insert_if_absent<T: 'static>(key: ScrapeKey, value: Rc<T>) -> Rc<T> {
    STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        let Some(ctx) = stack.last_mut() else {
            return value;
        };
        match ctx.entries.entry(key) {
            hash_map::Entry::Occupied(entry) => entry
                .get()
                .clone()
                .downcast::<T>()
                .expect("registry::scrape: cached entry type mismatch"),
            hash_map::Entry::Vacant(entry) => {
                entry.insert(value.clone() as Rc<dyn Any>);
                value
            },
        }
    })
}
