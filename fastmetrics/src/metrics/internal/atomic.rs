use std::{fmt, sync::atomic::*};

use super::number::Number;

/// Atomic operations for integer or floating-point metric values.
///
/// # Note
///
/// - `add`/`sub` use the underlying atomic add/sub operations for integers (which may wrap on
///   overflow/underflow) and a CAS loop for floating-point values.
/// - For conditional or saturating updates, use [`Atomic::try_update`] (which avoids redundant CAS
///   writes when no change is needed) or [`Atomic::update`].
pub trait Atomic: Default + Send + Sync {
    /// The numeric value type stored by this atomic.
    type Value: Number;

    /// Creates a new atomic initialized with `v`.
    fn new(v: Self::Value) -> Self;

    /// Gets the current value.
    fn get(&self) -> Self::Value;

    /// Sets the value to `v`.
    fn set(&self, v: Self::Value);

    /// Atomically sets the value to the maximum of the current value and `v`.
    ///
    /// If `v` is not greater than the current value (including `NaN` for floating-point values),
    /// the current value is left unchanged.
    fn set_max(&self, v: Self::Value);

    /// Adds `v` to the current value.
    fn add(&self, v: Self::Value);

    /// Subtracts `v` from the current value.
    fn sub(&self, v: Self::Value);

    /// Atomically updates the current value unconditionally.
    #[cfg_attr(not(test), allow(dead_code))]
    fn update<F>(&self, f: F)
    where
        F: FnMut(Self::Value) -> Self::Value;

    /// Atomically updates the current value if `f` returns `Some(new_value)`.
    ///
    /// If `f` returns `None`, the update is aborted without performing a CAS write.
    fn try_update<F>(&self, f: F)
    where
        F: FnMut(Self::Value) -> Option<Self::Value>;
}

macro_rules! impl_atomic_for_integer {
    ($($ty:ident => $atomic:ident);* $(;)?) => ($(
        impl Atomic for $atomic {
            type Value = $ty;

            #[inline(always)]
            fn new(v: $ty) -> Self {
                $atomic::new(v)
            }

            #[inline(always)]
            fn get(&self) -> $ty {
                self.load(Ordering::Relaxed)
            }

            #[inline(always)]
            fn set(&self, v: $ty) {
                self.store(v, Ordering::Relaxed);
            }

            #[inline(always)]
            fn set_max(&self, v: $ty) {
                self.fetch_max(v, Ordering::Relaxed);
            }

            #[inline(always)]
            fn add(&self, v: $ty) {
                self.fetch_add(v, Ordering::Relaxed);
            }

            #[inline(always)]
            fn sub(&self, v: $ty) {
                self.fetch_sub(v, Ordering::Relaxed);
            }

            #[inline]
            fn update<F>(&self, f: F)
            where
                F: FnMut($ty) -> $ty,
            {
                $atomic::update(self, Ordering::Relaxed, Ordering::Relaxed, f);
            }

            #[inline]
            fn try_update<F>(&self, f: F)
            where
                F: FnMut($ty) -> Option<$ty>,
            {
                let _ = $atomic::try_update(self, Ordering::Relaxed, Ordering::Relaxed, f);
            }
        }
    )*);
}

impl_atomic_for_integer! {
    i32 => AtomicI32;
    i64 => AtomicI64;
    isize => AtomicIsize;

    u32 => AtomicU32;
    u64 => AtomicU64;
    usize => AtomicUsize;
}

macro_rules! define_atomic_float {
    ($(
        $(#[$meta:meta])*
        $name:ident($inner:ident) => $float:ident
    );* $(;)?) => ($(
        $(#[$meta])*
        #[repr(transparent)]
        pub struct $name($inner);

        impl $name {
            /// Creates a new atomic floating-point value initialized with `v`.
            #[inline(always)]
            pub const fn new(v: $float) -> Self {
                Self($inner::new(v.to_bits()))
            }
        }

        impl Default for $name {
            #[inline(always)]
            fn default() -> Self {
                Self::new(0.0)
            }
        }

        impl From<$float> for $name {
            #[inline(always)]
            fn from(v: $float) -> Self {
                Self::new(v)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(&self.get(), f)
            }
        }

        impl Atomic for $name {
            type Value = $float;

            #[inline(always)]
            fn new(v: $float) -> Self {
                Self::new(v)
            }

            #[inline(always)]
            fn get(&self) -> $float {
                $float::from_bits(self.0.load(Ordering::Relaxed))
            }

            #[inline(always)]
            fn set(&self, v: $float) {
                self.0.store(v.to_bits(), Ordering::Relaxed);
            }

            #[inline]
            fn set_max(&self, v: $float) {
                self.try_update(|old| (v > old).then_some(v));
            }

            #[inline]
            fn add(&self, v: $float) {
                self.0.update(Ordering::Relaxed, Ordering::Relaxed, |old_bits| {
                    let old_value = $float::from_bits(old_bits);
                    $float::to_bits(old_value + v)
                });
            }

            #[inline]
            fn sub(&self, v: $float) {
                self.0.update(Ordering::Relaxed, Ordering::Relaxed, |old_bits| {
                    let old_value = $float::from_bits(old_bits);
                    $float::to_bits(old_value - v)
                });
            }

            #[inline]
            fn update<F>(&self, mut f: F)
            where
                F: FnMut($float) -> $float,
            {
                self.0.update(Ordering::Relaxed, Ordering::Relaxed, |old_bits| {
                    let old_value = $float::from_bits(old_bits);
                    let new_value = f(old_value);
                    $float::to_bits(new_value)
                });
            }

            #[inline]
            fn try_update<F>(&self, mut f: F)
            where
                F: FnMut($float) -> Option<$float>,
            {
                let _ = self.0.try_update(Ordering::Relaxed, Ordering::Relaxed, |old_bits| {
                    let old_value = $float::from_bits(old_bits);
                    f(old_value).map($float::to_bits)
                });
            }
        }
    )*);
}

define_atomic_float! {
    /// A 32-bit floating-point atomic stored as IEEE-754 bits in an [`AtomicU32`].
    AtomicF32(AtomicU32) => f32;
    /// A 64-bit floating-point atomic stored as IEEE-754 bits in an [`AtomicU64`].
    AtomicF64(AtomicU64) => f64;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atomic_f32() {
        let value = AtomicF32::default();
        assert_eq!(value.get(), 0.0f32);

        value.set(100f32);
        assert_eq!(value.get(), 100f32);

        value.add(10f32);
        assert_eq!(value.get(), 110f32);

        value.sub(10f32);
        assert_eq!(value.get(), 100f32);
    }

    #[test]
    fn test_atomic_f64() {
        let value = AtomicF64::new(100f64);
        assert_eq!(value.get(), 100f64);
        assert_eq!(format!("{value:?}"), "100.0");

        value.add(10f64);
        assert_eq!(value.get(), 110f64);

        value.sub(10f64);
        assert_eq!(value.get(), 100f64);
    }

    #[test]
    fn test_atomic_i32_update_saturating_overflow_underflow() {
        let value = AtomicI32::new(0);

        value.set(i32::MAX);
        Atomic::update(&value, |old| old.saturating_add(1));
        assert_eq!(value.get(), i32::MAX);

        value.set(i32::MIN);
        Atomic::update(&value, |old| old.saturating_sub(1));
        assert_eq!(value.get(), i32::MIN);
    }

    #[test]
    fn test_atomic_u64_try_update() {
        let value = AtomicU64::new(u64::MAX);

        Atomic::try_update(&value, |old| {
            let next = old.saturating_add(1);
            (next != old).then_some(next)
        });
        assert_eq!(value.get(), u64::MAX);

        value.set(10);
        Atomic::try_update(&value, |old| (old < 20).then_some(old + 5));
        assert_eq!(value.get(), 15);

        Atomic::try_update(&value, |old| (old > 20).then_some(0));
        assert_eq!(value.get(), 15);
    }

    #[test]
    fn test_atomic_set_max() {
        let int_val = AtomicI64::new(-10);
        int_val.set_max(-20);
        assert_eq!(int_val.get(), -10);
        int_val.set_max(5);
        assert_eq!(int_val.get(), 5);

        let uint_val = AtomicU64::new(0);
        uint_val.set_max(42);
        assert_eq!(uint_val.get(), 42);
        uint_val.set_max(10);
        assert_eq!(uint_val.get(), 42);

        let float_val = AtomicF64::new(-5.0);
        float_val.set_max(-10.0);
        assert_eq!(float_val.get(), -5.0);
        float_val.set_max(-2.0);
        assert_eq!(float_val.get(), -2.0);
        float_val.set_max(f64::NAN);
        assert_eq!(float_val.get(), -2.0);
    }
}
