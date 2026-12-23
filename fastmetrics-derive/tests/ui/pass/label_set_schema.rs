use fastmetrics_derive::LabelSetSchema;

#[derive(Clone, Eq, PartialEq, Hash, LabelSetSchema)]
struct Labels {
    #[label(rename = "method")]
    method: &'static str,

    #[label(flatten)]
    inner: InnerLabels,

    #[label(skip)]
    _skip: u64,
}

#[derive(Clone, Eq, PartialEq, Hash, LabelSetSchema)]
struct InnerLabels {
    region: &'static str,
}

#[derive(LabelSetSchema)]
struct EmptyLabels {
    #[label(skip)]
    _skip: u64,
}

#[derive(LabelSetSchema)]
struct GenericLabels<T: fastmetrics::raw::LabelSetSchema> {
    base: &'static str,
    #[label(flatten)]
    extra: T,
}

fn main() {
    // This just verifies compilation succeeds.
    let _labels = Labels { method: "GET", inner: InnerLabels { region: "us-east-1" }, _skip: 42 };
    let _empty = EmptyLabels { _skip: 0 };
    let _generic = GenericLabels { base: "v", extra: InnerLabels { region: "us-east-1" } };
    <Labels as fastmetrics::raw::LabelSetSchema>::for_each_name(&mut |_| {});
    <GenericLabels<InnerLabels> as fastmetrics::raw::LabelSetSchema>::for_each_name(&mut |_| {});
}
