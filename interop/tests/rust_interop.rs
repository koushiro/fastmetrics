use std::{collections::BTreeMap, process::Command};

use fastmetrics::{
    format::{
        protobuf::{self as fm_protobuf, ProtobufProfile},
        text::{self as fm_text, TextProfile},
    },
    registry::{Register, Registry},
};
use fastmetrics_process::ProcessMetrics;
use prometheus::proto::{MetricFamily, MetricType};
use prometheus_client::encoding::prometheus_protobuf::prometheus_data_model;
use prost::Message as _;
use protobuf::CodedInputStream;

fn run_fixture(case: &str) -> Vec<u8> {
    let bin = env!("CARGO_BIN_EXE_fastmetrics-interop");
    let output = Command::new(bin).arg(case).output().expect("execute fastmetrics-interop");
    assert!(
        output.status.success(),
        "fastmetrics-interop {case} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn decode_delimited_families(bytes: &[u8]) -> Vec<MetricFamily> {
    let mut stream = CodedInputStream::from_bytes(bytes);
    let mut families = Vec::new();
    while !stream.eof().expect("check eof") {
        let family: MetricFamily =
            stream.read_message().expect("decode length-delimited MetricFamily");
        families.push(family);
    }
    families
}

fn labels_map(metric: &prometheus::proto::Metric) -> BTreeMap<&str, &str> {
    metric.get_label().iter().map(|lp| (lp.name(), lp.value())).collect()
}

#[test]
fn rust_prometheus_decodes_fastmetrics_protobuf_fixture() {
    let payload = run_fixture("protobuf");
    let families = decode_delimited_families(&payload);

    let by_name: BTreeMap<&str, &MetricFamily> =
        families.iter().map(|family| (family.name(), family)).collect();

    assert_eq!(by_name.len(), 13);

    // Counter FixedFamily with raw UTF-8 help text
    let http = by_name["interop_http_requests_total"];
    assert_eq!(http.get_field_type(), MetricType::COUNTER);
    assert_eq!(http.help(), "HTTP requests with \"quotes\", \\backslash\\ and\nnewline");
    assert_eq!(http.get_metric().len(), 2);
    assert_eq!(
        labels_map(&http.get_metric()[0]),
        BTreeMap::from([("env", "test"), ("method", "Get")])
    );
    assert_eq!(http.get_metric()[0].counter.value(), 5.0);
    assert_eq!(
        labels_map(&http.get_metric()[1]),
        BTreeMap::from([("env", "test"), ("error", "true"), ("method", "Post")])
    );
    assert_eq!(http.get_metric()[1].counter.value(), 2.0);

    // Counter with unit, created timestamp, and exemplar (older metrics.proto skips unknown
    // exemplar/created fields into special_fields without error)
    let jobs = by_name["interop_jobs_items"];
    assert_eq!(jobs.get_field_type(), MetricType::COUNTER);
    assert_eq!(jobs.get_metric().len(), 1);
    assert_eq!(jobs.get_metric()[0].counter.value(), 42.0);

    // Negative float gauge inside subsystem
    let mem = by_name["interop_mem_delta_bytes"];
    assert_eq!(mem.get_field_type(), MetricType::GAUGE);
    assert_eq!(mem.get_metric()[0].gauge.value(), -12.5);

    // Gauge with escaped & empty label values and omitted None label
    let escaped = by_name["interop_escaped_gauge"];
    assert_eq!(escaped.get_field_type(), MetricType::GAUGE);
    assert_eq!(
        labels_map(&escaped.get_metric()[0]),
        BTreeMap::from([("empty", ""), ("env", "test"), ("note", "line1\n\"quoted\"\\slash")])
    );
    assert_eq!(escaped.get_metric()[0].gauge.value(), 7.0);

    // Standard histogram
    let req_dur = by_name["interop_request_duration_seconds"];
    assert_eq!(req_dur.get_field_type(), MetricType::HISTOGRAM);
    let req_hist = &req_dur.get_metric()[0].histogram;
    assert_eq!(req_hist.sample_count(), 3);
    assert_eq!(req_hist.sample_sum(), 3.0);
    let req_buckets: Vec<(f64, u64)> = req_hist
        .bucket
        .iter()
        .map(|b| (b.upper_bound(), b.cumulative_count()))
        .collect();
    assert_eq!(req_buckets, vec![(0.5, 1), (1.0, 2), (f64::INFINITY, 3)]);

    // Histogram with bucket exemplar
    let rpc_dur = by_name["interop_rpc_duration_seconds"];
    assert_eq!(rpc_dur.get_field_type(), MetricType::HISTOGRAM);
    let rpc_hist = &rpc_dur.get_metric()[0].histogram;
    assert_eq!(rpc_hist.sample_count(), 4);
    assert_eq!(rpc_hist.sample_sum(), 2.5);
    let rpc_buckets: Vec<(f64, u64)> = rpc_hist
        .bucket
        .iter()
        .map(|b| (b.upper_bound(), b.cumulative_count()))
        .collect();
    assert_eq!(rpc_buckets, vec![(0.1, 1), (1.0, 3), (f64::INFINITY, 4)]);

    // Summary
    let summary = by_name["interop_rpc_summary"];
    assert_eq!(summary.get_field_type(), MetricType::SUMMARY);
    let s = &summary.get_metric()[0].summary;
    assert_eq!(s.sample_count(), 10);
    assert_eq!(s.sample_sum(), 4.5);
    let quantiles: Vec<(f64, f64)> = s.quantile.iter().map(|q| (q.quantile(), q.value())).collect();
    assert_eq!(quantiles, vec![(0.5, 0.25), (0.9, 0.75), (0.99, 1.5)]);

    // Untyped
    let unknown = by_name["interop_external_signal"];
    assert_eq!(unknown.get_field_type(), MetricType::UNTYPED);
    assert_eq!(unknown.get_metric()[0].untyped.value(), 99.0);

    // LazyGroup shared sample (both sampled from call #1)
    assert_eq!(by_name["interop_lazy_calls"].get_metric()[0].counter.value(), 10.0);
    assert_eq!(by_name["interop_lazy_ratio"].get_metric()[0].gauge.value(), 1.5);

    // Info mapped to Gauge 1.0 with _info suffix
    let info = by_name["interop_build_info"];
    assert_eq!(info.get_field_type(), MetricType::GAUGE);
    assert_eq!(
        labels_map(&info.get_metric()[0]),
        BTreeMap::from([
            ("empty", ""),
            ("env", "test"),
            ("note", "a\"b\\c\nd"),
            ("version", "0.8.0"),
        ])
    );
    assert_eq!(info.get_metric()[0].gauge.value(), 1.0);

    // StateSet mapped to Gauge series
    let state = by_name["interop_service_state"];
    assert_eq!(state.get_field_type(), MetricType::GAUGE);
    assert_eq!(state.get_metric().len(), 3);
    let states: BTreeMap<&str, f64> = state
        .get_metric()
        .iter()
        .map(|m| (labels_map(m)["interop_service_state"], m.gauge.value()))
        .collect();
    assert_eq!(states, BTreeMap::from([("Draining", 0.0), ("Ready", 1.0), ("Starting", 0.0)]));

    // GaugeHistogram (enum value 5 is outside rust-prometheus 0.14's MetricType enum; histogram
    // payload still decodes cleanly)
    let gh = by_name["interop_queue_balance"];
    let gh_val = &gh.get_metric()[0].histogram;
    assert_eq!(gh_val.sample_count(), 3);
    assert_eq!(gh_val.sample_sum(), 2.5);
}

#[test]
fn process_metrics_end_to_end_text_and_protobuf() {
    let mut registry = Registry::default();
    let metrics = ProcessMetrics::default();
    registry.with_subsystem("process", |r| metrics.register(r)).unwrap();

    // OpenMetrics text encoding
    let mut om_out = String::new();
    fm_text::encode(&mut om_out, &registry, TextProfile::OpenMetricsV0_0_1).unwrap();
    assert!(om_out.contains(&format!("process_pid {}", std::process::id())));
    assert!(om_out.contains("# TYPE process_cpu_seconds counter\n"));
    assert!(om_out.contains("process_cpu_seconds_total "));
    assert!(om_out.contains("# UNIT process_resident_memory_bytes bytes\n"));
    assert!(om_out.ends_with("# EOF\n"));

    // Prometheus text encoding
    let mut prom_out = String::new();
    fm_text::encode(&mut prom_out, &registry, TextProfile::PrometheusV0_0_4).unwrap();
    assert!(prom_out.contains(&format!("process_pid {}", std::process::id())));
    assert!(prom_out.contains("# TYPE process_cpu_seconds_total counter\n"));

    // Protobuf decoding via rust-prometheus
    let mut pb_out = Vec::new();
    fm_protobuf::encode(&mut pb_out, &registry, ProtobufProfile::Prometheus).unwrap();
    let families = decode_delimited_families(&pb_out);
    let names: Vec<&str> = families.iter().map(|f| f.name()).collect();
    assert_eq!(
        names,
        vec![
            "process_cpu_seconds_total",
            "process_cpu_usage_percent",
            "process_max_fds",
            "process_open_fds",
            "process_pid",
            "process_resident_memory_bytes",
            "process_run_time_seconds",
            "process_start_time_seconds",
            "process_threads",
            "process_virtual_memory_bytes",
        ]
    );
    let pid_family = families.iter().find(|f| f.name() == "process_pid").unwrap();
    assert_eq!(pid_family.get_metric()[0].get_gauge().value(), std::process::id() as f64);
}

#[test]
fn prometheus_client_decodes_fastmetrics_protobuf_fixture() {
    let payload = run_fixture("protobuf");
    let mut slice = payload.as_slice();
    let mut families = Vec::new();
    while !slice.is_empty() {
        let family = prometheus_data_model::MetricFamily::decode_length_delimited(&mut slice)
            .expect("prometheus-client MetricFamily decode");
        families.push(family);
    }

    let by_name: BTreeMap<&str, &prometheus_data_model::MetricFamily> =
        families.iter().map(|f| (f.name.as_str(), f)).collect();
    assert_eq!(by_name.len(), 13);

    // Counter with unit, exemplar, and start_timestamp (tag 3)
    let jobs = by_name["interop_jobs_items"];
    assert_eq!(jobs.r#type(), prometheus_data_model::MetricType::Counter);
    assert_eq!(jobs.unit, "items");
    let jobs_counter = jobs.metric[0].counter.as_ref().unwrap();
    assert_eq!(jobs_counter.value, 42.0);
    let jobs_exemplar = jobs_counter.exemplar.as_ref().unwrap();
    assert_eq!(jobs_exemplar.value, 1.0);
    assert_eq!(jobs_exemplar.label[0].name, "trace_id");
    assert_eq!(jobs_exemplar.label[0].value, "abc123");
    let jobs_ts = jobs_exemplar.timestamp.as_ref().unwrap();
    assert_eq!(jobs_ts.seconds, 1_700_000_001);
    assert_eq!(jobs_ts.nanos, 250_000_000);
    let jobs_created = jobs_counter.start_timestamp.as_ref().unwrap();
    assert_eq!(jobs_created.seconds, 1_700_000_000);

    // Histogram with bucket exemplar and start_timestamp (tag 15)
    let rpc = by_name["interop_rpc_duration_seconds"];
    assert_eq!(rpc.r#type(), prometheus_data_model::MetricType::Histogram);
    assert_eq!(rpc.unit, "seconds");
    let rpc_hist = rpc.metric[0].histogram.as_ref().unwrap();
    assert_eq!(rpc_hist.sample_count, 4);
    assert_eq!(rpc_hist.sample_sum, 2.5);
    assert_eq!(rpc_hist.start_timestamp.as_ref().unwrap().seconds, 1_700_000_000);
    let b0_ex = rpc_hist.bucket[0].exemplar.as_ref().unwrap();
    assert_eq!(b0_ex.value, 0.05);
    assert_eq!(b0_ex.label[0].name, "trace_id");
    assert_eq!(b0_ex.label[0].value, "hist42");
    assert_eq!(b0_ex.timestamp.as_ref().unwrap().seconds, 1_700_000_001);
    assert_eq!(b0_ex.timestamp.as_ref().unwrap().nanos, 500_000_000);

    // Summary with start_timestamp (tag 4)
    let summary = by_name["interop_rpc_summary"];
    assert_eq!(summary.r#type(), prometheus_data_model::MetricType::Summary);
    let s = summary.metric[0].summary.as_ref().unwrap();
    assert_eq!(s.sample_count, 10);
    assert_eq!(s.sample_sum, 4.5);
    assert_eq!(s.start_timestamp.as_ref().unwrap().seconds, 1_700_000_000);

    // GaugeHistogram
    let gh = by_name["interop_queue_balance"];
    assert_eq!(gh.r#type(), prometheus_data_model::MetricType::GaugeHistogram);
    assert_eq!(gh.metric[0].histogram.as_ref().unwrap().sample_count, 3);
    assert_eq!(gh.metric[0].histogram.as_ref().unwrap().sample_sum, 2.5);
}
