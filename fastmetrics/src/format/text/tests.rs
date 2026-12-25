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
    registry::{LabelSetSchema, MetricLabelSet, MetricType, NameRule, Registry, TypedMetric, Unit},
};

#[test]
fn escape_help_and_label_values() {
    let mut registry = Registry::default();
    let info = Info::new(vec![("quote", "a\"b"), ("slash", "a\\b"), ("newline", "a\nb")]);

    registry
        .register("build", "Help with \"quote\", \\ slash and \n newline\\", info)
        .unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    )
    .unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE build info
            # HELP build Help with \"quote\", \\ slash and \n newline\\
            build_info{quote="a\"b",slash="a\\b",newline="a\nb"} 1
            # EOF
        "#}
    );
}

#[test]
fn prometheus_profile_maps_unknown_to_untyped() {
    let mut registry = Registry::default();
    registry.register("raw_value", "Raw value", Unknown::new(42_i64)).unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE raw_value untyped
            # HELP raw_value Raw value
            raw_value 42
        "#}
    );
}

#[test]
fn openmetrics_counter_normalizes_total_suffix_and_preserves_prometheus() {
    let mut registry = Registry::default();
    let counter = <Counter>::with_created(Duration::from_secs(1700000000));
    registry.register("request_total", "Total requests", counter.clone()).unwrap();
    counter.inc();

    let bare_total = <Counter>::with_created(Duration::from_secs(1700000000));
    registry.register("_total", "Bare total counter", bare_total.clone()).unwrap();
    bare_total.inc();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: Default::default() },
    )
    .unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE _total counter
            # HELP _total Bare total counter
            _total 1
            _total_created 1700000000
            # TYPE request counter
            # HELP request Total requests
            request_total 1
            request_created 1700000000
            # EOF
        "#}
    );

    output.clear();
    encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE _total counter
            # HELP _total Bare total counter
            _total 1
            # TYPE request_total counter
            # HELP request_total Total requests
            request_total 1
        "#}
    );
}

#[test]
fn openmetrics_counter_total_normalization_with_escaping_schemes() {
    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    let counter = <Counter>::with_created(Duration::from_secs(1700000000));
    counter.inc();
    registry.register("rpc.calls_total", "Total RPC calls", counter).unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE rpc_dot_calls counter
            # HELP rpc_dot_calls Total RPC calls
            rpc_dot_calls_total 1
            rpc_dot_calls_created 1700000000
            # EOF
        "#}
    );

    output.clear();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Values },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE U__rpc_2E_calls counter
            # HELP U__rpc_2E_calls Total RPC calls
            U__rpc_2E_calls_total 1
            U__rpc_2E_calls_created 1700000000
            # EOF
        "#}
    );

    output.clear();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE rpc_dot_calls__total counter
            # HELP rpc_dot_calls__total Total RPC calls
            rpc_dot_calls__total 1
        "#}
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
    assert_eq!(err.message(), "metric family names collide after escaping");

    let mut registry = Registry::builder().with_name_rule(NameRule::Utf8).build().unwrap();
    registry.register("request-a", "Active requests", <Gauge>::default()).unwrap();
    registry
        .register("request/a_total", "Total requests", <Counter>::default())
        .unwrap();

    output.clear();
    let err = encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Duplicated);
    assert_eq!(err.message(), "metric family names collide after escaping");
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

    for (profile, expected) in [
        (
            TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
            indoc::indoc! {r#"
                # TYPE legacy_metric untyped
                # HELP legacy_metric Legacy metric name
                legacy_metric{"标签"="值"} 2
                # TYPE "指标" untyped
                # HELP "指标" UTF-8 metric name
                {"指标","标签"="值"} 1
            "#},
        ),
        (
            TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
            indoc::indoc! {r#"
                # TYPE legacy_metric unknown
                # HELP legacy_metric Legacy metric name
                legacy_metric{"标签"="值"} 2
                # TYPE "指标" unknown
                # HELP "指标" UTF-8 metric name
                {"指标","标签"="值"} 1
                # EOF
            "#},
        ),
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();
        assert_eq!(output, expected);
    }
}

#[test]
fn v1_allow_utf8_escapes_special_chars_in_metric_and_label_names() {
    let mut registry = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("a \"b\"\n\\{=},", "v")])
        .build()
        .unwrap();

    let counter = <Counter>::default();
    counter.inc();
    registry
        .register("http \"req\"\n\\{=},", "UTF-8 special chars", counter)
        .unwrap();

    let mut output = String::new();
    encode(
        &mut output,
        &registry,
        TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
    )
    .unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE "http \"req\"\n\\{=}," counter
            # HELP "http \"req\"\n\\{=}," UTF-8 special chars
            {"http \"req\"\n\\{=},_total","a \"b\"\n\\{=},"="v"} 1
            # EOF
        "#}
    );

    output.clear();
    let err = encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Invalid);

    let mut simple = Registry::builder()
        .with_name_rule(NameRule::Utf8)
        .with_const_labels([("c.d=e", "v")])
        .build()
        .unwrap();
    simple.register("a.b c", "help", Unknown::new(1_i64)).unwrap();

    output.clear();
    encode(
        &mut output,
        &simple,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Underscores },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE a_b_c untyped
            # HELP a_b_c help
            a_b_c{c_d_e="v"} 1
        "#}
    );

    output.clear();
    encode(
        &mut output,
        &simple,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Dots },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE a_dot_b_c untyped
            # HELP a_dot_b_c help
            a_dot_b_c{c_dot_d_e="v"} 1
        "#}
    );

    output.clear();
    encode(
        &mut output,
        &simple,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE U__a_2E_b_20_c untyped
            # HELP U__a_2E_b_20_c help
            U__a_2E_b_20_c{U__c_2E_d_3D_e="v"} 1
        "#}
    );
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

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE "app.build" info
            # HELP "app.build" Build info
            {"app.build_info","app.ver"="1.0"} 1
            # TYPE "app.state" stateset
            # HELP "app.state" App state
            {"app.state","app.state"="ready"} 1
            {"app.state","app.state"="idle"} 0
            # TYPE "http.duration_seconds" histogram
            # HELP "http.duration_seconds" Request duration
            # UNIT "http.duration_seconds" seconds
            {"http.duration_seconds_bucket",le="1.0"} 1
            {"http.duration_seconds_bucket",le="+Inf"} 1
            {"http.duration_seconds_count"} 1
            {"http.duration_seconds_sum"} 0.5
            # TYPE "http.requests" counter
            # HELP "http.requests" Total requests
            {"http.requests_total"} 1
            {"http.requests_created"} 1700000000
            # TYPE "rpc.calls" counter
            # HELP "rpc.calls" Total RPC calls
            {"rpc.calls_total"} 1
            {"rpc.calls_created"} 1700000000
            # TYPE "指标" unknown
            # HELP "指标" No labels
            {"指标"} 1
            # EOF
        "#}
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

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE a__ untyped
            # HELP a__ UTF-8 metric name
            a__{b__="v"} 1
        "#}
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
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE foo__bar_dot_baz untyped
            # HELP foo__bar_dot_baz help
            foo__bar_dot_baz 1
        "#}
    );

    output.clear();
    encode(
        &mut output,
        &registry,
        TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values },
    )
    .unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE U__foo__bar_2E_baz untyped
            # HELP U__foo__bar_2E_baz help
            U__foo__bar_2E_baz 1
        "#}
    );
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

    for (profile, expected) in [
        (
            TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::Values },
            indoc::indoc! {r#"
                # TYPE U__U____prefixed untyped
                # HELP U__U____prefixed Already prefixed
                U__U____prefixed{method="GET"} 7
                # TYPE http_duration histogram
                # HELP http_duration Duration
                http_duration_bucket{method="GET",le="1.0"} 1
                http_duration_bucket{method="GET",le="+Inf"} 1
                http_duration_count{method="GET"} 1
                http_duration_sum{method="GET"} 0.5
            "#},
        ),
        (
            TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::Values },
            indoc::indoc! {r#"
                # TYPE U__U____prefixed unknown
                # HELP U__U____prefixed Already prefixed
                U__U____prefixed{method="GET"} 7
                # TYPE http_duration histogram
                # HELP http_duration Duration
                http_duration_bucket{method="GET",le="1.0"} 1
                http_duration_bucket{method="GET",le="+Inf"} 1
                http_duration_count{method="GET"} 1
                http_duration_sum{method="GET"} 0.5
                # EOF
            "#},
        ),
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();
        assert_eq!(output, expected);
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

    let expected_prom = indoc::indoc! {r#"
        # TYPE g_nan gauge
        # HELP g_nan nan
        g_nan NaN
        # TYPE g_nan_f32 gauge
        # HELP g_nan_f32 nan f32
        g_nan_f32 NaN
        # TYPE g_neg_inf gauge
        # HELP g_neg_inf neg inf
        g_neg_inf -Inf
        # TYPE g_neg_inf_f32 gauge
        # HELP g_neg_inf_f32 neg inf f32
        g_neg_inf_f32 -Inf
        # TYPE g_pos_inf gauge
        # HELP g_pos_inf pos inf
        g_pos_inf +Inf
        # TYPE g_pos_inf_f32 gauge
        # HELP g_pos_inf_f32 pos inf f32
        g_pos_inf_f32 +Inf
        # TYPE u_inf untyped
        # HELP u_inf unknown inf
        u_inf +Inf
    "#};
    let expected_om = indoc::indoc! {r#"
        # TYPE g_nan gauge
        # HELP g_nan nan
        g_nan NaN
        # TYPE g_nan_f32 gauge
        # HELP g_nan_f32 nan f32
        g_nan_f32 NaN
        # TYPE g_neg_inf gauge
        # HELP g_neg_inf neg inf
        g_neg_inf -Inf
        # TYPE g_neg_inf_f32 gauge
        # HELP g_neg_inf_f32 neg inf f32
        g_neg_inf_f32 -Inf
        # TYPE g_pos_inf gauge
        # HELP g_pos_inf pos inf
        g_pos_inf +Inf
        # TYPE g_pos_inf_f32 gauge
        # HELP g_pos_inf_f32 pos inf f32
        g_pos_inf_f32 +Inf
        # TYPE u_inf unknown
        # HELP u_inf unknown inf
        u_inf +Inf
        # EOF
    "#};

    for (profile, expected) in [
        (TextProfile::PrometheusV0_0_4, expected_prom),
        (
            TextProfile::PrometheusV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
            expected_prom,
        ),
        (
            TextProfile::OpenMetricsV1_0_0 { escaping_scheme: EscapingScheme::AllowUtf8 },
            expected_om,
        ),
    ] {
        let mut output = String::new();
        encode(&mut output, &registry, profile).unwrap();
        assert_eq!(output, expected);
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

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE c_inf counter
            # HELP c_inf counter inf
            c_inf_total +Inf # {"trace.id"="abc"} -Inf
            # TYPE gh_neg_inf gaugehistogram
            # HELP gh_neg_inf gauge histogram
            gh_neg_inf_bucket{le="-Inf"} 1
            gh_neg_inf_bucket{le="+Inf"} 1
            gh_neg_inf_gcount 1
            gh_neg_inf_gsum -Inf
            # EOF
        "#}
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

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE state_dot_metric stateset
            # HELP state_dot_metric help
            state_dot_metric{state_dot_metric="ready"} 1
            # EOF
        "#}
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

    // Without const labels: partial optional labels, then all-None optional labels.
    let mut registry = Registry::default();
    let counters = Family::<OptionalLabels, Counter>::default();
    counters.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |c| c.inc());
    registry.register("requests", "help", counters.clone()).unwrap();

    let hists = Family::<OptionalLabels, Histogram>::new(|| Histogram::new([1.0]));
    hists.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |h| h.observe(0.5));
    registry.register("latency", "help", hists.clone()).unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE latency histogram
            # HELP latency help
            latency_bucket{second="200",le="1.0"} 1
            latency_bucket{second="200",le="+Inf"} 1
            latency_count{second="200"} 1
            latency_sum{second="200"} 0.5
            # TYPE requests counter
            # HELP requests help
            requests_total{second="200"} 1
            # EOF
        "#}
    );

    counters.clear();
    counters.with_or_new(&OptionalLabels { first: None, second: None }, |c| c.inc_by(2));
    hists.clear();
    hists.with_or_new(&OptionalLabels { first: None, second: None }, |h| h.observe(0.5));

    output.clear();
    encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE latency histogram
            # HELP latency help
            latency_bucket{le="1.0"} 1
            latency_bucket{le="+Inf"} 1
            latency_count 1
            latency_sum 0.5
            # TYPE requests counter
            # HELP requests help
            requests_total 2
            # EOF
        "#}
    );

    // With const labels: partial optional labels, then all-None optional labels.
    let mut registry = Registry::builder().with_const_labels([("env", "prod")]).build().unwrap();
    let counters = Family::<OptionalLabels, Counter>::default();
    counters.with_or_new(&OptionalLabels { first: None, second: Some("200") }, |c| c.inc());
    registry.register("requests", "help", counters.clone()).unwrap();

    let hists = Family::<OptionalLabels, Histogram>::new(|| Histogram::new([1.0]));
    hists.with_or_new(&OptionalLabels { first: None, second: None }, |h| h.observe(0.5));
    registry.register("latency", "help", hists).unwrap();

    output.clear();
    encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE latency histogram
            # HELP latency help
            latency_bucket{env="prod",le="1.0"} 1
            latency_bucket{env="prod",le="+Inf"} 1
            latency_count{env="prod"} 1
            latency_sum{env="prod"} 0.5
            # TYPE requests counter
            # HELP requests help
            requests_total{env="prod",second="200"} 1
            # EOF
        "#}
    );

    counters.clear();
    counters.with_or_new(&OptionalLabels { first: None, second: None }, |c| c.inc_by(2));
    output.clear();
    encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE latency histogram
            # HELP latency help
            latency_bucket{env="prod",le="1.0"} 1
            latency_bucket{env="prod",le="+Inf"} 1
            latency_count{env="prod"} 1
            latency_sum{env="prod"} 0.5
            # TYPE requests counter
            # HELP requests help
            requests_total{env="prod"} 2
            # EOF
        "#}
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

    struct OrderedTimestampFamily;

    impl TypedMetric for OrderedTimestampFamily {
        const TYPE: MetricType = MetricType::Gauge;
    }

    impl MetricLabelSet for OrderedTimestampFamily {
        type LabelSet = KindLabel;
    }

    impl EncodeMetric for OrderedTimestampFamily {
        fn encode(&self, encoder: &mut dyn MetricEncoder) -> Result<()> {
            let children = [
                (
                    "nanos",
                    TimestampedGauge {
                        value: 10,
                        timestamp: Some(Duration::new(1_700_000_000, 123_456_789)),
                    },
                ),
                (
                    "whole_secs",
                    TimestampedGauge {
                        value: 15,
                        timestamp: Some(Duration::from_secs(1_700_000_000)),
                    },
                ),
                ("max_ts", TimestampedGauge { value: 18, timestamp: Some(Duration::MAX) }),
                ("without_ts", TimestampedGauge { value: 20, timestamp: None }),
            ];
            for (kind, gauge) in &children {
                encoder.encode_with_labels(gauge, &KindLabel(kind))?;
            }
            Ok(())
        }
    }

    let mut registry = Registry::default();
    registry
        .register("temperature", "Current temperature", OrderedTimestampFamily)
        .unwrap();

    let mut openmetrics = String::new();
    encode(&mut openmetrics, &registry, TextProfile::OpenMetricsV0_0_1).unwrap();
    assert_eq!(
        openmetrics,
        indoc::formatdoc! {r#"
            # TYPE temperature gauge
            # HELP temperature Current temperature
            temperature{{kind="nanos"}} 10 1700000000.123456789
            temperature{{kind="whole_secs"}} 15 1700000000
            temperature{{kind="max_ts"}} 18 {}.999999999
            temperature{{kind="without_ts"}} 20
            # EOF
        "#, Duration::MAX.as_secs()}
    );

    let mut prometheus = String::new();
    encode(&mut prometheus, &registry, TextProfile::PrometheusV0_0_4).unwrap();
    assert_eq!(
        prometheus,
        indoc::formatdoc! {r#"
            # TYPE temperature gauge
            # HELP temperature Current temperature
            temperature{{kind="nanos"}} 10 1700000000123
            temperature{{kind="whole_secs"}} 15 1700000000000
            temperature{{kind="max_ts"}} 18 {}
            temperature{{kind="without_ts"}} 20
        "#, i64::MAX}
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
        .register("build", "Help café\nwith \"quotes\" and \\slash", Gauge::<i64>::new(1))
        .unwrap();

    let mut output = String::new();
    encode(&mut output, &registry, TextProfile::PrometheusV0_0_4).unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE build gauge
            # HELP build Help café\nwith "quotes" and \\slash
            build{plain="ascii-value",utf8="café\"αβγ\nback\\slash",edge="\\\n\""} 1
        "#}
    );

    output.clear();
    encode(&mut output, &registry, TextProfile::OpenMetricsV0_0_1).unwrap();

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE build gauge
            # HELP build Help café\nwith \"quotes\" and \\slash
            build{plain="ascii-value",utf8="café\"αβγ\nback\\slash",edge="\\\n\""} 1
            # EOF
        "#}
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
            encoder.encode_with_labels(&Gauge::<i64>::new(1), &[("a-b", "1")])?;
            encoder.encode_with_labels(&Gauge::<i64>::new(2), &[("a/b", "2")])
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

    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE sibling_metric gauge
            # HELP sibling_metric Sibling samples
            sibling_metric{env="prod",a_b="1"} 1
            sibling_metric{env="prod",a_b="2"} 2
        "#}
    );
}
