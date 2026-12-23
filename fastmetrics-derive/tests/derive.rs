use fastmetrics::{
    format::text::{self, TextProfile},
    metrics::{counter::Counter, family::Family, histogram::Histogram, state_set::StateSetValue},
    raw::LabelSetSchema,
    registry::{Register, Registry},
};
use fastmetrics_derive::{
    EncodeLabelSet, EncodeLabelValue, LabelSet, LabelSetSchema, Register, StateSetValue,
};

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct InnerLabels {
    region: &'static str,
}

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct Labels {
    #[label(rename = "op")]
    operation: &'static str,
    #[label(flatten)]
    inner: InnerLabels,
    #[label(skip)]
    _skip: u64,
}

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct EmptyLabels {
    #[label(skip)]
    _skip: u64,
}

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct GenericLabels<T: LabelSetSchema> {
    base: &'static str,
    #[label(flatten)]
    extra: T,
}

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct ExtraA {
    a: &'static str,
}

#[allow(dead_code)]
#[derive(LabelSetSchema)]
struct ExtraB {
    b: &'static str,
}

fn collect_names<T: LabelSetSchema>() -> Vec<String> {
    let mut names = Vec::new();
    T::for_each_name(&mut |name| names.push(name.to_owned()));
    names
}

#[test]
fn for_each_name_handles_rename_flatten_skip_and_generic_monomorphizations() {
    assert_eq!(collect_names::<()>(), Vec::<String>::new());
    assert_eq!(collect_names::<Labels>(), ["op", "region"]);
    assert_eq!(collect_names::<EmptyLabels>(), Vec::<String>::new());
    // Generic monomorphizations must not share schema state.
    assert_eq!(collect_names::<GenericLabels<ExtraA>>(), ["base", "a"]);
    assert_eq!(collect_names::<GenericLabels<ExtraB>>(), ["base", "b"]);
}

#[test]
fn registry_validates_visited_label_names() {
    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct DuplicateLabels {
        a: &'static str,
        #[label(rename = "a")]
        b: &'static str,
    }

    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelSet, LabelSetSchema)]
    struct ReservedHistogramLabels {
        le: &'static str,
    }

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct ConstConflictLabels {
        env: &'static str,
    }

    let mut registry = Registry::builder().with_const_labels([("env", "prod")]).build().unwrap();

    let dup = Family::<DuplicateLabels, Counter>::default();
    assert!(registry.register("dup", "help", dup).is_err());

    let reserved = Family::<ReservedHistogramLabels, Histogram>::new(|| Histogram::new([1.0]));
    assert!(registry.register("latency", "help", reserved).is_err());

    let conflict = Family::<ConstConflictLabels, Counter>::default();
    assert!(registry.register("conflict", "help", conflict).is_err());
}

#[test]
fn raw_identifiers_strip_prefix_across_all_derives() {
    #[allow(non_camel_case_types)]
    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    enum RawValue {
        r#in,
        r#match,
    }

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct RawLabels {
        r#type: RawValue,
        r#match: &'static str,
    }

    #[allow(non_camel_case_types)]
    #[derive(PartialEq, StateSetValue)]
    enum RawState {
        r#async,
        r#await,
    }

    #[derive(Default, Register)]
    struct RawMetrics {
        r#type: Counter,
        r#match: Family<RawLabels, Counter>,
    }

    assert_eq!(collect_names::<RawLabels>(), ["type", "match"]);
    assert_eq!(RawState::r#async.as_str(), "async");
    assert_eq!(RawState::r#await.as_str(), "await");

    let mut registry = Registry::default();
    let metrics = RawMetrics::default();
    metrics.register(&mut registry).unwrap();

    metrics.r#type.inc();
    metrics
        .r#match
        .with_or_new(&RawLabels { r#type: RawValue::r#in, r#match: "ok" }, |c| c.inc());
    metrics
        .r#match
        .with_or_new(&RawLabels { r#type: RawValue::r#match, r#match: "ok2" }, |c| c.inc());

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert!(output.contains("type_total 1\n"), "unexpected output:\n{output}");
    assert!(
        output.contains(r#"match_total{type="in",match="ok"} 1"#),
        "unexpected output:\n{output}"
    );
    assert!(
        output.contains(r#"match_total{type="match",match="ok2"} 1"#),
        "unexpected output:\n{output}"
    );
}
