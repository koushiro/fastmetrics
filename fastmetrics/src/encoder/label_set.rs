use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, LinkedList, VecDeque},
    rc::Rc,
    sync::Arc,
};

use crate::error::Result;

/// Trait for encoding a set of labels.
pub trait LabelSetEncoder {
    /// Encodes a single `(name, value)` label pair.
    ///
    /// If `value.skip_encoding()` returns `true`, the entire label (name and value) is omitted
    /// from the encoded output.
    fn encode(&mut self, name: &str, value: &dyn EncodeLabelValue) -> Result<()>;
}

/// Trait for types that can be encoded as a set of labels.
///
/// This trait is implemented by types that represent collections of labels, such as
/// vectors or maps of label pairs. It provides the ability to encode multiple labels
/// as a complete set.
///
/// # Example
///
/// ```rust
/// # use fastmetrics::encoder::EncodeLabelSet;
/// // labels implements `EncodeLabelSet` and can be encoded as a label set
/// let labels = vec![("method", "GET"), ("status", "200")];
/// ```
pub trait EncodeLabelSet {
    /// Encodes this set of labels using the provided [`LabelSetEncoder`].
    fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()>;
}

impl EncodeLabelSet for () {
    fn encode(&self, _encoder: &mut dyn LabelSetEncoder) -> Result<()> {
        Ok(())
    }
}

macro_rules! impl_encode_label_set_for_pair_container {
    (<$($desc:tt)+) => (
        impl <$($desc)+ {
            #[inline]
            fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
                for (name, value) in self.iter() {
                    encoder.encode(name.as_ref(), value)?;
                }
                Ok(())
            }
        }
    )
}

impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for [(K, V)] }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue, const N: usize> EncodeLabelSet for [(K, V); N] }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for Vec<(K, V)> }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for VecDeque<(K, V)> }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for LinkedList<(K, V)> }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for BTreeSet<(K, V)> }
impl_encode_label_set_for_pair_container! { <K: AsRef<str>, V: EncodeLabelValue> EncodeLabelSet for BTreeMap<K, V> }

macro_rules! impl_encode_label_set_for_deref {
    (<$($desc:tt)+) => (
        impl <$($desc)+ {
            #[inline]
            fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
                (**self).encode(encoder)
            }
        }
    )
}

impl_encode_label_set_for_deref! { <'a, T> EncodeLabelSet for &'a T where T: ?Sized + EncodeLabelSet }
impl_encode_label_set_for_deref! { <'a, T> EncodeLabelSet for &'a mut T where T: ?Sized + EncodeLabelSet }
impl_encode_label_set_for_deref! { <'a, T> EncodeLabelSet for Cow<'a, T> where T: ?Sized + EncodeLabelSet + ToOwned }
impl_encode_label_set_for_deref! { <T> EncodeLabelSet for Box<T> where T: ?Sized + EncodeLabelSet }
impl_encode_label_set_for_deref! { <T> EncodeLabelSet for Rc<T> where T: ?Sized + EncodeLabelSet }
impl_encode_label_set_for_deref! { <T> EncodeLabelSet for Arc<T> where T: ?Sized + EncodeLabelSet }

////////////////////////////////////////////////////////////////////////////////

/// Trait for encoding an individual label value.
pub trait LabelValueEncoder {
    /// Encodes a string as a label value.
    fn encode_str(&mut self, value: &str) -> Result<()>;
    /// Encodes a boolean as a label value.
    fn encode_bool(&mut self, value: bool) -> Result<()>;
    /// Encodes a 64-bit signed integer as a label value.
    fn encode_i64(&mut self, value: i64) -> Result<()>;
    /// Encodes a 128-bit signed integer as a label value.
    fn encode_i128(&mut self, value: i128) -> Result<()>;
    /// Encodes a 64-bit unsigned integer as a label value.
    fn encode_u64(&mut self, value: u64) -> Result<()>;
    /// Encodes a 128-bit unsigned integer as a label value.
    fn encode_u128(&mut self, value: u128) -> Result<()>;
    /// Encodes a 32-bit floating point as a label value.
    fn encode_f32(&mut self, value: f32) -> Result<()>;
    /// Encodes a 64-bit floating point as a label value.
    fn encode_f64(&mut self, value: f64) -> Result<()>;
}

/// Trait for types that can be encoded as label values.
///
/// # Example
///
/// ```rust
/// # use fastmetrics::encoder::EncodeLabelValue;
/// let value: &str = "200"; // str implements `EncodeLabelValue`
/// let value: i32 = 200;    // integers implement `EncodeLabelValue`
/// let value: bool = true;  // bool implements `EncodeLabelValue`
/// ```
pub trait EncodeLabelValue {
    /// Encodes this type as a label value using the provided [`LabelValueEncoder`].
    fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()>;

    /// Returns whether this label value should be skipped during encoding.
    ///
    /// If this method returns `true`, the entire label (key and value) will be omitted
    /// from the encoded output. This can be used to avoid emitting labels with empty,
    /// default, or otherwise ignorable values.
    fn skip_encoding(&self) -> bool {
        false
    }
}

impl EncodeLabelValue for str {
    #[inline]
    fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
        encoder.encode_str(self)
    }
}

impl EncodeLabelValue for String {
    #[inline]
    fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
        encoder.encode_str(self)
    }
}

macro_rules! impl_encode_label_value_for {
    ($($($ty:ty),+ $(=> $target:ty)?);* $(;)?) => (
        $(
            impl_encode_label_value_for!(@group $($ty),+ $(=> $target)?);
        )*
    );
    (@group $($ty:ty),+) => (
        paste::paste! { $(
            impl EncodeLabelValue for $ty {
                #[inline]
                fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
                    encoder.[<encode_ $ty>](*self)
                }
            }
        )+ }
    );
    (@group $($ty:ty),+ => $target:ty) => (
        paste::paste! { $(
            impl EncodeLabelValue for $ty {
                #[inline]
                fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
                    encoder.[<encode_ $target>](*self as $target)
                }
            }
        )+ }
    );
}

impl_encode_label_value_for! {
    bool, i64, i128, u64, u128, f32, f64;
    i8, i16, i32, isize => i64;
    u8, u16, u32, usize => u64;
}

impl<T> EncodeLabelValue for Option<T>
where
    T: EncodeLabelValue,
{
    #[inline]
    fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
        match self {
            Some(value) => value.encode(encoder),
            None => Ok(()),
        }
    }

    #[inline]
    fn skip_encoding(&self) -> bool {
        self.is_none()
    }
}

macro_rules! impl_encode_label_value_for_deref {
    (<$($desc:tt)+) => (
        impl <$($desc)+ {
            #[inline]
            fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
                (**self).encode(encoder)
            }

            #[inline]
            fn skip_encoding(&self) -> bool {
                (**self).skip_encoding()
            }
        }
    )
}

impl_encode_label_value_for_deref! { <'a, T> EncodeLabelValue for &'a T where T: ?Sized + EncodeLabelValue }
impl_encode_label_value_for_deref! { <'a, T> EncodeLabelValue for &'a mut T where T: ?Sized + EncodeLabelValue }
impl_encode_label_value_for_deref! { <'a, T> EncodeLabelValue for Cow<'a, T> where T: ?Sized + EncodeLabelValue + ToOwned }
impl_encode_label_value_for_deref! { <T> EncodeLabelValue for Box<T> where T: ?Sized + EncodeLabelValue }
impl_encode_label_value_for_deref! { <T> EncodeLabelValue for Rc<T> where T: ?Sized + EncodeLabelValue }
impl_encode_label_value_for_deref! { <T> EncodeLabelValue for Arc<T> where T: ?Sized + EncodeLabelValue }
