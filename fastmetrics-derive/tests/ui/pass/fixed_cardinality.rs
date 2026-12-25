use std::marker::PhantomData;

use fastmetrics_derive::{EncodeLabelValue, FixedCardinality, LabelSet};

#[derive(Clone, Copy, EncodeLabelValue, FixedCardinality)]
enum Method {
    Get,
    Post,
}

#[derive(Clone, Copy, FixedCardinality)]
struct UnitMarker;

#[derive(Clone, Copy, FixedCardinality)]
struct Wrapper<T>(T);

#[derive(Clone, Copy, LabelSet, FixedCardinality)]
struct HttpLabels<T> {
    #[label(rename = "http_method")]
    method: Method,
    extra: Wrapper<T>,
    error: Option<bool>,
    #[label(skip)]
    _ignored: u64,
    #[label(skip)]
    _marker: PhantomData<u8>,
}

fn main() {
    let _labels = HttpLabels {
        method: Method::Get,
        extra: Wrapper(true),
        error: None,
        _ignored: 123,
        _marker: PhantomData,
    };
    let _unit = UnitMarker;
}
