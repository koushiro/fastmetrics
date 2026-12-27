# fastmetrics-derive

[![](https://github.com/koushiro/fastmetrics/actions/workflows/ci.yml/badge.svg)][actions]
[![](https://img.shields.io/docsrs/fastmetrics-derive)][docs.rs]
[![](https://img.shields.io/crates/v/fastmetrics-derive)][crates.io]
[![](https://img.shields.io/crates/l/fastmetrics-derive)][crates.io]
[![](https://img.shields.io/crates/d/fastmetrics-derive)][crates.io]
[![](https://img.shields.io/badge/MSRV-1.95.0-green?logo=rust)][whatrustisit]

[actions]: https://github.com/koushiro/fastmetrics/actions
[docs.rs]: https://docs.rs/fastmetrics-derive
[crates.io]: https://crates.io/crates/fastmetrics-derive
[whatrustisit]: https://www.whatrustisit.com

Procedural derive macros for [`fastmetrics`](https://crates.io/crates/fastmetrics).

Normally you should enable the `derive` feature on `fastmetrics` rather than depending on this
crate directly:

```toml
[dependencies]
fastmetrics = { version = "*", features = ["derive"] }
```

## Macros

- `LabelSet`: derives both `EncodeLabelSet` and `LabelSetSchema` for structs with named fields
  (supports `#[label(rename = "...")]`, `#[label(flatten)]`, and `#[label(skip)]`).
- `EncodeLabelSet`: derives `EncodeLabelSet` for structs with named fields.
- `LabelSetSchema`: derives `LabelSetSchema` for structs with named fields.
- `EncodeLabelValue`: derives `EncodeLabelValue` for unit-only enums and single-field tuple structs.
- `FixedCardinality`: derives `FixedCardinality` for unit-only enums and structs for lock-free
  `FixedFamily` storage.
- `StateSetValue`: derives `StateSetValue` for unit-only enums.
- `Register`: derives `Register` for metric container structs (supports `#[register(rename = "...")]`,
  `#[register(unit = "...")]` / `#[register(unit(Unit))]`, `#[register(help = "...")]`,
  `#[register(subsystem = "...")]`, `#[register(flatten)]`, and `#[register(skip)]`).

## License

Licensed under the Apache License, Version 2.0: <http://www.apache.org/licenses/LICENSE-2.0>
