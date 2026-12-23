use std::time::Duration;

use super::*;
use crate::{
    encoder::*,
    error::{ErrorKind, Result},
    metrics::{
        counter::Counter,
        family::Family,
        gauge::Gauge,
        gauge_histogram::GaugeHistogram,
        histogram::Histogram,
        info::Info,
        state_set::{StateSet, StateSetValue},
        unknown::Unknown,
    },
    raw::{LabelSetSchema, MetricLabelSet, MetricType, TypedMetric},
    registry::{NameRule, Registry, Unit},
};

#[test]
fn escape_help_and_label_values() {
    let mut registry = Registry::default();
    let info = Info::new(vec![("quote", "a\"b"), ("slash", "a\\b"), ("newline", "a\nb")]);

    registry
        .register("build", r#"Help with \"quote\", \\ slash and \n newline"#, info)
        .unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    )
    .unwrap();

    assert!(
        output.contains(r#"# HELP build Help with \"quote\", \\ slash and \n newline"#),
        "help line should keep canonical escaping: {output}"
    );
    assert!(output.contains(r#"quote="a\"b""#), "quote label should be escaped: {output}");
    assert!(output.contains(r#"slash="a\\b""#), "slash label should be escaped: {output}");
    assert!(output.contains(r#"newline="a\nb""#), "newline label should be escaped: {output}");
}

#[test]
fn prometheus_profile_maps_unknown_to_untyped() {
    let mut registry = Registry::default();
    registry.register("raw_value", "Raw value", Unknown::new(42_i64)).unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap();

    assert!(output.contains("# TYPE raw_value untyped"), "unknown should map to untyped: {output}");
    assert!(output.contains("raw_value 42"), "unknown sample missing: {output}");
}

#[test]
fn openmetrics_counter_does_not_double_total_suffix() {
    let mut registry = Registry::default();
    let counter = <Counter>::with_created(Duration::from_secs(1700000000));
    registry.register("request_total", "Total requests", counter.clone()).unwrap();
    counter.inc();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: Default::default() },
    )
    .unwrap();

    assert!(
        output.contains("request_total 1"),
        "counter sample should keep existing _total suffix: {output}"
    );
    assert!(
        !output.contains("request_total_total"),
        "counter sample should not duplicate _total suffix: {output}"
    );
    assert!(
        output.contains("request_created 1700000000"),
        "counter created sample should strip _total suffix: {output}"
    );
    assert!(
        !output.contains("request_total_created"),
        "counter created sample should not keep _total suffix: {output}"
    );
}

#[test]
fn openmetrics_counter_suffix_normalization_rejects_collisions() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    let request = <Counter>::default();
    let request_total = <Counter>::default();
    registry.register("request-a", "Total requests", request).unwrap();
    registry.register("request/a_total", "Total requests", request_total).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "metric sample names collide after escaping");
}

#[test]
fn openmetrics_counter_created_suffix_rejects_escaped_collisions() {
    for scheme in [EscapingScheme::Underscores, EscapingScheme::Dots] {
        let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
        let counter = <Counter>::with_created(Duration::from_secs(1700000000));
        let gauge = <Gauge>::default();
        registry.register("req_total", "Total requests", counter).unwrap();
        registry.register("req/created", "Conflicting gauge", gauge).unwrap();

        let mut output = String::new();
        let err = encode(
            &mut output,
            &registry,
            TextProfile::OpenMetricsV1_0_0 { escaping_scheme: scheme },
        )
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Duplicated);
        assert_eq!(err.message(), "metric sample names collide after escaping");
    }
}

#[test]
fn prometheus_profile_rejects_info() {
    let mut registry = Registry::default();

    let info = Info::new(vec![("version", "1.0.0")]);
    registry.register("release_version", "Build info", info).unwrap();

    let mut output = String::new();

    let err = encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);

    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: Default::default() },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);
}

#[test]
fn prometheus_profile_rejects_stateset() {
    let mut registry = Registry::default();

    #[derive(Copy, Clone, Debug, PartialEq)]
    enum TestState {
        Ready,
        Busy,
    }

    impl StateSetValue for TestState {
        fn variants() -> &'static [Self] {
            &[Self::Ready, Self::Busy]
        }

        fn as_str(&self) -> &str {
            match self {
                Self::Ready => "ready",
                Self::Busy => "busy",
            }
        }
    }

    let stateset = StateSet::new(TestState::Ready);
    registry.register("worker_state", "Worker state", stateset).unwrap();

    let mut output = String::new();
    let err = encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);

    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: Default::default() },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);
}

#[test]
fn prometheus_profile_rejects_gauge_histogram() {
    let mut registry = Registry::default();
    registry
        .register("temperature_distribution", "Temperature distribution", GaugeHistogram::default())
        .unwrap();

    let mut output = String::new();
    let err = encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);

    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: Default::default() },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);
}

#[test]
fn legacy_profiles_reject_utf8_metric_name() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();

    registry.register("指标", "UTF-8 metric name", Unknown::new(1_i64)).unwrap();

    let mut output = String::new();

    let err = encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Invalid);

    let err = encode(&mut output, &registry, TextProfile::OpenMetricsV0_0_1).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Invalid);
}

#[test]
fn v1_allow_utf8_quotes_utf8_metric_and_label_names() {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("标签", "值")])
        .build()
        .unwrap();

    registry.register("指标", "UTF-8 metric name", Unknown::new(1_i64)).unwrap();
    registry
        .register("legacy_metric", "Legacy metric name", Unknown::new(2_i64))
        .unwrap();

    for (profile, expected_type) in [
        (TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 }, "untyped"),
        (TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 }, "unknown"),
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();

        assert!(
            output.contains(&format!("# TYPE \"指标\" {expected_type}\n")),
            "UTF-8 TYPE must be quoted: {output}"
        );
        assert!(
            output.contains("# HELP \"指标\" UTF-8 metric name\n"),
            "UTF-8 HELP must be quoted: {output}"
        );
        assert!(
            output.contains("{\"指标\",\"标签\"=\"值\"} 1\n"),
            "UTF-8 metric name must be quoted inside braces: {output}"
        );
        assert!(
            output.contains("legacy_metric{\"标签\"=\"值\"} 2\n"),
            "legacy metric name must remain unquoted while UTF-8 label is quoted: {output}"
        );
    }
}

#[test]
fn v1_allow_utf8_quotes_no_label_and_suffixed_metrics() {
    #[derive(Copy, Clone, Debug, PartialEq)]
    enum AppState {
        Ready,
        Idle,
    }

    impl StateSetValue for AppState {
        fn variants() -> &'static [Self] {
            &[Self::Ready, Self::Idle]
        }

        fn as_str(&self) -> &str {
            match self {
                Self::Ready => "ready",
                Self::Idle => "idle",
            }
        }
    }

    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();

    registry.register("指标", "No labels", Unknown::new(1_i64)).unwrap();

    let counter = <Counter>::with_created(Duration::from_secs(1700000000));
    counter.inc();
    registry.register("http.requests", "Total requests", counter).unwrap();

    let counter_total = <Counter>::with_created(Duration::from_secs(1700000000));
    counter_total.inc();
    registry.register("rpc.calls_total", "Total RPC calls", counter_total).unwrap();

    let hist = Histogram::new([1.0]);
    hist.observe(0.5);
    registry
        .register_with_unit("http.duration", "Request duration", Unit::Seconds, hist)
        .unwrap();

    let states = StateSet::new(AppState::Ready);
    registry.register("app.state", "App state", states).unwrap();

    let info = Info::new(vec![("app.ver", "1.0")]);
    registry.register("app.build", "Build info", info).unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    )
    .unwrap();

    assert!(output.contains("{\"指标\"} 1\n"), "unexpected no-label UTF-8 sample:\n{output}");
    assert!(output.contains("# TYPE \"http.requests\" counter\n"), "unexpected output:\n{output}");
    assert!(output.contains("{\"http.requests_total\"} 1\n"), "unexpected output:\n{output}");
    assert!(
        output.contains("{\"http.requests_created\"} 1700000000\n"),
        "unexpected output:\n{output}"
    );
    assert!(output.contains("{\"rpc.calls_total\"} 1\n"), "unexpected output:\n{output}");
    assert!(
        output.contains("{\"rpc.calls_created\"} 1700000000\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("# UNIT \"http.duration_seconds\" seconds\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"http.duration_seconds_bucket\",le=\"1.0\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"http.duration_seconds_bucket\",le=\"+Inf\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"http.duration_seconds_count\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"http.duration_seconds_sum\"} 0.5\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"app.state\",\"app.state\"=\"ready\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains("{\"app.build_info\",\"app.ver\"=\"1.0\"} 1\n"),
        "unexpected output:\n{output}"
    );
}

#[test]
fn v1_underscores_escapes_utf8_metric_and_label_names() {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("b.温", "v")])
        .build()
        .unwrap();

    registry.register("a.温", "UTF-8 metric name", Unknown::new(1_i64)).unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap();

    assert!(
        output.contains("a__{b__=\"v\"} 1"),
        "underscores scheme must rewrite metric/label names: {output}"
    );
}

#[test]
fn v1_dots_and_values_escape_metric_names() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();

    registry.register("foo_bar.baz", "help", Unknown::new(1_i64)).unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap();
    assert!(output.contains("foo__bar_dot_baz 1"), "dots escaping mismatch: {output}");

    output.clear();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values },
    )
    .unwrap();
    assert!(output.contains("U__foo__bar_2E_baz 1"), "values escaping mismatch: {output}");
}

#[test]
fn v1_values_preserves_legacy_names_and_escapes_u_prefix() {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("method", "GET")])
        .build()
        .unwrap();

    let hist = Histogram::new([1.0]);
    hist.observe(0.5);
    registry.register("http_duration", "Duration", hist).unwrap();
    registry
        .register("U__prefixed", "Already prefixed", Unknown::new(7_i64))
        .unwrap();

    for profile in [
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values },
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Values },
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();

        assert!(
            output.contains("http_duration_bucket{method=\"GET\",le=\"1.0\"} 1\n"),
            "legacy metric and label names must not gain U__ prefix:\n{output}"
        );
        assert!(
            output.contains("U__U____prefixed{method=\"GET\"} 7\n"),
            "legacy names starting with U__ must be value-encoded for round-tripping:\n{output}"
        );
    }
}

#[test]
fn float_special_values_use_spec_spelling() {
    let mut registry = Registry::default();
    registry
        .register("g_pos_inf", "pos inf", Gauge::<f64>::new(f64::INFINITY))
        .unwrap();
    registry
        .register("g_neg_inf", "neg inf", Gauge::<f64>::new(f64::NEG_INFINITY))
        .unwrap();
    registry.register("g_nan", "nan", Gauge::<f64>::new(-f64::NAN)).unwrap();
    registry
        .register("g_pos_inf_f32", "pos inf f32", Gauge::<f32>::new(f32::INFINITY))
        .unwrap();
    registry
        .register("g_neg_inf_f32", "neg inf f32", Gauge::<f32>::new(f32::NEG_INFINITY))
        .unwrap();
    registry.register("g_nan_f32", "nan f32", Gauge::<f32>::new(f32::NAN)).unwrap();
    registry.register("u_inf", "unknown inf", Unknown::new(f64::INFINITY)).unwrap();

    for profile in [
        TextProfile::PrometheusV0_0_4,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();

        assert!(output.contains("g_pos_inf +Inf\n"), "expected +Inf:\n{output}");
        assert!(output.contains("g_neg_inf -Inf\n"), "expected -Inf:\n{output}");
        assert!(output.contains("g_nan NaN\n"), "expected NaN:\n{output}");
        assert!(output.contains("g_pos_inf_f32 +Inf\n"), "expected f32 +Inf:\n{output}");
        assert!(output.contains("g_neg_inf_f32 -Inf\n"), "expected f32 -Inf:\n{output}");
        assert!(output.contains("g_nan_f32 NaN\n"), "expected f32 NaN:\n{output}");
        assert!(output.contains("u_inf +Inf\n"), "expected unknown +Inf:\n{output}");
    }

    // OpenMetrics-only features: exemplar values and negative-infinity GaugeHistogram buckets.
    struct ExemplarInfCounter;

    impl TypedMetric for ExemplarInfCounter {
        const TYPE: MetricType = MetricType::Counter;
    }

    impl MetricLabelSet for ExemplarInfCounter {
        type LabelSet = ();
    }

    impl EncodeMetric for ExemplarInfCounter {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            encoder.encode_counter(
                CounterValue::F64(f64::INFINITY),
                Some(Exemplar::new(&[("trace.id", "abc")], f64::NEG_INFINITY, None)),
                None,
                None,
            )
        }
    }

    let mut om_registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    om_registry.register("c_inf", "counter inf", ExemplarInfCounter).unwrap();

    let gh = GaugeHistogram::new([f64::NEG_INFINITY]);
    gh.observe(f64::NEG_INFINITY);
    om_registry.register("gh_neg_inf", "gauge histogram", gh).unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &om_registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    )
    .unwrap();

    assert!(
        output.contains("c_inf_total +Inf # {\"trace.id\"=\"abc\"} -Inf\n"),
        "expected counter +Inf and quoted UTF-8 exemplar label with -Inf:\n{output}"
    );
    assert!(
        output.contains("gh_neg_inf_bucket{le=\"-Inf\"} 1\n"),
        "expected bucket le=\"-Inf\":\n{output}"
    );
    assert!(
        output.contains("gh_neg_inf_bucket{le=\"+Inf\"} 1\n"),
        "expected bucket le=\"+Inf\":\n{output}"
    );
}

#[test]
fn v1_underscores_rejects_family_name_collisions_after_escaping() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    registry.register("a-b", "help", Unknown::new(1_i64)).unwrap();
    registry.register("a/b", "help", Unknown::new(2_i64)).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "metric family names collide after escaping");
}

#[test]
fn v1_dots_rejects_family_name_collisions_after_escaping() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    registry.register("a-b", "help", Unknown::new(1_i64)).unwrap();
    registry.register("a/b", "help", Unknown::new(2_i64)).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "metric family names collide after escaping");
}

#[test]
fn v1_underscores_rejects_const_label_name_collisions_after_escaping() {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("a-b", "x"), ("a/b", "y")])
        .build()
        .unwrap();
    registry.register("req_total", "help", Unknown::new(1_i64)).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "label names collide after escaping");
}

#[test]
fn v1_dots_rejects_family_label_name_collisions_after_escaping() {
    #[derive(Clone, Eq, PartialEq, Hash)]
    struct CollisionLabels {
        left: &'static str,
        right: &'static str,
    }

    impl LabelSetSchema for CollisionLabels {
        fn for_each_name(f: &mut dyn FnMut(&str)) {
            f("a-b");
            f("a/b");
        }
    }

    impl EncodeLabelSet for CollisionLabels {
        fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
            encoder.encode("a-b", &self.left)?;
            encoder.encode("a/b", &self.right)?;
            Ok(())
        }
    }

    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    let family = Family::<CollisionLabels, Counter>::default();
    registry.register("req_total", "help", family.clone()).unwrap();
    family.with_or_new(&CollisionLabels { left: "get", right: "200" }, |counter| counter.inc());

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "label names collide after escaping");
}

#[test]
fn v1_underscores_rejects_stateset_label_name_collisions_after_escaping() {
    #[derive(Copy, Clone, Debug, PartialEq)]
    enum TestState {
        Ready,
    }

    impl StateSetValue for TestState {
        fn variants() -> &'static [Self] {
            &[Self::Ready]
        }

        fn as_str(&self) -> &str {
            "ready"
        }
    }

    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("state/label", "prod")])
        .build()
        .unwrap();
    registry
        .register("state-label", "help", StateSet::new(TestState::Ready))
        .unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "label names collide after escaping");
}

#[test]
fn v1_dots_stateset_escapes_state_label_name_once() {
    #[derive(Copy, Clone, Debug, PartialEq)]
    enum TestState {
        Ready,
    }

    impl StateSetValue for TestState {
        fn variants() -> &'static [Self] {
            &[Self::Ready]
        }

        fn as_str(&self) -> &str {
            "ready"
        }
    }

    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    registry
        .register("state.metric", "help", StateSet::new(TestState::Ready))
        .unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap();

    assert!(
        output.contains(r#"state_dot_metric{state_dot_metric="ready"} 1"#),
        "stateset label name should be escaped once in dots mode: {output}"
    );
}

#[test]
fn v1_underscores_rejects_exemplar_label_name_collisions_after_escaping() {
    #[derive(Copy, Clone)]
    struct ExemplarCounterMetric;

    impl TypedMetric for ExemplarCounterMetric {
        const TYPE: MetricType = MetricType::Counter;
    }

    impl MetricLabelSet for ExemplarCounterMetric {
        type LabelSet = ();
    }

    impl EncodeMetric for ExemplarCounterMetric {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            let labels = [("a-b", "x"), ("a/b", "y")];
            encoder.encode_counter(
                1_u64.into(),
                Some(Exemplar::new(&labels, 1.0, None)),
                None,
                None,
            )
        }
    }

    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    registry.register("exemplar_metric", "help", ExemplarCounterMetric).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "label names collide after escaping");
}

#[test]
fn legacy_profiles_reject_exemplar_label_name_collisions_after_escaping() {
    #[derive(Copy, Clone)]
    struct ExemplarCounterMetric;

    impl TypedMetric for ExemplarCounterMetric {
        const TYPE: MetricType = MetricType::Counter;
    }

    impl MetricLabelSet for ExemplarCounterMetric {
        type LabelSet = ();
    }

    impl EncodeMetric for ExemplarCounterMetric {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            let labels = [("a-b", "x"), ("a/b", "y")];
            encoder.encode_counter(
                1_u64.into(),
                Some(Exemplar::new(&labels, 1.0, None)),
                None,
                None,
            )
        }
    }

    let mut registry = Registry::default();
    registry.register("exemplar_metric", "help", ExemplarCounterMetric).unwrap();

    let mut output = String::new();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "label names collide after escaping");
}

#[test]
fn skipped_optional_labels_do_not_emit_stray_commas_or_empty_braces() {
    #[derive(Clone, Eq, PartialEq, Hash)]
    struct OptionalLabels {
        first: Option<&'static str>,
        second: Option<&'static str>,
    }

    impl LabelSetSchema for OptionalLabels {
        fn for_each_name(f: &mut dyn FnMut(&str)) {
            f("first");
            f("second");
        }
    }

    impl EncodeLabelSet for OptionalLabels {
        fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
            encoder.encode("first", &self.first)?;
            encoder.encode("second", &self.second)?;
            Ok(())
        }
    }

    // Without const labels
    let mut registry = Registry::default();
    let counters = Family::<OptionalLabels, Counter>::default();
    counters.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |c| c.inc());
    counters.with_or_new(&OptionalLabels { first: None, second: None }, |c| c.inc_by(2));
    registry.register("requests", "help", counters).unwrap();

    let hists = Family::<OptionalLabels, Histogram>::new(|| Histogram::new([1.0]));
    hists.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |h| h.observe(0.5));
    hists.with_or_new(&OptionalLabels { first: None, second: None }, |h| h.observe(0.5));
    registry.register("latency", "help", hists).unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::default()).unwrap();

    assert!(output.contains("requests_total{second=\"200\"} 1\n"), "unexpected output:\n{output}");
    assert!(output.contains("requests_total 2\n"), "unexpected output:\n{output}");
    assert!(
        output.contains("latency_bucket{second=\"200\",le=\"1.0\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(output.contains("latency_bucket{le=\"1.0\"} 1\n"), "unexpected output:\n{output}");
    assert!(output.contains("latency_count 1\n"), "unexpected output:\n{output}");

    // With const labels
    let mut registry = Registry::builder().with_const_labels([("env", "prod")]).build().unwrap();
    let counters = Family::<OptionalLabels, Counter>::default();
    counters.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |c| c.inc());
    counters.with_or_new(&OptionalLabels { first: None, second: None }, |c| c.inc_by(2));
    registry.register("requests", "help", counters).unwrap();

    let hists = Family::<OptionalLabels, Histogram>::new(|| Histogram::new([1.0]));
    hists.with_or_new(&OptionalLabels { first: None, second: None }, |h| h.observe(0.5));
    registry.register("latency", "help", hists).unwrap();

    output.clear();
    encode(&mut output, &registry, TextProfile::default()).unwrap();

    assert!(
        output.contains("requests_total{env=\"prod\",second=\"200\"} 1\n"),
        "unexpected output:\n{output}"
    );
    assert!(output.contains("requests_total{env=\"prod\"} 2\n"), "unexpected output:\n{output}");
    assert!(
        output.contains("latency_bucket{env=\"prod\",le=\"1.0\"} 1\n"),
        "unexpected output:\n{output}"
    );
}

#[test]
fn family_preserves_child_metric_timestamps() {
    #[derive(Clone, Eq, PartialEq, Hash)]
    struct KindLabel(&'static str);

    impl LabelSetSchema for KindLabel {
        fn for_each_name(f: &mut dyn FnMut(&str)) {
            f("kind");
        }
    }

    impl EncodeLabelSet for KindLabel {
        fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
            encoder.encode("kind", &self.0)
        }
    }

    struct TimestampedGauge {
        value: i64,
        timestamp: Option<Duration>,
    }

    impl TypedMetric for TimestampedGauge {
        const TYPE: MetricType = MetricType::Gauge;
    }

    impl MetricLabelSet for TimestampedGauge {
        type LabelSet = ();
    }

    impl EncodeMetric for TimestampedGauge {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            encoder.encode_gauge(self.value.into(), self.timestamp)
        }
    }

    let mut registry = Registry::default();
    let family = Family::<KindLabel, TimestampedGauge>::new_with_labels(|label| match label.0 {
        "nanos" => TimestampedGauge {
            value: 10,
            timestamp: Some(Duration::new(1_700_000_000, 123_456_789)),
        },
        "whole_secs" => {
            TimestampedGauge { value: 15, timestamp: Some(Duration::from_secs(1_700_000_000)) }
        },
        "max_ts" => TimestampedGauge { value: 18, timestamp: Some(Duration::MAX) },
        _ => TimestampedGauge { value: 20, timestamp: None },
    });
    family.with_or_new(&KindLabel("nanos"), |_| {});
    family.with_or_new(&KindLabel("whole_secs"), |_| {});
    family.with_or_new(&KindLabel("max_ts"), |_| {});
    family.with_or_new(&KindLabel("without_ts"), |_| {});
    registry.register("temperature", "Current temperature", family).unwrap();

    let mut openmetrics = String::new();
    encode(&mut openmetrics, &registry, TextProfile::OpenMetricsV0_0_1).unwrap();
    assert!(
        openmetrics.contains("temperature{kind=\"nanos\"} 10 1700000000.123456789\n"),
        "unexpected OpenMetrics output:\n{openmetrics}"
    );
    assert!(
        openmetrics.contains("temperature{kind=\"whole_secs\"} 15 1700000000\n"),
        "unexpected OpenMetrics output:\n{openmetrics}"
    );
    assert!(
        openmetrics.contains("temperature{kind=\"without_ts\"} 20\n"),
        "unexpected OpenMetrics output:\n{openmetrics}"
    );

    let mut prometheus = String::new();
    encode(&mut prometheus, &registry, TextProfile::PrometheusV0_0_4).unwrap();
    assert!(
        prometheus.contains("temperature{kind=\"nanos\"} 10 1700000000123\n"),
        "unexpected Prometheus output:\n{prometheus}"
    );
    assert!(
        prometheus.contains("temperature{kind=\"whole_secs\"} 15 1700000000000\n"),
        "unexpected Prometheus output:\n{prometheus}"
    );
    assert!(
        prometheus.contains(&format!("temperature{{kind=\"max_ts\"}} 18 {}\n", i64::MAX)),
        "unexpected Prometheus output:\n{prometheus}"
    );
    assert!(
        prometheus.contains("temperature{kind=\"without_ts\"} 20\n"),
        "unexpected Prometheus output:\n{prometheus}"
    );
}

#[test]
fn chunked_escaping_preserves_utf8_and_special_sequences() {
    let mut registry = Registry::builder()
        .with_const_labels([
            ("plain", "ascii-value"),
            ("utf8", "café\"αβγ\nback\\slash"),
            ("edge", "\\\n\""),
        ])
        .build()
        .unwrap();
    registry
        .register("build", "Help café\\nwith \\\"quotes\\\" and \\\\slash", Gauge::<i64>::new(1))
        .unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap();

    assert!(
        output.contains("# HELP build Help café\\nwith \\\"quotes\\\" and \\\\slash\n"),
        "unexpected help escaping:\n{output}"
    );
    assert!(
        output.contains(
            r#"build{plain="ascii-value",utf8="café\"αβγ\nback\\slash",edge="\\\n\""} 1"#
        ),
        "unexpected label value escaping:\n{output}"
    );
}

#[test]
fn label_collision_tracker_rolls_back_between_sibling_samples() {
    struct SiblingDynamicLabels;

    impl TypedMetric for SiblingDynamicLabels {
        const TYPE: MetricType = MetricType::Gauge;
    }

    impl MetricLabelSet for SiblingDynamicLabels {
        type LabelSet = ();
    }

    impl EncodeMetric for SiblingDynamicLabels {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            encoder.encode(&[("a-b", "1")], &Gauge::<i64>::new(1))?;
            encoder.encode(&[("a/b", "2")], &Gauge::<i64>::new(2))
        }
    }

    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("env", "prod")])
        .build()
        .unwrap();
    registry
        .register("sibling_metric", "Sibling samples", SiblingDynamicLabels)
        .unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap();

    assert!(
        output.contains("sibling_metric{env=\"prod\",a_b=\"1\"} 1\n"),
        "missing first sibling sample:\n{output}"
    );
    assert!(
        output.contains("sibling_metric{env=\"prod\",a_b=\"2\"} 2\n"),
        "missing second sibling sample:\n{output}"
    );
}
