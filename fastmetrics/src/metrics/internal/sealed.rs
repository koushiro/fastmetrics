use std::sync::atomic::*;

use super::{
    atomic::{Atomic, AtomicF32, AtomicF64},
    number::Number,
};
use crate::encoder;

pub trait CounterValue: Number + Into<encoder::CounterValue> + 'static {
    type Atomic: Atomic<Value = Self>;
}

macro_rules! impl_sealed_counter_value {
    ($($num:ident => $atomic:ident);* $(;)?) => ($(
        impl CounterValue for $num {
            type Atomic = $atomic;
        }
    )*);
}

impl_sealed_counter_value! {
    u32 => AtomicU32;
    u64 => AtomicU64;
    usize => AtomicUsize;

    f32 => AtomicF32;
    f64 => AtomicF64;
}

pub trait SaturatingCounterValue: CounterValue {
    fn saturating_add(self, rhs: Self) -> Self;
}

macro_rules! impl_sealed_saturating_counter_value {
    ($($ty:ty),* $(,)?) => ($(
        impl SaturatingCounterValue for $ty {
            #[inline]
            fn saturating_add(self, rhs: Self) -> Self {
                <$ty>::saturating_add(self, rhs)
            }
        }
    )*);
}

impl_sealed_saturating_counter_value!(u32, u64, usize);

pub trait GaugeValue: Number + Into<encoder::GaugeValue> + 'static {
    type Atomic: Atomic<Value = Self>;
}

macro_rules! impl_sealed_gauge_value {
    ($($num:ident => $atomic:ident);* $(;)?) => ($(
        impl GaugeValue for $num {
            type Atomic = $atomic;
        }
    )*);
}

impl_sealed_gauge_value! {
    i32 => AtomicI32;
    i64 => AtomicI64;
    isize => AtomicIsize;

    u32 => AtomicU32;
    u64 => AtomicU64;
    usize => AtomicUsize;

    f32 => AtomicF32;
    f64 => AtomicF64;
}

pub trait SaturatingGaugeValue: GaugeValue {
    fn saturating_add(self, rhs: Self) -> Self;
    fn saturating_sub(self, rhs: Self) -> Self;
}

macro_rules! impl_sealed_saturating_gauge_value {
    ($($ty:ty),* $(,)?) => ($(
        impl SaturatingGaugeValue for $ty {
            #[inline]
            fn saturating_add(self, rhs: Self) -> Self {
                <$ty>::saturating_add(self, rhs)
            }

            #[inline]
            fn saturating_sub(self, rhs: Self) -> Self {
                <$ty>::saturating_sub(self, rhs)
            }
        }
    )*);
}

impl_sealed_saturating_gauge_value!(i32, i64, isize, u32, u64, usize);

pub trait UnknownValue: Number + Into<encoder::UnknownValue> + 'static {}

impl UnknownValue for i32 {}
impl UnknownValue for i64 {}
impl UnknownValue for isize {}
impl UnknownValue for u32 {}
impl UnknownValue for u64 {}
impl UnknownValue for usize {}
impl UnknownValue for f32 {}
impl UnknownValue for f64 {}
