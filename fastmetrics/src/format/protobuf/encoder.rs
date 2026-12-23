use std::time::Duration;

use super::wire;
use crate::{
    encoder::{
        self, CounterValue, EncodeLabelSet, EncodeLabelValue, EncodeMetric,
        Exemplar as MetricExemplar, GaugeValue, UnknownValue,
    },
    error::{Error, Result},
    raw::{MetricType, bucket::Bucket, quantile::Quantile},
    registry::{RegisteredMetric, Registry},
};

/// Protobuf field numbers matching Prometheus's `io.prometheus.client` schema.
mod tag {
    pub mod family {
        pub const NAME: u32 = 1;
        pub const HELP: u32 = 2;
        pub const TYPE: u32 = 3;
        pub const METRIC: u32 = 4;
        pub const UNIT: u32 = 5;
    }

    pub mod metric {
        pub const LABEL: u32 = 1;
        pub const GAUGE: u32 = 2;
        pub const COUNTER: u32 = 3;
        pub const SUMMARY: u32 = 4;
        pub const UNTYPED: u32 = 5;
        pub const TIMESTAMP_MS: u32 = 6;
        pub const HISTOGRAM: u32 = 7;
    }

    pub mod label_pair {
        pub const NAME: u32 = 1;
        pub const VALUE: u32 = 2;
    }

    pub mod scalar {
        pub const VALUE: u32 = 1;
    }

    pub mod counter {
        pub const VALUE: u32 = 1;
        pub const EXEMPLAR: u32 = 2;
        pub const CREATED_TIMESTAMP: u32 = 3;
    }

    pub mod histogram {
        pub const SAMPLE_COUNT: u32 = 1;
        pub const SAMPLE_SUM: u32 = 2;
        pub const BUCKET: u32 = 3;
        pub const CREATED_TIMESTAMP: u32 = 15;
    }

    pub mod bucket {
        pub const CUMULATIVE_COUNT: u32 = 1;
        pub const UPPER_BOUND: u32 = 2;
        pub const EXEMPLAR: u32 = 3;
    }

    pub mod summary {
        pub const SAMPLE_COUNT: u32 = 1;
        pub const SAMPLE_SUM: u32 = 2;
        pub const QUANTILE: u32 = 3;
        pub const CREATED_TIMESTAMP: u32 = 4;
    }

    pub mod quantile {
        pub const QUANTILE: u32 = 1;
        pub const VALUE: u32 = 2;
    }

    pub mod exemplar {
        pub const LABEL: u32 = 1;
        pub const VALUE: u32 = 2;
        pub const TIMESTAMP: u32 = 3;
    }
}

/// Maps a [`MetricType`] to the `io.prometheus.client.MetricType` enum wire value.
const fn metric_type_id(metric_type: MetricType) -> i32 {
    match metric_type {
        MetricType::Counter => 0,        // COUNTER
        MetricType::Gauge => 1,          // GAUGE
        MetricType::StateSet => 1,       // GAUGE
        MetricType::Info => 1,           // GAUGE
        MetricType::Summary => 2,        // SUMMARY
        MetricType::Unknown => 3,        // UNTYPED
        MetricType::Histogram => 4,      // HISTOGRAM
        MetricType::GaugeHistogram => 5, // GAUGE_HISTOGRAM
    }
}

pub(super) fn encode(buffer: &mut impl bytes::BufMut, registry: &Registry) -> Result<()> {
    let mut encoder = Encoder::with_capacity(registry.metrics.len());
    encoder.encode_registry(registry)?;
    let required = encoder.output.len();
    let remaining = buffer.remaining_mut();
    if required > remaining {
        return Err(Error::unexpected("insufficient buffer capacity to encode protobuf metrics")
            .with_context("required", required)
            .with_context("remaining", remaining));
    }
    // Commit only after collection and the capacity check succeed.
    buffer.put_slice(&encoder.output);
    Ok(())
}

struct Encoder {
    output: Vec<u8>,
    family: Vec<u8>,
    name: String,
    scratch: Scratch,
}

impl Encoder {
    fn with_capacity(family_count: usize) -> Self {
        Self {
            output: Vec::with_capacity(family_count.saturating_mul(256)),
            family: Vec::with_capacity(if family_count > 0 { 512 } else { 0 }),
            name: String::new(),
            scratch: Scratch::default(),
        }
    }

    fn encode_registry(&mut self, registry: &Registry) -> Result<()> {
        for (family_name, entry) in &registry.metrics {
            self.encode_family(family_name.as_ref(), entry)?;
        }
        Ok(())
    }

    fn encode_family(&mut self, family_name: &str, entry: &RegisteredMetric) -> Result<()> {
        let metric = entry.metric.as_ref();
        if metric.is_empty() {
            return Ok(());
        }

        let metadata = &entry.metadata;
        let name = if metadata.metric_type() == MetricType::Info {
            self.name.clear();
            self.name.push_str(family_name);
            self.name.push_str("_info");
            self.name.as_str()
        } else {
            family_name
        };

        self.family.clear();
        wire::string(&mut self.family, tag::family::NAME, name);
        wire::string(&mut self.family, tag::family::HELP, metadata.help());
        wire::enumeration(
            &mut self.family,
            tag::family::TYPE,
            metric_type_id(metadata.metric_type()),
        );
        if let Some(unit) = metadata.unit() {
            wire::string(&mut self.family, tag::family::UNIT, unit.as_str());
        }

        self.scratch.labels.clear();
        let mut label_encoder = LabelSetEncoder::new(
            &mut self.scratch.labels,
            tag::metric::LABEL,
            &mut self.scratch.label_value,
        );
        entry.const_labels.as_ref().encode(&mut label_encoder)?;
        metric.encode(&mut MetricEncoder {
            family: &mut self.family,
            scratch: &mut self.scratch,
            state_label_name: name,
        })?;

        wire::delimited(&mut self.output, &self.family);
        Ok(())
    }
}

#[derive(Default)]
struct Scratch {
    /// Encoded payload for the current Metric value submessage (Counter/Histogram/Summary).
    value: Vec<u8>,
    /// Encoded payload for a repeated child submessage (Histogram Bucket or Summary Quantile).
    item: Vec<u8>,
    /// Pre-encoded `Metric.label` fields for the active const + family + per-metric labels.
    labels: Vec<u8>,
    /// Encoded payload for the current `Exemplar` submessage.
    exemplar: Vec<u8>,
    /// Reusable text buffer for formatting a single label value before length-prefixing.
    label_value: String,
}

struct MetricEncoder<'a> {
    family: &'a mut Vec<u8>,
    scratch: &'a mut Scratch,
    state_label_name: &'a str,
}

impl MetricEncoder<'_> {
    fn scalar(&mut self, tag: u32, value: f64, timestamp: Option<Duration>) {
        self.emit_direct(tag, timestamp, wire::double_len(tag::scalar::VALUE), |buffer| {
            wire::double(buffer, tag::scalar::VALUE, value);
        });
    }

    fn emit_direct(
        &mut self,
        tag: u32,
        timestamp: Option<Duration>,
        value_len: usize,
        encode: impl FnOnce(&mut Vec<u8>),
    ) {
        write_metric(
            self.family,
            &self.scratch.labels,
            timestamp.map(timestamp_millis),
            tag,
            value_len,
            encode,
        );
    }

    fn emit(&mut self, tag: u32, timestamp: Option<Duration>) {
        write_metric(
            self.family,
            &self.scratch.labels,
            timestamp.map(timestamp_millis),
            tag,
            self.scratch.value.len(),
            |buffer| buffer.extend_from_slice(&self.scratch.value),
        );
    }

    fn with_extra_label<R>(
        &mut self,
        name: &str,
        value: &str,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let len = self.scratch.labels.len();
        append_label(&mut self.scratch.labels, tag::metric::LABEL, name, value);
        let result = f(self);
        self.scratch.labels.truncate(len);
        result
    }

    fn with_extra_labels<R>(
        &mut self,
        label_set: &dyn EncodeLabelSet,
        f: impl FnOnce(&mut Self) -> Result<R>,
    ) -> Result<R> {
        let len = self.scratch.labels.len();
        let mut encoder = LabelSetEncoder::new(
            &mut self.scratch.labels,
            tag::metric::LABEL,
            &mut self.scratch.label_value,
        );
        let result = label_set.encode(&mut encoder).and_then(|()| f(self));
        self.scratch.labels.truncate(len);
        result
    }

    fn encode_histogram_direct(
        &mut self,
        buckets: &[Bucket],
        count: u64,
        sum: f64,
        timestamp: Option<Duration>,
    ) {
        let mut len = wire::uint64_len(tag::histogram::SAMPLE_COUNT, count)
            + wire::double_len(tag::histogram::SAMPLE_SUM);
        let mut cumulative = 0_u64;
        // Both passes use the same snapshot without collecting the metric again.
        for bucket in buckets {
            cumulative = cumulative.saturating_add(bucket.count());
            let bucket_len = wire::uint64_len(tag::bucket::CUMULATIVE_COUNT, cumulative)
                + wire::double_len(tag::bucket::UPPER_BOUND);
            len += wire::message_len(tag::histogram::BUCKET, bucket_len);
        }
        self.emit_direct(tag::metric::HISTOGRAM, timestamp, len, |buffer| {
            wire::uint64(buffer, tag::histogram::SAMPLE_COUNT, count);
            wire::double(buffer, tag::histogram::SAMPLE_SUM, sum);
            let mut cumulative = 0_u64;
            for bucket in buckets {
                cumulative = cumulative.saturating_add(bucket.count());
                let bucket_len = wire::uint64_len(tag::bucket::CUMULATIVE_COUNT, cumulative)
                    + wire::double_len(tag::bucket::UPPER_BOUND);
                wire::message_header(buffer, tag::histogram::BUCKET, bucket_len);
                wire::uint64(buffer, tag::bucket::CUMULATIVE_COUNT, cumulative);
                wire::double(buffer, tag::bucket::UPPER_BOUND, bucket.upper_bound());
            }
        });
    }

    fn encode_histogram_buffered(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<MetricExemplar<'_>>]>,
        count: u64,
        sum: f64,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let Scratch { value, item, exemplar: exemplar_buf, label_value, .. } = &mut self.scratch;
        value.clear();
        wire::uint64(value, tag::histogram::SAMPLE_COUNT, count);
        wire::double(value, tag::histogram::SAMPLE_SUM, sum);
        let mut cumulative_count = 0_u64;
        for (idx, source) in buckets.iter().enumerate() {
            cumulative_count = cumulative_count.saturating_add(source.count());
            item.clear();
            wire::uint64(item, tag::bucket::CUMULATIVE_COUNT, cumulative_count);
            wire::double(item, tag::bucket::UPPER_BOUND, source.upper_bound());
            if let Some(source) = exemplars.and_then(|exemplars| exemplars[idx]) {
                encode_exemplar(exemplar_buf, label_value, source)?;
                wire::message(item, tag::bucket::EXEMPLAR, exemplar_buf);
            }
            wire::message(value, tag::histogram::BUCKET, item);
        }
        if let Some(created) = created {
            wire::timestamp(value, tag::histogram::CREATED_TIMESTAMP, created);
        }
        self.emit(tag::metric::HISTOGRAM, timestamp);
        Ok(())
    }
}

fn write_metric(
    family: &mut Vec<u8>,
    labels: &[u8],
    timestamp: Option<i64>,
    tag: u32,
    value_len: usize,
    encode: impl FnOnce(&mut Vec<u8>),
) {
    let timestamp_len =
        timestamp.map_or(0, |value| wire::int64_len(tag::metric::TIMESTAMP_MS, value));
    let metric_len = labels.len() + wire::message_len(tag, value_len) + timestamp_len;
    family.reserve(wire::message_len(tag::family::METRIC, metric_len));
    wire::message_header(family, tag::family::METRIC, metric_len);
    family.extend_from_slice(labels);
    wire::message_header(family, tag, value_len);
    encode(family);
    if let Some(timestamp) = timestamp {
        wire::int64(family, tag::metric::TIMESTAMP_MS, timestamp);
    }
}

impl encoder::MetricEncoder for MetricEncoder<'_> {
    fn encode_unknown(&mut self, value: UnknownValue, timestamp: Option<Duration>) -> Result<()> {
        self.scalar(tag::metric::UNTYPED, value.as_f64(), timestamp);
        Ok(())
    }

    fn encode_gauge(&mut self, value: GaugeValue, timestamp: Option<Duration>) -> Result<()> {
        self.scalar(tag::metric::GAUGE, value.as_f64(), timestamp);
        Ok(())
    }

    fn encode_counter(
        &mut self,
        total: CounterValue,
        exemplar: Option<MetricExemplar<'_>>,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let total = total.as_f64();
        if exemplar.is_none() && created.is_none() {
            self.scalar(tag::metric::COUNTER, total, timestamp);
            return Ok(());
        }
        let Scratch { value, exemplar: exemplar_buf, label_value, .. } = &mut self.scratch;
        value.clear();
        wire::double(value, tag::counter::VALUE, total);
        if let Some(exemplar) = exemplar {
            encode_exemplar(exemplar_buf, label_value, exemplar)?;
            wire::message(value, tag::counter::EXEMPLAR, exemplar_buf);
        }
        if let Some(created) = created {
            wire::timestamp(value, tag::counter::CREATED_TIMESTAMP, created);
        }
        self.emit(tag::metric::COUNTER, timestamp);
        Ok(())
    }

    fn encode_stateset(
        &mut self,
        states: &[(&str, bool)],
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let label_name = self.state_label_name;
        for &(state, enabled) in states {
            self.with_extra_label(label_name, state, |encoder| {
                encoder.scalar(tag::metric::GAUGE, if enabled { 1.0 } else { 0.0 }, timestamp);
            });
        }
        Ok(())
    }

    fn encode_info(
        &mut self,
        label_set: &dyn EncodeLabelSet,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        self.with_extra_labels(label_set, |encoder| {
            encoder.scalar(tag::metric::GAUGE, 1.0, timestamp);
            Ok(())
        })
    }

    fn encode_histogram(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<MetricExemplar<'_>>]>,
        count: u64,
        sum: f64,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        if let Some(exemplars) = exemplars
            && buckets.len() != exemplars.len()
        {
            return Err(Error::invalid("buckets and exemplars count mismatch")
                .with_context("buckets", buckets.len())
                .with_context("exemplars", exemplars.len()));
        }
        if exemplars.is_none() && created.is_none() {
            self.encode_histogram_direct(buckets, count, sum, timestamp);
            return Ok(());
        }
        self.encode_histogram_buffered(buckets, exemplars, count, sum, created, timestamp)
    }

    fn encode_gauge_histogram(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<MetricExemplar<'_>>]>,
        count: u64,
        sum: f64,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        self.encode_histogram(buckets, exemplars, count, sum, None, timestamp)
    }

    fn encode_summary(
        &mut self,
        quantiles: &[Quantile],
        count: u64,
        sum: f64,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let Scratch { value, item, .. } = &mut self.scratch;
        value.clear();
        wire::uint64(value, tag::summary::SAMPLE_COUNT, count);
        wire::double(value, tag::summary::SAMPLE_SUM, sum);
        for quantile in quantiles {
            item.clear();
            wire::double(item, tag::quantile::QUANTILE, quantile.quantile());
            wire::double(item, tag::quantile::VALUE, quantile.value());
            wire::message(value, tag::summary::QUANTILE, item);
        }
        if let Some(created) = created {
            wire::timestamp(value, tag::summary::CREATED_TIMESTAMP, created);
        }
        self.emit(tag::metric::SUMMARY, timestamp);
        Ok(())
    }

    fn encode(&mut self, label_set: &dyn EncodeLabelSet, metric: &dyn EncodeMetric) -> Result<()> {
        self.with_extra_labels(label_set, |encoder| metric.encode(encoder))
    }
}

#[inline]
fn timestamp_millis(duration: Duration) -> i64 {
    let millis = duration.as_millis();
    if millis > i64::MAX as u128 { i64::MAX } else { millis as i64 }
}

fn encode_exemplar(
    bytes: &mut Vec<u8>,
    label_value: &mut String,
    exemplar: MetricExemplar<'_>,
) -> Result<()> {
    bytes.clear();
    let mut encoder = LabelSetEncoder::new(bytes, tag::exemplar::LABEL, label_value);
    exemplar.labels().encode(&mut encoder)?;
    wire::double(bytes, tag::exemplar::VALUE, exemplar.value());
    if let Some(timestamp) = exemplar.timestamp() {
        wire::timestamp(bytes, tag::exemplar::TIMESTAMP, timestamp);
    }
    Ok(())
}

fn append_label(bytes: &mut Vec<u8>, field_tag: u32, name: &str, value: &str) {
    let len = wire::message_len(tag::label_pair::NAME, name.len())
        + wire::message_len(tag::label_pair::VALUE, value.len());
    bytes.reserve(wire::message_len(field_tag, len));
    wire::message_header(bytes, field_tag, len);
    wire::string(bytes, tag::label_pair::NAME, name);
    wire::string(bytes, tag::label_pair::VALUE, value);
}

struct LabelSetEncoder<'a> {
    bytes: &'a mut Vec<u8>,
    field_tag: u32,
    value_buf: &'a mut String,
}

impl<'a> LabelSetEncoder<'a> {
    fn new(bytes: &'a mut Vec<u8>, field_tag: u32, value_buf: &'a mut String) -> Self {
        Self { bytes, field_tag, value_buf }
    }
}

impl encoder::LabelSetEncoder for LabelSetEncoder<'_> {
    fn encode(&mut self, name: &str, value: &dyn EncodeLabelValue) -> Result<()> {
        if value.skip_encoding() {
            return Ok(());
        }
        self.value_buf.clear();
        value.encode(&mut LabelValueEncoder { buf: self.value_buf })?;
        append_label(self.bytes, self.field_tag, name, self.value_buf);
        Ok(())
    }
}

macro_rules! encode_integer_value_impls {
    ($($integer:ty),*) => (
        paste::paste! { $(
            #[inline]
            fn [<encode_ $integer>](&mut self, value: $integer) -> Result<()> {
                self.buf.push_str(itoa::Buffer::new().format(value));
                Ok(())
            }
        )* }
    )
}

macro_rules! encode_float_value_impls {
    ($($float:ty),*) => (
        paste::paste! { $(
            #[inline]
            fn [<encode_ $float>](&mut self, value: $float) -> Result<()> {
                self.buf.push_str(zmij::Buffer::new().format(value));
                Ok(())
            }
        )* }
    )
}

struct LabelValueEncoder<'a> {
    buf: &'a mut String,
}

impl encoder::LabelValueEncoder for LabelValueEncoder<'_> {
    #[inline]
    fn encode_str(&mut self, value: &str) -> Result<()> {
        self.buf.push_str(value);
        Ok(())
    }

    #[inline]
    fn encode_bool(&mut self, value: bool) -> Result<()> {
        self.buf.push_str(if value { "true" } else { "false" });
        Ok(())
    }

    encode_integer_value_impls! {
        i64, i128, u64, u128
    }

    encode_float_value_impls! {
        f32, f64
    }
}
