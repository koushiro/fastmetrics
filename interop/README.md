# Interoperability Tests

Cross-language interoperability tests validating `fastmetrics` text (Prometheus & OpenMetrics) and
protobuf encoding output against reference implementations in Rust, Go, and Python.

## Coverage

- **Rust** (`tests/rust_interop.rs`):
  - Decodes `fastmetrics` delimited protobuf output using both `prometheus` (`tikv/rust-prometheus` + `protobuf`) and `prometheus-client` (`prost` + `io.prometheus.client.MetricFamily`).
  - End-to-end text and protobuf validation for `fastmetrics-process` (`ProcessMetrics`).
- **Go** (`go/interop_test.go`):
  - Validates Prometheus Text (`0.0.4`, `1.0.0`), OpenMetrics Text (`0.0.1`, `1.0.0`), and all four UTF-8 escaping schemes (`allow-utf-8`, `underscores`, `dots`, `values`) using official `github.com/prometheus/prometheus/model/textparse` and `github.com/prometheus/common/expfmt`.
  - Decodes delimited protobuf output using `github.com/prometheus/client_model/go` and `expfmt.TypeProtoDelim`.
- **Python** (`python/test_interop.py`):
  - Validates Prometheus Text (`0.0.4`, `1.0.0`), OpenMetrics Text (`0.0.1`, `1.0.0`), exemplars, created timestamps, units, statesets, info, gauge histograms, and all four UTF-8 escaping schemes using official `prometheus-client` (`prometheus_client.parser` and `prometheus_client.openmetrics.parser`).

## Running Locally

```bash
# Run all suites (requires Rust, Go, and uv)
just interop-test

# Or individually
just interop-test-rust
just interop-test-go
just interop-test-python
```
