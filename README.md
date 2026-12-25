# FastMetrics

[![](https://github.com/koushiro/fastmetrics/actions/workflows/ci.yml/badge.svg)][actions]
[![](https://img.shields.io/docsrs/fastmetrics)][docs.rs]
[![](https://img.shields.io/crates/v/fastmetrics)][crates.io]
[![](https://img.shields.io/crates/l/fastmetrics)][crates.io]
[![](https://img.shields.io/crates/d/fastmetrics)][crates.io]
[![](https://img.shields.io/badge/MSRV-1.95.0-green?logo=rust)][whatrustisit]

[actions]: https://github.com/koushiro/fastmetrics/actions
[docs.rs]: https://docs.rs/fastmetrics
[crates.io]: https://crates.io/crates/fastmetrics
[whatrustisit]: https://www.whatrustisit.com

A pure-Rust client library implementing the [Prometheus] and [OpenMetrics] specifications for transmitting cloud-native metrics at scale.

[Prometheus]: https://prometheus.io/docs/instrumenting/exposition_formats/
[OpenMetrics]: https://github.com/prometheus/OpenMetrics/blob/main/specification/OpenMetrics.md

## Features

- First-class support for both [Prometheus] and [OpenMetrics] specifications
- Fast encoding in both text and (optional) protobuf exposition formats
  - Text
    - Prometheus text: `0.0.4`, `1.0.0`
    - OpenMetrics text: `0.0.1`, `1.0.0`
    - V1 escaping schemes: `allow-utf-8`, `underscores`, `dots`, `values`
  - Protobuf (with the optional `protobuf` feature)
    - [Prometheus protobuf schema]
- Built-in metric types (`Counter`, `Gauge`, `Histogram`, `GaugeHistogram`, `StateSet`, `Info`, `Unknown`) with extensible traits for custom metrics and formats
- Multi-label metric families: dynamic `Family` and lock-free, hash-free `FixedFamily` for bounded label domains
- Scrape-scoped `LazyGroup` for sharing expensive sampling across lazy metrics
- Hierarchical metric organization with namespaces, subsystems, and constant labels
- Derive macros to simplify label definitions, fixed-cardinality indexing, and metric registration

[Prometheus protobuf schema]: https://github.com/prometheus/client_model/blob/master/io/prometheus/client/metrics.proto

## Usage

### Implementing traits

Implement the label traits explicitly and register each metric with `Registry`:

```rust
use fastmetrics::{
    encoder::{EncodeLabelSet, EncodeLabelValue, LabelSetEncoder, LabelValueEncoder},
    error::Result,
    format::text::{self, TextProfile},
    metrics::{Counter, Family},
    registry::{LabelSetSchema, Registry},
};

#[derive(Clone, Eq, PartialEq, Hash)]
struct Labels {
    method: Method,
    status: u16,
}

impl LabelSetSchema for Labels {
    fn for_each_name(f: &mut dyn FnMut(&str)) {
        f("method");
        f("status");
    }
}

impl EncodeLabelSet for Labels {
    fn encode(&self, encoder: &mut dyn LabelSetEncoder) -> Result<()> {
        encoder.encode("method", &self.method)?;
        encoder.encode("status", &self.status)?;
        Ok(())
    }
}

#[derive(Clone, Eq, PartialEq, Hash)]
enum Method {
    Get,
    Put,
}

impl EncodeLabelValue for Method {
    fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> Result<()> {
        match self {
            Self::Get => encoder.encode_str("Get"),
            Self::Put => encoder.encode_str("Put"),
        }
    }
}

fn main() -> Result<()> {
    // Create a registry with a namespace and some constant labels
    let mut registry = Registry::builder()
        .with_namespace("myapp")
        .with_const_labels([("env", "prod")])
        .build()?;

    // Register a simple counter
    let requests = <Counter>::default();
    registry.register("requests", "Total requests processed", requests.clone())?;

    // Register a counter family for tracking requests with labels
    let http_requests = Family::<Labels, Counter>::default();
    registry.register("http_requests", "Total HTTP requests", http_requests.clone())?;

    // Update the simple counter
    requests.inc();
    assert_eq!(requests.total(), 1);

    // Update the counter family
    let labels = Labels { method: Method::Get, status: 200 };
    http_requests.with_or_new(&labels, |req| req.inc());
    assert_eq!(http_requests.with(&labels, |req| req.total()), Some(1));

    // Export metrics in text format
    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default())?;
    assert!(output.contains(r#"myapp_http_requests_total{env="prod",method="Get",status="200"} 1"#));
    println!("{}", output);

    Ok(())
}
```

### Using derive macros

Enable the `derive` feature to generate the label and registration trait implementations.
This example produces the same metrics as the manual implementation above:

```rust
# #[cfg(feature = "derive")]
use fastmetrics::{
    derive::*,
    error::Result,
    format::text::{self, TextProfile},
    metrics::{Counter, Family},
    registry::*,
};

// Define label types
# #[cfg(feature = "derive")]
#[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
struct Labels {
    method: Method,
    status: u16,
}

# #[cfg(feature = "derive")]
#[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
enum Method {
    Get,
    Put,
}

# #[cfg(feature = "derive")]
#[derive(Default, Register)]
struct Metrics {
    /// Total requests processed
    requests: Counter,
    /// Total HTTP requests
    http_requests: Family<Labels, Counter>,
}

# #[cfg(feature = "derive")]
fn main() -> Result<()> {
    // Create a registry with a namespace and some constant labels
    let mut registry = Registry::builder()
        .with_namespace("myapp")
        .with_const_labels([("env", "prod")])
        .build()?;

    // Register metrics
    let metrics = Metrics::default();
    metrics.register(&mut registry)?;

    // Update the simple counter
    metrics.requests.inc();
    assert_eq!(metrics.requests.total(), 1);

    // Update the counter family
    let labels = Labels { method: Method::Get, status: 200 };
    metrics.http_requests.with_or_new(&labels, |req| req.inc());
    assert_eq!(metrics.http_requests.with(&labels, |req| req.total()), Some(1));

    // Export metrics in text format
    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default())?;
    assert!(output.contains(r#"myapp_http_requests_total{env="prod",method="Get",status="200"} 1"#));
    println!("{}", output);

    Ok(())
}
# #[cfg(not(feature = "derive"))]
# fn main() {}
```

See [documentation](https://docs.rs/fastmetrics) and [examples](https://github.com/koushiro/fastmetrics/tree/main/examples) for more details.

## Performance

Measured on Apple M1 Pro (`rustc 1.100.1`), showing median latency and relative ratio against `fastmetrics` (`1.00x`, lower is faster):

| Benchmark | `fastmetrics` | `measured` | `prometheus-client` | `prometheus` | `metrics` |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `counter(u64)::inc` | **2.20 ns** (`1.00x`) | 2.21 ns (`1.01x`) | 2.16 ns (`0.98x`) | 2.31 ns (`1.05x`) | 7.19 ns (`3.27x`) |
| `gauge(i64)::set` | **719 ps** (`1.00x`) | 1.02 ns (`1.41x`) | 1.91 ns (`2.66x`) | 679 ps (`0.94x`) | 7.25 ns (`10.09x`) |
| `histogram::observe` | **5.78 ns** (`1.00x`) | 12.31 ns (`2.13x`) | 9.07 ns (`1.57x`) | 11.09 ns (`1.92x`) | 11.94 ns (`2.06x`) |
| `family` (custom labels) | **8.66 ns** fixed (`1.00x`)<br>17.62 ns dynamic (`2.03x`)<br>5.79 ns cached (`0.67x`) | 11.23 ns (`1.30x`) | 37.83 ns (`4.37x`) | 25.50 ns (`2.94x`) | 11.71 ns cached (`1.35x`)<br>107.97 ns dynamic (`12.47x`) |
| `text::encode` (100×10k) | **1.30 ms** (`1.00x`) | 2.29 ms (`1.76x`) | 3.50 ms (`2.70x`) | 6.68 ms (`5.15x`) | 98.06 ms (`75.67x`) |
| `protobuf::encode` (100×10k) | **389.8 µs** (`1.00x`) | 522.1 µs (`1.34x`) | 2.79 ms (`7.17x`) | 2.02 ms (`5.19x`) | 98.42 ms (`252.52x`) |

See [benchmarks](https://github.com/koushiro/fastmetrics/blob/main/benchmarks/README.md) for full results and methodology.

## Acknowledgment

I drew a lot of inspiration from the following libraries, retaining the designs I thought were good and experimenting with some different ones.

- [prometheus/client_golang](https://github.com/prometheus/client_golang): Official prometheus client library for Golang applications.
- [prometheus/client_rust](https://github.com/prometheus/client_rust): Official prometheus client library for Rust applications.
- [tikv/rust-prometheus](https://github.com/tikv/rust-prometheus): Another prometheus instrumentation library for Rust applications.

## License

Licensed under the Apache License, Version 2.0: <http://www.apache.org/licenses/LICENSE-2.0>
