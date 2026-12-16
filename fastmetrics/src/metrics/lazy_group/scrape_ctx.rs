//! Scrape-scoped context for [`LazyGroup`](crate::metrics::lazy_group::LazyGroup).
//!
//! This module provides a thread-local "scrape scope" that lives for the duration of a single
//! encode call (e.g. `format::text::encode`). It enables lazy metrics derived from the same
//! `LazyGroup` to share a single expensive sampling operation per scrape.
//!
//! The scope is intentionally crate-private. Users should interact with this capability via
//! `metrics::lazy_group::LazyGroup`, `metrics::gauge::LazyGauge`, and
//! `metrics::counter::LazyCounter`.

use std::{
    any::Any,
    cell::RefCell,
    collections::{HashMap, hash_map},
    marker::PhantomData,
    rc::Rc,
};

use super::id::{self, LazyGroupId};

thread_local! {
    static STACK: RefCell<Vec<ScrapeContext>> = const { RefCell::new(Vec::new()) };
}

/// Runs `f` inside a fresh scrape scope on the current thread.
///
/// The scope is automatically popped when `f` returns or unwinds. If no [`LazyGroup`] has been
/// created in this process, this skips TLS access entirely.
#[inline]
pub(crate) fn with_scope<R>(f: impl FnOnce() -> R) -> R {
    if !id::has_any_lazy_group() {
        return f();
    }

    struct ScrapeGuard {
        // Ensure the guard cannot cross threads (`!Send + !Sync`).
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

/// Looks up a cached sample for `key` in the current scrape scope.
///
/// Releases the `RefCell` borrow before returning so caller callbacks can safely re-enter
/// `scrape_ctx` without triggering `BorrowMutError`.
#[inline]
pub(crate) fn get<T: 'static>(key: LazyGroupId) -> Option<Rc<T>> {
    STACK.with(|stack| {
        let stack = stack.borrow();
        let ctx = stack.last()?;
        let value = ctx.samples.get(&key)?;
        // Correctness: a given `LazyGroupId` must only ever be used with a single sample type `T`.
        Some(
            Rc::clone(value)
                .downcast::<T>()
                .expect("lazy_group::scrape_ctx: cached sample type mismatch"),
        )
    })
}

/// Inserts `value` for `key` in the current scrape scope if absent, returning the cached handle.
///
/// Releases the `RefCell` borrow before returning so caller callbacks can safely re-enter
/// `scrape_ctx` without triggering `BorrowMutError`.
#[inline]
pub(crate) fn insert_if_absent<T: 'static>(key: LazyGroupId, value: Rc<T>) -> Rc<T> {
    STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        let Some(ctx) = stack.last_mut() else {
            return value;
        };
        match ctx.samples.entry(key) {
            hash_map::Entry::Occupied(entry) => Rc::clone(entry.get())
                .downcast::<T>()
                .expect("lazy_group::scrape_ctx: cached sample type mismatch"),
            hash_map::Entry::Vacant(entry) => {
                entry.insert(Rc::clone(&value) as Rc<dyn Any>);
                value
            },
        }
    })
}

#[derive(Default)]
struct ScrapeContext {
    // Keyed by LazyGroup id. Values are type-erased single-thread samples.
    samples: HashMap<LazyGroupId, Rc<dyn Any>>,
}
