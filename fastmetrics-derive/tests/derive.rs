use fastmetrics::{
    format::text::{self, TextProfile},
    metrics::{Counter, Family, Histogram, state_set::StateSetValue},
    registry::{LabelSetSchema, Register, Registry},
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
struct GenericLabels<T> {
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
        /// Type counter
        r#type: Counter,
        /// Match family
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

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE match counter
            # HELP match Match family
            match_total{type="in",match="ok"} 1
            # TYPE type counter
            # HELP type Type counter
            type_total 1
            # EOF
        "#}
    );

    metrics.r#match.clear();
    metrics
        .r#match
        .with_or_new(&RawLabels { r#type: RawValue::r#match, r#match: "ok2" }, |c| c.inc());
    output.clear();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE match counter
            # HELP match Match family
            match_total{type="match",match="ok2"} 1
            # TYPE type counter
            # HELP type Type counter
            type_total 1
            # EOF
        "#}
    );
}

#[test]
fn register_derive_does_not_require_register_trait_in_scope() {
    mod isolated {
        use fastmetrics::metrics::{counter::Counter, gauge::Gauge};

        #[derive(Default, fastmetrics_derive::Register)]
        pub struct Outer {
            /// Bytes processed
            #[register(unit = "bytes")]
            pub bytes: Counter,
            #[register(flatten)]
            pub flat: Flat,
            #[register(subsystem = "sub")]
            pub sub: Sub,
        }

        #[derive(Default, fastmetrics_derive::Register)]
        pub struct Flat {
            /// Flat gauge
            pub flat_gauge: Gauge,
        }

        #[derive(Default, fastmetrics_derive::Register)]
        pub struct Sub {
            /// Sub counter
            pub sub_counter: Counter,
        }
    }

    let mut registry = Registry::default();
    let metrics = isolated::Outer::default();
    metrics.register(&mut registry).unwrap();

    metrics.bytes.inc();
    metrics.flat.flat_gauge.set(7);
    metrics.sub.sub_counter.inc_by(3);

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE bytes_bytes counter
            # HELP bytes_bytes Bytes processed
            # UNIT bytes_bytes bytes
            bytes_bytes_total 1
            # TYPE flat_gauge gauge
            # HELP flat_gauge Flat gauge
            flat_gauge 7
            # TYPE sub_sub_counter counter
            # HELP sub_sub_counter Sub counter
            sub_sub_counter_total 3
            # EOF
        "#}
    );
}

#[test]
fn cfg_attributes_are_forwarded_across_all_derives() {
    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    enum CfgValue {
        #[cfg(test)]
        Active,
        #[cfg(not(test))]
        Disabled,
    }

    #[allow(dead_code)]
    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct CfgExtra {
        region: &'static str,
    }

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct CfgLabels {
        #[cfg(test)]
        status: CfgValue,
        #[cfg(not(test))]
        disabled: &'static str,
        #[cfg(not(test))]
        #[label(flatten)]
        disabled_extra: CfgExtra,
    }

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct AllDisabledLabels {
        #[cfg(not(test))]
        only: &'static str,
    }

    #[derive(Debug, PartialEq, StateSetValue)]
    enum CfgState {
        #[cfg(test)]
        Ready,
        #[cfg(not(test))]
        Disabled,
    }

    #[allow(dead_code)]
    #[derive(Default, Register)]
    struct CfgSub {
        /// Sub counter
        counter: Counter,
    }

    #[derive(Default, Register)]
    struct CfgMetrics {
        /// Active family
        #[cfg(test)]
        requests: Family<CfgLabels, Counter>,
        #[cfg(not(test))]
        disabled_counter: Counter,
        #[cfg(not(test))]
        #[register(subsystem = "disabled")]
        disabled_sub: CfgSub,
    }

    #[derive(Default, Register)]
    struct AllDisabledMetrics {
        #[cfg(not(test))]
        disabled_counter: Counter,
    }

    assert_eq!(collect_names::<CfgLabels>(), ["status"]);
    assert!(collect_names::<AllDisabledLabels>().is_empty());
    assert_eq!(CfgState::variants(), &[CfgState::Ready]);
    assert_eq!(CfgState::Ready.as_str(), "Ready");

    let mut registry = Registry::default();
    let metrics = CfgMetrics::default();
    metrics.register(&mut registry).unwrap();
    AllDisabledMetrics::default().register(&mut registry).unwrap();

    metrics
        .requests
        .with_or_new(&CfgLabels { status: CfgValue::Active }, |c| c.inc());

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE requests counter
            # HELP requests Active family
            requests_total{status="Active"} 1
            # EOF
        "#}
    );
}

#[test]
fn generic_structs_infer_field_trait_bounds() {
    use std::marker::PhantomData;

    #[derive(Clone, Eq, PartialEq, Hash)]
    struct NotALabel;

    mod visibility {
        #[derive(Clone, Eq, PartialEq, Hash, fastmetrics_derive::EncodeLabelValue)]
        struct PrivateInner(u16);

        #[derive(Clone, Eq, PartialEq, Hash, fastmetrics_derive::EncodeLabelValue)]
        pub struct PublicWrapper(PrivateInner);

        impl PublicWrapper {
            pub fn new(code: u16) -> Self {
                Self(PrivateInner(code))
            }
        }
    }

    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    struct GenericWrapper<T>(T);

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct GenericExtra<T> {
        region: T,
    }

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct GenericLabelSet<'a, V, E, Unused> {
        method: &'a str,
        code: V,
        optional: Option<V>,
        #[label(flatten)]
        extra: E,
        #[label(skip)]
        _marker: PhantomData<Unused>,
    }

    #[derive(Register)]
    struct GenericSub<M> {
        /// Sub metric
        inner: M,
    }

    #[derive(Register)]
    struct GenericMetrics<M, S, Unused> {
        /// Primary metric
        primary: M,
        #[register(subsystem = "sub")]
        sub: S,
        #[register(skip)]
        _marker: PhantomData<Unused>,
    }

    assert_eq!(
        collect_names::<GenericLabelSet<'_, GenericWrapper<u16>, GenericExtra<&str>, NotALabel>>(),
        ["method", "code", "optional", "region"]
    );

    let mut registry = Registry::default();
    let metrics = GenericMetrics::<
        Family<
            GenericLabelSet<
                'static,
                visibility::PublicWrapper,
                GenericExtra<&'static str>,
                NotALabel,
            >,
            Counter,
        >,
        GenericSub<Counter>,
        NotALabel,
    > {
        primary: Family::default(),
        sub: GenericSub { inner: Counter::default() },
        _marker: PhantomData,
    };
    metrics.register(&mut registry).unwrap();

    metrics.primary.with_or_new(
        &GenericLabelSet {
            method: "GET",
            code: visibility::PublicWrapper::new(200),
            optional: None,
            extra: GenericExtra { region: "us" },
            _marker: PhantomData,
        },
        |c| c.inc(),
    );
    metrics.sub.inner.inc_by(5);

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE primary counter
            # HELP primary Primary metric
            primary_total{method="GET",code="200",region="us"} 1
            # TYPE sub_inner counter
            # HELP sub_inner Sub metric
            sub_inner_total 5
            # EOF
        "#}
    );
}

#[test]
fn const_and_lifetime_generic_structs_infer_conditional_bounds() {
    use fastmetrics::encoder::LabelValueEncoder;

    #[derive(Clone, Eq, PartialEq, Hash)]
    struct ConstInner<const N: usize>;

    impl fastmetrics::encoder::EncodeLabelValue for ConstInner<1> {
        fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> fastmetrics::error::Result<()> {
            encoder.encode_str("one")
        }
    }

    #[derive(Clone, Eq, PartialEq, Hash)]
    struct StaticOnly<'a>(&'a str);

    impl fastmetrics::encoder::EncodeLabelValue for StaticOnly<'static> {
        fn encode(&self, encoder: &mut dyn LabelValueEncoder) -> fastmetrics::error::Result<()> {
            encoder.encode_str(self.0)
        }
    }

    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    struct ConstWrapper<const N: usize>(ConstInner<N>);

    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    struct LifetimeWrapper<'a>(StaticOnly<'a>);

    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct ConditionalLabels<'a, const N: usize> {
        num: ConstWrapper<N>,
        tag: LifetimeWrapper<'a>,
    }

    let mut registry = Registry::default();
    let family = Family::<ConditionalLabels<'static, 1>, Counter>::default();
    registry.register("cond", "Conditional", family.clone()).unwrap();
    family.with_or_new(
        &ConditionalLabels {
            num: ConstWrapper(ConstInner::<1>),
            tag: LifetimeWrapper(StaticOnly("ok")),
        },
        |c| c.inc(),
    );

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE cond counter
            # HELP cond Conditional
            cond_total{num="one",tag="ok"} 1
            # EOF
        "#}
    );
}

#[test]
fn deprecated_types_derive_without_warnings_and_doc_comments_trim_whitespace() {
    #[deprecated(note = "test deprecation")]
    #[derive(Clone, Eq, PartialEq, Hash, EncodeLabelValue)]
    enum OldValue {
        V1,
    }

    #[deprecated(note = "test deprecation")]
    #[derive(Clone, Eq, PartialEq, Hash, LabelSet)]
    struct OldLabels {
        v: &'static str,
    }

    #[deprecated(note = "test deprecation")]
    #[derive(Debug, PartialEq, StateSetValue)]
    enum OldState {
        On,
    }

    #[deprecated(note = "test deprecation")]
    #[derive(Default, Register)]
    struct OldMetrics {
        /// Line "one" with \slash   
        ///   Line two  
        requests: Counter,
    }

    #[allow(deprecated)]
    {
        assert_eq!(collect_names::<OldLabels>(), ["v"]);
        assert_eq!(OldState::variants(), &[OldState::On]);
        let _val = OldValue::V1;

        let mut registry = Registry::default();
        let metrics = OldMetrics::default();
        metrics.register(&mut registry).unwrap();
        metrics.requests.inc();

        let mut output = String::new();
        text::encode(&mut output, &registry, TextProfile::default()).unwrap();
        assert_eq!(
            output,
            indoc::indoc! {r#"
                # TYPE requests counter
                # HELP requests Line \"one\" with \\slash Line two
                requests_total 1
                # EOF
            "#}
        );
    }
}

#[test]
fn derive_fixed_cardinality_and_fixed_family_end_to_end() {
    use std::marker::PhantomData;

    use fastmetrics::metrics::{FixedFamily, family::FixedCardinality as FixedCardinalityTrait};
    use fastmetrics_derive::FixedCardinality;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, EncodeLabelValue, FixedCardinality)]
    enum Method {
        Get,
        Post,
        #[cfg(not(test))]
        DisabledVariant,
        Put,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, EncodeLabelValue, FixedCardinality)]
    enum StatusClass {
        Ok,
        Err,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, FixedCardinality)]
    struct UnitStruct;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, FixedCardinality)]
    struct EmptyNamed {}

    #[derive(Clone, Copy, Debug, PartialEq, Eq, FixedCardinality)]
    struct EmptyTuple();

    #[derive(Clone, Copy, Debug, PartialEq, Eq, FixedCardinality)]
    struct TuplePair<T>(T, bool);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, LabelSet, FixedCardinality)]
    struct ExtraLabels {
        cached: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, LabelSet, FixedCardinality)]
    struct HttpLabels<S, U> {
        #[label(rename = "http_method")]
        method: Method,
        status: S,
        error: Option<bool>,
        #[label(flatten)]
        extra: ExtraLabels,
        #[cfg(not(test))]
        disabled: bool,
        #[label(skip)]
        ignored_id: u64,
        #[label(skip)]
        ignored_flag: bool,
        #[label(skip)]
        _marker: PhantomData<U>,
    }

    fn assert_bijection<T: FixedCardinalityTrait + PartialEq + std::fmt::Debug>() {
        for idx in 0..T::CARDINALITY {
            let value = T::from_index(idx).expect("index within cardinality must reconstruct");
            assert_eq!(value.to_index(), idx);
        }
        assert!(T::from_index(T::CARDINALITY).is_none());
    }

    // Method has 3 active variants (DisabledVariant is cfg'd out under #[cfg(test)])
    assert_eq!(Method::CARDINALITY, 3);
    assert_bijection::<Method>();
    assert_eq!(UnitStruct::CARDINALITY, 1);
    assert_bijection::<UnitStruct>();
    assert_eq!(EmptyNamed::CARDINALITY, 1);
    assert_bijection::<EmptyNamed>();
    assert_eq!(EmptyTuple::CARDINALITY, 1);
    assert_bijection::<EmptyTuple>();
    assert_eq!(TuplePair::<Method>::CARDINALITY, 6);
    assert_bijection::<TuplePair<Method>>();

    #[derive(Debug, PartialEq, Eq)]
    struct NonDefault;
    type ConcreteLabels = HttpLabels<StatusClass, NonDefault>;
    // Skipped fields (ignored_id, ignored_flag, _marker) must not multiply cardinality.
    assert_eq!(ConcreteLabels::CARDINALITY, 3 * 2 * 3 * 2);
    assert_bijection::<ConcreteLabels>();

    // Distinct skipped field values map to the exact same slot.
    let a = ConcreteLabels {
        method: Method::Get,
        status: StatusClass::Ok,
        error: None,
        extra: ExtraLabels { cached: false },
        ignored_id: 1,
        ignored_flag: false,
        _marker: PhantomData,
    };
    let b = ConcreteLabels {
        method: Method::Get,
        status: StatusClass::Ok,
        error: None,
        extra: ExtraLabels { cached: false },
        ignored_id: 99,
        ignored_flag: true,
        _marker: PhantomData,
    };
    assert_eq!(a.to_index(), b.to_index());

    let mut registry = Registry::default();
    let family = FixedFamily::<ConcreteLabels, Counter>::default();
    registry
        .register("http_requests", "Total HTTP requests", family.clone())
        .unwrap();

    family
        .get_or_new(&HttpLabels {
            method: Method::Put,
            status: StatusClass::Err,
            error: Some(true),
            extra: ExtraLabels { cached: true },
            ignored_id: 42,
            ignored_flag: true,
            _marker: PhantomData,
        })
        .inc_by(7);
    family.get_or_new(&a).inc();
    family.get_or_new(&b).inc();

    let mut output = String::new();
    text::encode(&mut output, &registry, TextProfile::default()).unwrap();
    assert_eq!(
        output,
        indoc::indoc! {r#"
            # TYPE http_requests counter
            # HELP http_requests Total HTTP requests
            http_requests_total{http_method="Get",status="Ok",cached="false"} 2
            http_requests_total{http_method="Put",status="Err",error="true",cached="true"} 7
            # EOF
        "#}
    );
}
