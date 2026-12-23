use std::{borrow::Cow, fmt, time::Duration};

use super::{
    collision,
    config::{NamePolicy, ProfileConfig},
    names::{
        counter_created_base_name, escape_label_name, escape_metric_name, needs_metric_name_quoting,
    },
    write,
};
use crate::{
    encoder::{
        self, CounterValue, EncodeLabelSet, EncodeLabelValue, EncodeMetric, Exemplar, GaugeValue,
        UnknownValue,
    },
    error::{Error, Result},
    raw::{
        MetricType, Unit,
        bucket::{BUCKET_LABEL, Bucket},
        quantile::{QUANTILE_LABEL, Quantile},
    },
    registry::{NameRule, RegisteredMetric, Registry},
};

pub(super) fn encode(
    writer: &mut impl fmt::Write,
    registry: &Registry,
    config: ProfileConfig,
) -> Result<()> {
    Encoder::new(writer, config).encode_registry(registry)
}

#[derive(Default)]
struct Scratch {
    /// Pre-encoded active labels (`const_labels` + `family_labels`) without enclosing `{}`.
    labels: String,
    /// Pre-built line prefix for multi-sample loops (`{name}{suffix}{{{labels},{extra}="`).
    prefix: String,
    /// Active escaped-name collision tracker for metric labels (UTF-8 + lossy escaping only).
    label_collisions: collision::LabelTracker,
    /// Reusable escaped-name collision tracker for exemplar labels (lossy escaping only).
    exemplar_collisions: collision::LabelTracker,
}

struct Encoder<'a, W> {
    writer: &'a mut W,
    scratch: Scratch,
    config: ProfileConfig,
}

impl<'a, W> Encoder<'a, W>
where
    W: fmt::Write,
{
    fn new(writer: &'a mut W, config: ProfileConfig) -> Self {
        Self { writer, scratch: Scratch::default(), config }
    }

    fn encode_registry(&mut self, registry: &Registry) -> Result<()> {
        let check_lossy_utf8 =
            registry.name_rule() == NameRule::Utf8 && self.config.name_policy.is_lossy();
        if check_lossy_utf8 {
            collision::check_family_names(registry, self.config)?;
        }

        // Exemplar labels are user-provided and self-contained after `#`, so lossy escaping
        // validates collisions inside each exemplar regardless of registry name rule.
        let check_exemplar_collisions = self.config.name_policy.is_lossy();

        for (family_name, entry) in &registry.metrics {
            self.encode_family(
                family_name.as_ref(),
                entry,
                check_lossy_utf8,
                check_exemplar_collisions,
            )?;
        }

        if self.config.emit_eof {
            self.writer.write_str("# EOF\n")?;
        }

        Ok(())
    }

    fn encode_family(
        &mut self,
        canonical_metric_name: &str,
        entry: &RegisteredMetric,
        check_label_collisions: bool,
        check_exemplar_collisions: bool,
    ) -> Result<()> {
        let metric = entry.metric.as_ref();
        if metric.is_empty() {
            return Ok(());
        }

        let metadata = &entry.metadata;
        let metric_name = escape_metric_name(canonical_metric_name, self.config.name_policy)?;
        let quote_metric_name =
            needs_metric_name_quoting(metric_name.as_ref(), self.config.name_policy);
        let ty = metric_type_name(metadata.metric_type(), self.config.prometheus_type_compat)?;

        // Pre-encode const_labels once for the whole family into `scratch.labels`.
        self.scratch.labels.clear();
        if check_label_collisions {
            self.scratch.label_collisions.clear();
        }
        if !entry.const_labels.is_empty() {
            let collisions = check_label_collisions.then_some(&mut self.scratch.label_collisions);
            let mut encoder = LabelSetEncoder::new(
                &mut self.scratch.labels,
                false,
                self.config.name_policy,
                collisions,
            );
            entry.const_labels.as_ref().encode(&mut encoder)?;
        }

        self.encode_type(metric_name.as_ref(), quote_metric_name, ty)?;
        self.encode_help(metric_name.as_ref(), quote_metric_name, metadata.help())?;
        self.encode_unit(metric_name.as_ref(), quote_metric_name, metadata.unit())?;

        metric.encode(&mut MetricEncoder {
            writer: self.writer,
            scratch: &mut self.scratch,
            metric_name: metric_name.as_ref(),
            canonical_metric_name,
            quote_metric_name,
            metric_type: metadata.metric_type(),
            config: self.config,
            check_label_collisions,
            check_exemplar_collisions,
        })
    }

    #[inline]
    fn encode_type(&mut self, metric_name: &str, quoted: bool, ty: &str) -> Result<()> {
        self.writer.write_str("# TYPE ")?;
        self.write_metric_name(metric_name, quoted)?;
        self.writer.write_str(" ")?;
        self.writer.write_str(ty)?;
        self.writer.write_str("\n")?;
        Ok(())
    }

    #[inline]
    fn encode_help(&mut self, metric_name: &str, quoted: bool, help: &str) -> Result<()> {
        self.writer.write_str("# HELP ")?;
        self.write_metric_name(metric_name, quoted)?;
        self.writer.write_str(" ")?;
        write::escaped_help(self.writer, help)?;
        self.writer.write_str("\n")?;
        Ok(())
    }

    #[inline]
    fn encode_unit(&mut self, metric_name: &str, quoted: bool, unit: Option<&Unit>) -> Result<()> {
        if self.config.emit_unit
            && let Some(unit) = unit
        {
            self.writer.write_str("# UNIT ")?;
            self.write_metric_name(metric_name, quoted)?;
            self.writer.write_str(" ")?;
            self.writer.write_str(unit.as_str())?;
            self.writer.write_str("\n")?;
        }
        Ok(())
    }

    #[inline]
    fn write_metric_name(&mut self, metric_name: &str, quoted: bool) -> Result<()> {
        if quoted {
            self.writer.write_str("\"")?;
            write::escaped_quoted(self.writer, metric_name)?;
            self.writer.write_str("\"")?;
        } else {
            self.writer.write_str(metric_name)?;
        }
        Ok(())
    }
}

fn metric_type_name(metric_type: MetricType, prometheus_type_compat: bool) -> Result<&'static str> {
    if !prometheus_type_compat {
        return Ok(metric_type.as_str());
    }

    match metric_type {
        MetricType::Unknown => Ok("untyped"),
        MetricType::Counter => Ok("counter"),
        MetricType::Gauge => Ok("gauge"),
        MetricType::Histogram => Ok("histogram"),
        MetricType::Summary => Ok("summary"),
        MetricType::StateSet => {
            Err(Error::unsupported("stateset is unsupported in Prometheus text profile"))
        },
        MetricType::Info => {
            Err(Error::unsupported("info is unsupported in Prometheus text profile"))
        },
        MetricType::GaugeHistogram => {
            Err(Error::unsupported("gaugehistogram is unsupported in Prometheus text profile"))
        },
    }
}

struct MetricEncoder<'a, W> {
    writer: &'a mut W,
    scratch: &'a mut Scratch,

    // Escaped [namespace_]name[_unit] used for rendering samples.
    metric_name: &'a str,
    // Canonical [namespace_]name[_unit] before profile escaping.
    canonical_metric_name: &'a str,
    // Whether the metric name must be quoted inside `{...}` under `allow-utf-8`.
    quote_metric_name: bool,
    metric_type: MetricType,

    config: ProfileConfig,
    check_label_collisions: bool,
    check_exemplar_collisions: bool,
}

impl<W> MetricEncoder<'_, W>
where
    W: fmt::Write,
{
    /// Writes `<name><suffix>[{<labels>}] ` or `{"<name><suffix>"[,<labels>]} ` for a single
    /// sample line.
    #[inline]
    fn write_sample_head(&mut self, name: &str, suffix: &str) -> Result<()> {
        if self.quote_metric_name {
            self.writer.write_str("{\"")?;
            write::escaped_quoted(self.writer, name)?;
            self.writer.write_str(suffix)?;
            self.writer.write_str("\"")?;
            if !self.scratch.labels.is_empty() {
                self.writer.write_str(",")?;
                self.writer.write_str(&self.scratch.labels)?;
            }
            self.writer.write_str("} ")?;
        } else {
            self.writer.write_str(name)?;
            self.writer.write_str(suffix)?;
            if self.scratch.labels.is_empty() {
                self.writer.write_str(" ")?;
            } else {
                self.writer.write_str("{")?;
                self.writer.write_str(&self.scratch.labels)?;
                self.writer.write_str("} ")?;
            }
        }
        Ok(())
    }

    /// Writes a complete single sample line: `<name><suffix>[{<labels>}] <value>[ <timestamp>]\n`.
    #[inline]
    fn write_sample(
        &mut self,
        name: &str,
        suffix: &str,
        timestamp: Option<Duration>,
        write_value: impl FnOnce(&mut W) -> Result<()>,
    ) -> Result<()> {
        self.write_sample_head(name, suffix)?;
        write_value(self.writer)?;
        self.write_timestamp(timestamp)?;
        self.writer.write_str("\n")?;
        Ok(())
    }

    #[inline]
    fn write_timestamp(&mut self, timestamp: Option<Duration>) -> Result<()> {
        if let Some(timestamp) = timestamp {
            self.writer.write_str(" ")?;
            write::timestamp(self.writer, timestamp, self.config.timestamp_format)?;
        }
        Ok(())
    }

    /// Appends `label_set` onto `self.scratch.labels` for the duration of `f`,
    /// rolling back both the encoded labels buffer and collision tracker on exit.
    fn with_extra_labels<R>(
        &mut self,
        label_set: &dyn EncodeLabelSet,
        f: impl FnOnce(&mut Self) -> Result<R>,
    ) -> Result<R> {
        let base_len = self.scratch.labels.len();
        let checkpoint =
            self.check_label_collisions.then(|| self.scratch.label_collisions.checkpoint());

        let collisions = self.check_label_collisions.then_some(&mut self.scratch.label_collisions);
        let mut encoder = LabelSetEncoder::new(
            &mut self.scratch.labels,
            base_len > 0,
            self.config.name_policy,
            collisions,
        );
        let result = label_set.encode(&mut encoder).and_then(|()| f(self));

        self.scratch.labels.truncate(base_len);
        if let Some(cp) = checkpoint {
            self.scratch.label_collisions.rollback(cp);
        }
        result
    }

    /// Escapes a single additional label name and checks for collisions against active labels.
    fn prepare_additional_label_name<'n>(
        &self,
        canonical_label_name: &'n str,
    ) -> Result<Cow<'n, str>> {
        let escaped_label_name = escape_label_name(canonical_label_name, self.config.name_policy)?;
        if self.check_label_collisions
            && let Some(existing_name) =
                self.scratch.label_collisions.find(escaped_label_name.as_ref())
        {
            return Err(Error::duplicated("label names collide after escaping")
                .with_context("escaped_label", escaped_label_name.as_ref())
                .with_context("existing_label", existing_name)
                .with_context("conflicting_label", canonical_label_name));
        }
        Ok(escaped_label_name)
    }

    /// Pre-builds `{metric_name}{suffix}{{{labels},{extra}="` (or
    /// `{"{metric_name}{suffix}",{labels},{extra}="`) into `self.scratch.prefix` so multi-sample
    /// loops (buckets, quantiles, states) emit the invariant prefix in one write.
    fn prepare_series_prefix(&mut self, suffix: &str, escaped_label_name: &str) {
        self.scratch.prefix.clear();
        if self.quote_metric_name {
            self.scratch.prefix.push_str("{\"");
            write::escaped_quoted(&mut self.scratch.prefix, self.metric_name)
                .expect("writing quoted metric name into String cannot fail");
            self.scratch.prefix.push_str(suffix);
            self.scratch.prefix.push_str("\",");
        } else {
            self.scratch.prefix.push_str(self.metric_name);
            self.scratch.prefix.push_str(suffix);
            self.scratch.prefix.push('{');
        }
        if !self.scratch.labels.is_empty() {
            self.scratch.prefix.push_str(&self.scratch.labels);
            self.scratch.prefix.push(',');
        }
        self.scratch.prefix.push_str(escaped_label_name);
        self.scratch.prefix.push_str("=\"");
    }

    fn encode_buckets(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<Exemplar<'_>>]>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        if let Some(exemplars) = exemplars
            && buckets.len() != exemplars.len()
        {
            return Err(Error::invalid("buckets and exemplars count mismatch")
                .with_context("buckets", buckets.len())
                .with_context("exemplars", exemplars.len()));
        }

        // prefix `{metric_name}{suffix}{{{labels},le="` (or quoted UTF-8 form)
        let escaped_bucket_label_name = self.prepare_additional_label_name(BUCKET_LABEL)?;
        self.prepare_series_prefix("_bucket", escaped_bucket_label_name.as_ref());

        let mut int_buf = itoa::Buffer::new();
        let mut cumulative_count = 0_u64;
        for (idx, bucket) in buckets.iter().enumerate() {
            cumulative_count = cumulative_count.saturating_add(bucket.count());

            self.writer.write_str(&self.scratch.prefix)?;
            write::f64(self.writer, bucket.upper_bound())?;
            self.writer.write_str("\"} ")?;

            self.writer.write_str(int_buf.format(cumulative_count))?;

            self.write_timestamp(timestamp)?;

            if self.config.emit_exemplars
                && let Some(exemplars) = exemplars
                && let Some(exemplar) = exemplars[idx]
            {
                self.encode_exemplar(exemplar)?;
            }
            self.writer.write_str("\n")?;
        }
        Ok(())
    }

    fn encode_exemplar(&mut self, exemplar: Exemplar<'_>) -> Result<()> {
        // # { labels } value [timestamp]
        self.writer.write_str(" # {")?;

        if self.check_exemplar_collisions {
            self.scratch.exemplar_collisions.clear();
        }

        let collisions =
            self.check_exemplar_collisions.then_some(&mut self.scratch.exemplar_collisions);
        let mut encoder =
            LabelSetEncoder::new(self.writer, false, self.config.name_policy, collisions);
        exemplar.labels().encode(&mut encoder)?;

        self.writer.write_str("} ")?;

        write::f64(self.writer, exemplar.value())?;

        self.write_timestamp(exemplar.timestamp())
    }

    fn encode_created(&mut self, created: Duration, timestamp: Option<Duration>) -> Result<()> {
        let base_name = if self.metric_type == MetricType::Counter {
            counter_created_base_name(
                self.canonical_metric_name,
                self.metric_name,
                self.config.name_policy,
            )?
        } else {
            Cow::Borrowed(self.metric_name)
        };

        let format = self.config.timestamp_format;
        self.write_sample(base_name.as_ref(), "_created", timestamp, |writer| {
            write::timestamp(writer, created, format)
        })
    }
}

impl<W> encoder::MetricEncoder for MetricEncoder<'_, W>
where
    W: fmt::Write,
{
    fn encode_unknown(&mut self, value: UnknownValue, timestamp: Option<Duration>) -> Result<()> {
        self.write_sample(self.metric_name, "", timestamp, |writer| match value {
            UnknownValue::I64(v) => write::i64(writer, v),
            UnknownValue::U64(v) => write::u64(writer, v),
            UnknownValue::F32(v) => write::f32(writer, v),
            UnknownValue::F64(v) => write::f64(writer, v),
        })
    }

    fn encode_gauge(&mut self, value: GaugeValue, timestamp: Option<Duration>) -> Result<()> {
        self.write_sample(self.metric_name, "", timestamp, |writer| match value {
            GaugeValue::I64(v) => write::i64(writer, v),
            GaugeValue::U64(v) => write::u64(writer, v),
            GaugeValue::F32(v) => write::f32(writer, v),
            GaugeValue::F64(v) => write::f64(writer, v),
        })
    }

    fn encode_counter(
        &mut self,
        total: CounterValue,
        exemplar: Option<Exemplar<'_>>,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let suffix = if self.config.append_counter_total_suffix
            && !self.canonical_metric_name.ends_with("_total")
        {
            "_total"
        } else {
            ""
        };

        self.write_sample_head(self.metric_name, suffix)?;

        match total {
            CounterValue::U64(v) => write::u64(self.writer, v)?,
            CounterValue::F32(v) => write::f32(self.writer, v)?,
            CounterValue::F64(v) => write::f64(self.writer, v)?,
        }

        self.write_timestamp(timestamp)?;

        if self.config.emit_exemplars
            && let Some(exemplar) = exemplar
        {
            self.encode_exemplar(exemplar)?;
        }
        self.writer.write_str("\n")?;

        if self.config.emit_created_series
            && let Some(created) = created
        {
            self.encode_created(created, timestamp)?;
        }

        Ok(())
    }

    fn encode_stateset(
        &mut self,
        states: &[(&str, bool)],
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let escaped_state_label = self.prepare_additional_label_name(self.canonical_metric_name)?;
        self.prepare_series_prefix("", escaped_state_label.as_ref());

        for &(state, enabled) in states {
            self.writer.write_str(&self.scratch.prefix)?;
            write::escaped_quoted(self.writer, state)?;
            self.writer.write_str(if enabled { "\"} 1" } else { "\"} 0" })?;
            self.write_timestamp(timestamp)?;
            self.writer.write_str("\n")?;
        }
        Ok(())
    }

    fn encode_info(
        &mut self,
        label_set: &dyn EncodeLabelSet,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        self.with_extra_labels(label_set, |encoder| {
            encoder.write_sample(encoder.metric_name, "_info", timestamp, |writer| {
                writer.write_str("1")?;
                Ok(())
            })
        })
    }

    fn encode_histogram(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<Exemplar<'_>>]>,
        count: u64,
        sum: f64,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        // encode `*_bucket` metrics
        self.encode_buckets(buckets, exemplars, timestamp)?;
        // encode `*_count` metric
        self.write_sample(self.metric_name, "_count", timestamp, |w| write::u64(w, count))?;
        // encode `*_sum` metric
        self.write_sample(self.metric_name, "_sum", timestamp, |w| write::f64(w, sum))?;

        if self.config.emit_created_series
            && let Some(created) = created
        {
            self.encode_created(created, timestamp)?;
        }

        Ok(())
    }

    fn encode_gauge_histogram(
        &mut self,
        buckets: &[Bucket],
        exemplars: Option<&[Option<Exemplar<'_>>]>,
        count: u64,
        sum: f64,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        // encode `*_bucket` metrics
        self.encode_buckets(buckets, exemplars, timestamp)?;
        // encode `*_gcount` metric
        self.write_sample(self.metric_name, "_gcount", timestamp, |w| write::u64(w, count))?;
        // encode `*_gsum` metric
        self.write_sample(self.metric_name, "_gsum", timestamp, |w| write::f64(w, sum))
    }

    fn encode_summary(
        &mut self,
        quantiles: &[Quantile],
        count: u64,
        sum: f64,
        created: Option<Duration>,
        timestamp: Option<Duration>,
    ) -> Result<()> {
        let escaped_quantile_label = self.prepare_additional_label_name(QUANTILE_LABEL)?;
        self.prepare_series_prefix("", escaped_quantile_label.as_ref());

        // encode quantile metrics
        for quantile in quantiles {
            self.writer.write_str(&self.scratch.prefix)?;
            write::f64(self.writer, quantile.quantile())?;
            self.writer.write_str("\"} ")?;
            write::f64(self.writer, quantile.value())?;
            self.write_timestamp(timestamp)?;
            self.writer.write_str("\n")?;
        }

        // encode `*_count` metric
        self.write_sample(self.metric_name, "_count", timestamp, |w| write::u64(w, count))?;
        // encode `*_sum` metric
        self.write_sample(self.metric_name, "_sum", timestamp, |w| write::f64(w, sum))?;

        if self.config.emit_created_series
            && let Some(created) = created
        {
            self.encode_created(created, timestamp)?;
        }

        Ok(())
    }

    fn encode(&mut self, label_set: &dyn EncodeLabelSet, metric: &dyn EncodeMetric) -> Result<()> {
        self.with_extra_labels(label_set, |encoder| metric.encode(encoder))
    }
}

struct LabelSetEncoder<'a, 'b, W> {
    writer: &'a mut W,
    wrote_any: bool,

    name_policy: NamePolicy,
    collision_seen: Option<&'b mut collision::LabelTracker>,
}

impl<'a, 'b, W> LabelSetEncoder<'a, 'b, W> {
    #[inline]
    fn new(
        writer: &'a mut W,
        wrote_any: bool,
        name_policy: NamePolicy,
        collision_seen: Option<&'b mut collision::LabelTracker>,
    ) -> Self {
        Self { writer, wrote_any, name_policy, collision_seen }
    }
}

impl<W> encoder::LabelSetEncoder for LabelSetEncoder<'_, '_, W>
where
    W: fmt::Write,
{
    fn encode(&mut self, name: &str, value: &dyn EncodeLabelValue) -> Result<()> {
        if value.skip_encoding() {
            return Ok(());
        }

        let escaped_name = escape_label_name(name, self.name_policy)?;
        if let Some(seen) = self.collision_seen.as_deref_mut() {
            seen.insert(escaped_name.as_ref(), name)?;
        }

        if self.wrote_any {
            self.writer.write_str(",")?;
        } else {
            self.wrote_any = true;
        }

        self.writer.write_str(escaped_name.as_ref())?;
        self.writer.write_str("=\"")?;
        value.encode(&mut LabelValueEncoder { writer: self.writer })?;
        self.writer.write_str("\"")?;
        Ok(())
    }
}

macro_rules! encode_integer_value_impls {
    ($($integer:ty),*) => (
        paste::paste! { $(
            #[inline]
            fn [<encode_ $integer>](&mut self, value: $integer) -> Result<()> {
                self.writer.write_str(itoa::Buffer::new().format(value))?;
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
                write::$float(self.writer, value)
            }
        )* }
    )
}

struct LabelValueEncoder<'a, W> {
    writer: &'a mut W,
}

impl<W> encoder::LabelValueEncoder for LabelValueEncoder<'_, W>
where
    W: fmt::Write,
{
    #[inline]
    fn encode_str(&mut self, value: &str) -> Result<()> {
        write::escaped_quoted(self.writer, value)
    }

    #[inline]
    fn encode_bool(&mut self, value: bool) -> Result<()> {
        self.writer.write_str(if value { "true" } else { "false" })?;
        Ok(())
    }

    encode_integer_value_impls! {
        i64, i128, u64, u128
    }

    encode_float_value_impls! {
        f32, f64
    }
}
