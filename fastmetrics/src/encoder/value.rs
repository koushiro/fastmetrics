/// Encoded value of an unknown metric.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum UnknownValue {
    /// A 64-bit signed integer value.
    I64(i64),
    /// A 64-bit unsigned integer value.
    U64(u64),
    /// A 32-bit floating point value.
    F32(f32),
    /// A 64-bit floating point value.
    F64(f64),
}

impl UnknownValue {
    /// Converts this value to `f64`.
    #[inline]
    pub const fn as_f64(self) -> f64 {
        match self {
            Self::I64(value) => value as f64,
            Self::U64(value) => value as f64,
            Self::F32(value) => value as f64,
            Self::F64(value) => value,
        }
    }
}

/// Encoded value of a gauge metric.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum GaugeValue {
    /// A 64-bit signed integer value.
    I64(i64),
    /// A 64-bit unsigned integer value.
    U64(u64),
    /// A 32-bit floating point value.
    F32(f32),
    /// A 64-bit floating point value.
    F64(f64),
}

impl GaugeValue {
    /// Converts this value to `f64`.
    #[inline]
    pub const fn as_f64(self) -> f64 {
        match self {
            Self::I64(value) => value as f64,
            Self::U64(value) => value as f64,
            Self::F32(value) => value as f64,
            Self::F64(value) => value,
        }
    }
}

/// Encoded value of a counter metric.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CounterValue {
    /// A 64-bit unsigned integer value.
    U64(u64),
    /// A 32-bit floating point value.
    F32(f32),
    /// A 64-bit floating point value.
    F64(f64),
}

impl CounterValue {
    /// Converts this value to `f64`.
    #[inline]
    pub const fn as_f64(self) -> f64 {
        match self {
            Self::U64(value) => value as f64,
            Self::F32(value) => value as f64,
            Self::F64(value) => value,
        }
    }
}

macro_rules! impl_from_value {
    ($enum:ident { $($($ty:ty),+ => $variant:ident $(as $target:ty)?);* $(;)? }) => {
        $(
            impl_from_value!(@group $enum; $($ty),+ => $variant $(as $target)?);
        )*
    };
    (@group $enum:ident; $($ty:ty),+ => $variant:ident) => {
        $(
            impl From<$ty> for $enum {
                #[inline]
                fn from(value: $ty) -> Self {
                    Self::$variant(value)
                }
            }
        )+
    };
    (@group $enum:ident; $($ty:ty),+ => $variant:ident as $target:ty) => {
        $(
            impl From<$ty> for $enum {
                #[inline]
                fn from(value: $ty) -> Self {
                    Self::$variant(value as $target)
                }
            }
        )+
    };
}

impl_from_value!(UnknownValue {
    i64 => I64;
    i32, isize => I64 as i64;
    u64 => U64;
    u32, usize => U64 as u64;
    f32 => F32;
    f64 => F64;
});

impl_from_value!(GaugeValue {
    i64 => I64;
    i32, isize => I64 as i64;
    u64 => U64;
    u32, usize => U64 as u64;
    f32 => F32;
    f64 => F64;
});

impl_from_value!(CounterValue {
    u64 => U64;
    u32, usize => U64 as u64;
    f32 => F32;
    f64 => F64;
});
