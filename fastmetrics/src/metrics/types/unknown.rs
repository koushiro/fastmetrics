//! [Open Metrics Unknown](https://github.com/prometheus/OpenMetrics/blob/main/specification/OpenMetrics.md#unknown) metric type.

use crate::{
    encoder::{self, EncodeMetric, MetricEncoder},
    error::Result,
    raw::{MetricLabelSet, MetricType, Number, TypedMetric},
};

/// A marker trait for **unknown** metric value.
pub trait UnknownValue: Number + Into<encoder::UnknownValue> {}

impl UnknownValue for i32 {}
impl UnknownValue for i64 {}
impl UnknownValue for isize {}
impl UnknownValue for u32 {}
impl UnknownValue for u64 {}
impl UnknownValue for usize {}
impl UnknownValue for f32 {}
impl UnknownValue for f64 {}

/// Open Metrics [`Unknown`] metric, which **SHOULD NOT** be used. It **MAY** be used only when
/// it's impossible to determine the types of individual metrics from 3rd party systems.
///
/// # NOTE
///
/// A point in a metric with the [`Unknown`] type **MUST** have a single value.
#[derive(Clone, Debug, Default)]
pub struct Unknown<T> {
    value: T,
}

impl<T: UnknownValue> Unknown<T> {
    /// Create an [`Unknown`] metric with the given unknown value.
    pub const fn new(value: T) -> Self {
        Self { value }
    }

    /// Get the unknown value of the [`Unknown`] metric.
    #[inline]
    pub const fn get(&self) -> &T {
        &self.value
    }
}

impl<T: UnknownValue> TypedMetric for Unknown<T> {
    const TYPE: MetricType = MetricType::Unknown;
}

impl<T: UnknownValue> MetricLabelSet for Unknown<T> {
    type LabelSet = ();
}

impl<T: UnknownValue> EncodeMetric for Unknown<T> {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        encoder.encode_unknown((*self.get()).into(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::check_text_encoding;

    #[test]
    fn test_text_encoding() {
        check_text_encoding(
            |registry| {
                let unknown = Unknown::new(1);
                registry.register("my_unknown", "My unknown help", unknown.clone()).unwrap();
            },
            |output| {
                let expected = indoc::indoc! {r#"
                    # TYPE my_unknown unknown
                    # HELP my_unknown My unknown help
                    my_unknown 1
                    # EOF
                "#};
                assert_eq!(output, expected);
            },
        );

        check_text_encoding(
            |registry| {
                registry
                    .register("my_u64_unknown", "Unsigned u64 unknown", Unknown::new(u64::MAX))
                    .unwrap();
                registry
                    .register("my_usize_unknown", "Unsigned usize unknown", Unknown::new(42_usize))
                    .unwrap();
            },
            |output| {
                let expected = indoc::formatdoc! {r#"
                    # TYPE my_u64_unknown unknown
                    # HELP my_u64_unknown Unsigned u64 unknown
                    my_u64_unknown {}
                    # TYPE my_usize_unknown unknown
                    # HELP my_usize_unknown Unsigned usize unknown
                    my_usize_unknown 42
                    # EOF
                "#, u64::MAX};
                assert_eq!(output, expected);
            },
        );
    }
}
