use std::{
    env,
    io::{self, Write},
    process,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use fastmetrics::{
    derive::{EncodeLabelValue, FixedCardinality, LabelSet, StateSetValue},
    encoder::{
        Bucket, EncodeLabelSet, EncodeMetric, Exemplar, LabelSetEncoder, MetricEncoder, Quantile,
    },
    error::Result,
    format::{
        protobuf::{self, ProtobufProfile},
        text::{self, EscapingScheme, TextProfile},
    },
    metrics::{
        Counter, FixedFamily, Gauge, GaugeHistogram, Histogram, Info, LazyGroup, StateSet, Unknown,
        histogram::linear_buckets,
    },
    registry::{LabelSetSchema, MetricLabelSet, MetricType, NameRule, Registry, TypedMetric, Unit},
};

#[derive(Clone, Copy, EncodeLabelValue, FixedCardinality)]
enum HttpMethod {
    Get,
    Post,
}

#[derive(Clone, Copy, LabelSet, FixedCardinality)]
struct HttpLabels {
    method: HttpMethod,
    error: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, StateSetValue)]
enum ServiceState {
    Starting,
    Ready,
    Draining,
}

struct TraceLabels {
    trace_id: &'static str,
}

impl EncodeLabelSet for TraceLabels {
    fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
        encoder.encode("trace_id", &self.trace_id)
    }
}

struct ExemplarCounter {
    total: u64,
    created: Duration,
    exemplar_value: f64,
    exemplar_ts: Duration,
}

impl TypedMetric for ExemplarCounter {
    const TYPE: MetricType = MetricType::Counter;
}

impl MetricLabelSet for ExemplarCounter {
    type LabelSet = ();
}

impl EncodeMetric for ExemplarCounter {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let trace = TraceLabels { trace_id: "abc123" };
        let exemplar = Exemplar::new(&trace, self.exemplar_value, Some(self.exemplar_ts));
        encoder.encode_counter(self.total.into(), Some(exemplar), Some(self.created), None)
    }
}

struct ExemplarHistogram {
    created: Duration,
}

impl TypedMetric for ExemplarHistogram {
    const TYPE: MetricType = MetricType::Histogram;
}

impl MetricLabelSet for ExemplarHistogram {
    type LabelSet = ();
}

impl EncodeMetric for ExemplarHistogram {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let trace = TraceLabels { trace_id: "hist42" };
        // Bucket counts are per-bucket (non-cumulative); encoders accumulate them to 1, 3, 4.
        let buckets = [Bucket::new(0.1, 1), Bucket::new(1.0, 2), Bucket::new(f64::INFINITY, 1)];
        let exemplars = [
            Some(Exemplar::new(&trace, 0.05, Some(Duration::from_millis(1_700_000_001_500)))),
            None,
            None,
        ];
        encoder.encode_histogram(&buckets, Some(&exemplars), 4, 2.5, Some(self.created), None)
    }
}

struct CustomSummary {
    created: Duration,
}

impl TypedMetric for CustomSummary {
    const TYPE: MetricType = MetricType::Summary;
}

impl MetricLabelSet for CustomSummary {
    type LabelSet = ();
}

impl EncodeMetric for CustomSummary {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let quantiles =
            [Quantile::new(0.5, 0.25), Quantile::new(0.9, 0.75), Quantile::new(0.99, 1.5)];
        encoder.encode_summary(&quantiles, 10, 4.5, Some(self.created), None)
    }
}

struct EscapedLabels {
    note: &'static str,
    empty: &'static str,
    missing: Option<&'static str>,
}

impl LabelSetSchema for EscapedLabels {
    fn for_each_name(f: &mut dyn FnMut(&str)) {
        f("note");
        f("empty");
        f("missing");
    }
}

impl EncodeLabelSet for EscapedLabels {
    fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
        encoder.encode("note", &self.note)?;
        encoder.encode("empty", &self.empty)?;
        encoder.encode("missing", &self.missing)?;
        Ok(())
    }
}

struct EscapedLabelMetric {
    value: i64,
}

impl TypedMetric for EscapedLabelMetric {
    const TYPE: MetricType = MetricType::Gauge;
}

impl MetricLabelSet for EscapedLabelMetric {
    type LabelSet = EscapedLabels;
}

impl EncodeMetric for EscapedLabelMetric {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let labels = EscapedLabels { note: "line1\n\"quoted\"\\slash", empty: "", missing: None };
        let gauge = Gauge::<i64>::new(self.value);
        encoder.encode_with_labels(&gauge, &labels)
    }
}

struct Utf8Labels {
    service: &'static str,
    region: &'static str,
}

impl LabelSetSchema for Utf8Labels {
    fn for_each_name(f: &mut dyn FnMut(&str)) {
        f("service.name");
        f("region.区域");
    }
}

impl EncodeLabelSet for Utf8Labels {
    fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
        encoder.encode("service.name", &self.service)?;
        encoder.encode("region.区域", &self.region)?;
        Ok(())
    }
}

struct Utf8GaugeMetric {
    value: f64,
}

impl TypedMetric for Utf8GaugeMetric {
    const TYPE: MetricType = MetricType::Gauge;
}

impl MetricLabelSet for Utf8GaugeMetric {
    type LabelSet = Utf8Labels;
}

impl EncodeMetric for Utf8GaugeMetric {
    fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
        let labels = Utf8Labels { service: "api.v1", region: "cn-east" };
        let gauge = Gauge::<f64>::new(self.value);
        encoder.encode_with_labels(&gauge, &labels)
    }
}

fn build_legacy_registry(include_openmetrics_only: bool) -> Registry {
    let mut registry = Registry::builder()
        .with_namespace("interop")
        .with_const_labels([("env", "test")])
        .build()
        .expect("valid registry");

    // FixedFamily counter (deterministic ordering)
    let http_requests = FixedFamily::<HttpLabels, Counter>::default();
    http_requests
        .get_or_new(&HttpLabels { method: HttpMethod::Get, error: None })
        .inc_by(5);
    http_requests
        .get_or_new(&HttpLabels { method: HttpMethod::Post, error: Some(true) })
        .inc_by(2);
    registry
        .register(
            "http_requests_total",
            "HTTP requests with \"quotes\", \\backslash\\ and\nnewline",
            http_requests,
        )
        .expect("register http_requests_total");

    // Counter with exemplar & created timestamp
    registry
        .register_with_unit(
            "jobs",
            "Processed jobs",
            Unit::Other("items".into()),
            ExemplarCounter {
                total: 42,
                created: Duration::from_secs(1_700_000_000),
                exemplar_value: 1.0,
                exemplar_ts: Duration::from_millis(1_700_000_001_250),
            },
        )
        .expect("register jobs");

    // Negative and float gauge inside subsystem
    registry
        .with_subsystem("mem", |mem| {
            let delta = Gauge::<f64>::new(-12.5);
            mem.register_with_unit("delta", "Memory delta", Unit::Bytes, delta)?;
            Ok(())
        })
        .expect("register mem_delta");

    // Gauge with escaped label values, empty value, and omitted None value
    registry
        .register("escaped_gauge", "Gauge with escaped labels", EscapedLabelMetric { value: 7 })
        .expect("register escaped_gauge");

    // Standard histogram
    let latency = Histogram::new(linear_buckets(0.5, 0.5, 2));
    latency.observe(0.25);
    latency.observe(0.75);
    latency.observe(2.0);
    registry
        .register_with_unit("request_duration", "Request duration", Unit::Seconds, latency)
        .expect("register request_duration");

    // Histogram with bucket exemplar & created timestamp
    registry
        .register_with_unit(
            "rpc_duration",
            "RPC duration",
            Unit::Seconds,
            ExemplarHistogram { created: Duration::from_secs(1_700_000_000) },
        )
        .expect("register rpc_duration");

    // Summary
    registry
        .register(
            "rpc_summary",
            "RPC latency summary",
            CustomSummary { created: Duration::from_secs(1_700_000_000) },
        )
        .expect("register rpc_summary");

    // Unknown / untyped
    registry
        .register("external_signal", "External untyped signal", Unknown::new(99_i64))
        .expect("register external_signal");

    // LazyGroup shared sampling
    let calls = Arc::new(AtomicU64::new(0));
    let group = LazyGroup::new({
        let calls = Arc::clone(&calls);
        move || {
            let n = calls.fetch_add(1, Ordering::Relaxed) + 1;
            (n * 10, n as f64 * 1.5)
        }
    });
    registry
        .register("lazy_calls", "Lazy group counter", group.counter(|s| s.0))
        .expect("register lazy_calls");
    registry
        .register("lazy_ratio", "Lazy group gauge", group.gauge(|s| s.1))
        .expect("register lazy_ratio");

    if include_openmetrics_only {
        // StateSet
        let state = StateSet::new(ServiceState::Ready);
        registry
            .register("service_state", "Current service state", state)
            .expect("register state");

        // Info
        let info = Info::new(vec![
            ("version", Some("0.8.0")),
            ("note", Some("a\"b\\c\nd")),
            ("empty", Some("")),
            ("omitted", None),
        ]);
        registry.register("build", "Build information", info).expect("register info");

        // GaugeHistogram
        let gh = GaugeHistogram::new(linear_buckets(0.0, 1.0, 2));
        gh.observe(-0.5);
        gh.observe(0.5);
        gh.observe(2.5);
        registry
            .register("queue_balance", "Queue balance histogram", gh)
            .expect("register queue_balance");
    }

    registry
}

fn build_utf8_registry() -> Registry {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("cluster.id", "prod-1")])
        .build()
        .expect("valid utf8 registry");

    registry
        .register(
            "http.request.latency",
            "HTTP latency in seconds",
            Utf8GaugeMetric { value: 1.25 },
        )
        .expect("register http.request.latency");

    let utf8_counter = Counter::<u64>::default();
    utf8_counter.inc_by(11);
    registry
        .register("指标.计数", "UTF-8 counter metric", utf8_counter)
        .expect("register utf8 counter");

    let space_gauge = Gauge::<i64>::new(3);
    registry
        .register("queue depth", "Metric with space in name", space_gauge)
        .expect("register queue depth");

    registry
}

fn resolve_case(case: &str) -> Option<(String, Vec<u8>)> {
    enum Fixture {
        PrometheusLegacy,
        OpenMetricsLegacy,
        Utf8,
        Protobuf,
    }

    enum Format {
        Text(TextProfile),
        Protobuf(ProtobufProfile),
    }

    let (fixture, format) = match case {
        "prometheus-0.0.4" => {
            (Fixture::PrometheusLegacy, Format::Text(TextProfile::PrometheusV0_0_4))
        },
        "prometheus-1.0.0-utf8" => (
            Fixture::PrometheusLegacy,
            Format::Text(TextProfile::PrometheusV1_0_0 {
                escaping_scheme: EscapingScheme::AllowUtf8,
            }),
        ),
        "openmetrics-0.0.1" => {
            (Fixture::OpenMetricsLegacy, Format::Text(TextProfile::OpenMetricsV0_0_1))
        },
        "openmetrics-1.0.0-utf8" => (
            Fixture::OpenMetricsLegacy,
            Format::Text(TextProfile::OpenMetricsV1_0_0 {
                escaping_scheme: EscapingScheme::AllowUtf8,
            }),
        ),
        "utf8-prometheus-1.0.0-utf8" => (
            Fixture::Utf8,
            Format::Text(TextProfile::PrometheusV1_0_0 {
                escaping_scheme: EscapingScheme::AllowUtf8,
            }),
        ),
        "utf8-prometheus-1.0.0-underscores" => (
            Fixture::Utf8,
            Format::Text(TextProfile::PrometheusV1_0_0 {
                escaping_scheme: EscapingScheme::Underscores,
            }),
        ),
        "utf8-prometheus-1.0.0-dots" => (
            Fixture::Utf8,
            Format::Text(TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots }),
        ),
        "utf8-prometheus-1.0.0-values" => (
            Fixture::Utf8,
            Format::Text(TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values }),
        ),
        "utf8-openmetrics-1.0.0-utf8" => (
            Fixture::Utf8,
            Format::Text(TextProfile::OpenMetricsV1_0_0 {
                escaping_scheme: EscapingScheme::AllowUtf8,
            }),
        ),
        "utf8-openmetrics-1.0.0-underscores" => (
            Fixture::Utf8,
            Format::Text(TextProfile::OpenMetricsV1_0_0 {
                escaping_scheme: EscapingScheme::Underscores,
            }),
        ),
        "utf8-openmetrics-1.0.0-dots" => (
            Fixture::Utf8,
            Format::Text(TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Dots }),
        ),
        "utf8-openmetrics-1.0.0-values" => (
            Fixture::Utf8,
            Format::Text(TextProfile::OpenMetricsV1_0_0 {
                escaping_scheme: EscapingScheme::Values,
            }),
        ),
        "protobuf" => (Fixture::Protobuf, Format::Protobuf(ProtobufProfile::Prometheus)),
        _ => return None,
    };

    let registry = match fixture {
        Fixture::PrometheusLegacy => build_legacy_registry(false),
        Fixture::OpenMetricsLegacy => build_legacy_registry(true),
        Fixture::Utf8 => build_utf8_registry(),
        Fixture::Protobuf => build_legacy_registry(true),
    };

    match format {
        Format::Text(profile) => {
            let mut out = String::new();
            text::encode(&mut out, &registry, profile).expect("text encoding must succeed");
            Some((profile.content_type().to_owned(), out.into_bytes()))
        },
        Format::Protobuf(profile) => {
            let mut out = Vec::new();
            protobuf::encode(&mut out, &registry, profile).expect("protobuf encoding must succeed");
            Some((profile.content_type().to_owned(), out))
        },
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (print_content_type, case) = match args.as_slice() {
        [case] => (false, case.as_str()),
        [flag, case] if flag == "content-type" => (true, case.as_str()),
        _ => {
            eprintln!("Usage: fastmetrics-interop [content-type] <case>");
            process::exit(2);
        },
    };

    let Some((content_type, payload)) = resolve_case(case) else {
        eprintln!("Unknown interop case: {case}");
        process::exit(2);
    };

    let mut stdout = io::stdout().lock();
    if print_content_type {
        stdout.write_all(content_type.as_bytes()).expect("write content-type");
    } else {
        stdout.write_all(&payload).expect("write payload");
    }
}
