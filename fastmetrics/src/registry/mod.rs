//! Registry module provides functionality for metric collection and organization.
//!
//! The registry is the central component that holds all metrics in an application.
//! It supports organizing metrics hierarchically using namespaces and subsystems,
//! and allows attaching constant labels to groups of metrics.
//!
//! See [`Registry`] for more details.

mod global;
mod register;
mod validate;

use std::{
    borrow::Cow,
    collections::{
        BTreeMap, HashSet,
        hash_map::{self, HashMap},
    },
    ops::{Deref, DerefMut},
    sync::Arc,
};

pub(crate) use self::validate::{is_legacy_label_name, is_legacy_metric_name};
pub use self::{global::*, register::*, validate::NameRule};
pub use crate::raw::Unit;
use crate::{
    encoder::EncodeMetric,
    error::{Error, Result},
    raw::{
        LabelSetSchema, Metadata, MetricLabelSet, MetricType, TypedMetric, bucket::BUCKET_LABEL,
        quantile::QUANTILE_LABEL,
    },
    registry::validate::*,
};

/// Trait representing a metric that can be registered and encoded.
pub trait Metric: TypedMetric + MetricLabelSet + EncodeMetric + 'static {}
impl<T> Metric for T where T: TypedMetric + MetricLabelSet + EncodeMetric + 'static {}

/// A registry for collecting and organizing metrics.
///
/// The Registry type serves as a container for metrics and provides functionality to:
/// - Organize metrics using namespaces and subsystems
/// - Attach constant labels to groups of metrics
/// - Create hierarchical metric structures
/// - Register various types of metrics with optional units
///
/// # Namespaces and Subsystems
///
/// Metrics can be organized using:
/// - A namespace: top-level prefix for all metrics in the registry
/// - Subsystems: nested prefixes that create logical groupings
///
/// The final metric names will follow the pattern: `namespace_subsystem1_subsystem2_metric_name`.
///
/// # Example
///
/// ```rust
/// # use fastmetrics::{
/// #    error::Result,
/// #    metrics::{counter::Counter, gauge::Gauge},
/// #    registry::Registry,
/// # };
/// #
/// # fn main() -> Result<()> {
/// // Create a registry with a `myapp` namespace
/// let mut registry = Registry::builder()
///     .with_namespace("myapp")
///     .with_const_labels([("env", "prod")])
///     .build()?;
/// assert_eq!(registry.namespace(), Some("myapp"));
/// assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);
///
/// // Register metrics into the registry
/// let uptime_seconds = <Gauge>::default();
/// registry.register("uptime_seconds", "Application uptime", uptime_seconds.clone())?;
///
/// // Create a subsystem for database metrics
/// {
///     let mut db = registry.subsystem("database")?;
///     assert_eq!(db.namespace(), Some("myapp_database"));
///     assert_eq!(db.constant_labels(), [("env".into(), "prod".into())]);
///
///     // Register metrics into the database subsystem
///     let db_connections = <Gauge>::default();
///     db.register("connections", "Active database connections", db_connections.clone())?;
///
///     // Create a nested subsystem with additional constant labels
///     let mut mysql =
///         db.subsystem_builder("mysql").with_const_labels([("engine", "innodb")]).build()?;
///     assert_eq!(mysql.namespace(), Some("myapp_database_mysql"));
///     assert_eq!(
///         mysql.constant_labels(),
///         [("env".into(), "prod".into()), ("engine".into(), "innodb".into())],
///     );
///
///     // Register metrics into the mysql subsystem
///     let mysql_queries = <Counter>::default();
///     mysql.register("queries", "Total MySQL queries", mysql_queries.clone())?;
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
pub struct Registry {
    namespace: Option<Cow<'static, str>>,
    name_rule: NameRule,
    const_labels: ConstLabels,

    // mapping: [namespace_]name[_unit] => metric
    pub(crate) metrics: BTreeMap<Cow<'static, str>, RegisteredMetric>,
    // mapping: claimed name => [namespace_]name[_unit]
    claimed_names: HashMap<Cow<'static, str>, Cow<'static, str>>,
    // mapping: [namespace_]subsystem => subsystem constant labels
    subsystems: HashMap<Cow<'static, str>, ConstLabels>,
}

type ConstLabels = Arc<[(Cow<'static, str>, Cow<'static, str>)]>;

pub(crate) struct RegisteredMetric {
    pub(crate) metadata: Metadata,
    pub(crate) const_labels: ConstLabels,
    pub(crate) metric: Box<dyn EncodeMetric + 'static>,
}

/// A builder for constructing [`Registry`] instances with custom configuration.
#[derive(Default)]
pub struct RegistryBuilder {
    namespace: Option<Cow<'static, str>>,
    name_rule: NameRule,
    const_labels: Vec<(Cow<'static, str>, Cow<'static, str>)>,
}

impl RegistryBuilder {
    /// Sets a `namespace` prefix for all metrics in the [`Registry`].
    ///
    /// # Note
    ///
    /// The namespace cannot be an empty string and must satisfy the OpenMetrics metric name rules.
    pub fn with_namespace(mut self, namespace: impl Into<Cow<'static, str>>) -> Self {
        self.namespace = Some(namespace.into());
        self
    }

    /// Sets the metric/label name rule at registration time.
    ///
    /// Defaults to [`NameRule::Legacy`].
    pub fn with_name_rule(mut self, rule: NameRule) -> Self {
        self.name_rule = rule;
        self
    }

    /// Sets the `constant labels` that apply to all metrics in the [`Registry`].
    ///
    /// **NOTE**: constant labels are rarely used.
    pub fn with_const_labels<N, V>(mut self, labels: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: Into<Cow<'static, str>>,
        V: Into<Cow<'static, str>>,
    {
        self.const_labels = labels
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect::<Vec<_>>();
        self
    }

    /// Builds a [`Registry`] instance.
    ///
    /// # Errors
    ///
    /// Returns an error if the namespace or constant labels are invalid.
    pub fn build(self) -> Result<Registry> {
        let namespace = if let Some(namespace) = self.namespace {
            if namespace.is_empty() {
                return Err(Error::invalid("namespace cannot be an empty string"));
            }
            match validate_metric_name_with_rule(namespace.as_ref(), true, self.name_rule) {
                Ok(()) => Some(namespace),
                Err(err) => {
                    return Err(
                        Error::invalid(err.to_string()).with_context("namespace", namespace)
                    );
                },
            }
        } else {
            None
        };

        validate_const_labels_config(&self.const_labels, self.name_rule)?;

        Ok(Registry {
            namespace,
            name_rule: self.name_rule,
            const_labels: self.const_labels.into(),
            metrics: BTreeMap::new(),
            claimed_names: HashMap::new(),
            subsystems: HashMap::new(),
        })
    }
}

impl Registry {
    /// Creates a [`RegistryBuilder`] to build [`Registry`] instance.
    pub fn builder() -> RegistryBuilder {
        RegistryBuilder::default()
    }

    /// Returns the current `namespace` of [`Registry`].
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// Returns the `constant labels` of [`Registry`].
    pub fn constant_labels(&self) -> &[(Cow<'static, str>, Cow<'static, str>)] {
        &self.const_labels
    }

    /// Returns the configured register-time name rule.
    pub fn name_rule(&self) -> NameRule {
        self.name_rule
    }
}

// register
impl Registry {
    /// Registers a metric without a unit into [`Registry`].
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #    error::Result,
    /// #    metrics::counter::Counter,
    /// #    registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    ///
    /// let http_request_total = <Counter>::default();
    /// registry.register(
    ///     "http_request",
    ///     "Total number of HTTP requests",
    ///     http_request_total.clone()
    /// )?;
    /// // update the metric
    /// // ...
    /// # Ok(())
    /// # }
    /// ```
    pub fn register(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        help: impl Into<Cow<'static, str>>,
        metric: impl Metric,
    ) -> Result<&mut Self> {
        self.register_metric(name, help, None::<Unit>, metric)
    }

    /// Registers a metric with the specified unit into [`Registry`].
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #    error::Result,
    /// #     metrics::histogram::Histogram,
    /// #     raw::metadata::Unit,
    /// #     registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    ///
    /// let http_request_duration_seconds = Histogram::default();
    /// registry.register_with_unit(
    ///     "http_request_duration",
    ///     "Histogram of time spent during HTTP requests",
    ///     Unit::Seconds,
    ///     http_request_duration_seconds.clone()
    /// )?;
    /// // update the metric
    /// // ...
    /// # Ok(())
    /// # }
    /// ```
    pub fn register_with_unit(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        help: impl Into<Cow<'static, str>>,
        unit: impl Into<Unit>,
        metric: impl Metric,
    ) -> Result<&mut Self> {
        self.register_metric(name, help, Some(unit), metric)
    }

    /// Registers a metric with an optional unit into [`Registry`].
    ///
    /// This is the most flexible registration method that allows specifying an optional unit.
    /// Use [`Registry::register`] for metrics without units or [`Registry::register_with_unit`]
    /// for metrics with units unless you need the flexibility of optional units.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     metrics::{counter::Counter, histogram::Histogram},
    /// #     registry::{Registry, Unit},
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    ///
    /// // Register without a unit
    /// let counter = <Counter>::default();
    /// registry.register_metric("requests", "Total requests", None::<Unit>, counter)?;
    ///
    /// // Register with the unit
    /// let histogram = Histogram::default();
    /// registry.register_metric("duration", "Request duration", Some(Unit::Seconds), histogram)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn register_metric<M: Metric>(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        help: impl Into<Cow<'static, str>>,
        unit: Option<impl Into<Unit>>,
        metric: M,
    ) -> Result<&mut Self> {
        // 1. Validate metric metadata (name, help, and unit)
        let name: Cow<'static, str> = name.into();
        validate_metric_name_with_rule(&name, self.namespace().is_none(), self.name_rule)
            .map_err(|err| Error::invalid(err.to_string()).with_context("metric", &name))?;

        let help = help.into();
        validate_help_text(&help).map_err(|err| {
            Error::invalid(err.to_string())
                .with_context("metric", &name)
                .with_context("help", &help)
        })?;

        let unit = unit.map(Into::into);
        let metric_type = <M as TypedMetric>::TYPE;
        if let Some(unit) = unit.as_ref() {
            match metric_type {
                MetricType::StateSet | MetricType::Info | MetricType::Unknown => {
                    return Err(Error::invalid("metric must have an empty unit string")
                        .with_context("metric", name)
                        .with_context("type", metric_type)
                        .with_context("unit", unit.as_str()));
                },
                _ => {},
            }

            if let Unit::Other(unit) = unit {
                validate_unit(unit.as_ref()).map_err(|err| {
                    Error::invalid(err.to_string())
                        .with_context("metric", &name)
                        .with_context("unit", unit)
                })?;
            }
        }

        // 2. Validate constant and variable labels against reserved names and conflicts
        let reserved_label_reason = |name: &str| -> Option<String> {
            match metric_type {
                MetricType::Histogram | MetricType::GaugeHistogram if name == BUCKET_LABEL => {
                    Some(format!("label name '{name}' is reserved for '{metric_type}' type"))
                },
                MetricType::Summary if name == QUANTILE_LABEL => {
                    Some(format!("label name '{name}' is reserved for '{metric_type}' type"))
                },
                _ => None,
            }
        };

        let mut const_label_names = HashSet::new();
        for (name, _) in self.const_labels.iter() {
            if let Some(reason) = reserved_label_reason(name.as_ref()) {
                return Err(Error::invalid(reason).with_context("label", name));
            }
            const_label_names.insert(name.as_ref());
        }

        let mut variable_label_names = HashSet::new();
        if let Some(names) = <M::LabelSet as LabelSetSchema>::names() {
            for name in names.iter().copied() {
                if let Err(err) = validate_label_name_with_rule(name, self.name_rule) {
                    return Err(Error::invalid(err.to_string()).with_context("label", name));
                }

                if let Some(reason) = reserved_label_reason(name) {
                    return Err(Error::invalid(reason).with_context("label", name));
                }

                if const_label_names.contains(name) {
                    return Err(Error::invalid("label name conflicts with a constant label")
                        .with_context("label", name));
                }

                if !variable_label_names.insert(name) {
                    return Err(Error::invalid("duplicate label name in variable labels")
                        .with_context("label", name));
                }
            }
        }

        // 3. Build canonical family name and check name / sample-suffix collisions
        let family_name = build_family_name(self.namespace(), name.clone(), unit.as_ref());
        if self.metrics.contains_key(&family_name) {
            return Err(
                Error::duplicated("metric already exists").with_context("metric", family_name)
            );
        }

        let claimed = collect_claimed_names(family_name.clone(), metric_type);
        for claimed_name in &claimed {
            if let Some(existing_metric) = self.claimed_names.get(claimed_name) {
                return Err(Error::duplicated(
                    "metric name collides with an existing metric or sample suffix",
                )
                .with_context("metric", family_name)
                .with_context("existing_metric", existing_metric)
                .with_context("colliding_name", claimed_name));
            }
        }

        // 4. Commit claimed names and metric entry
        let metadata = Metadata::new(name, help, metric_type, unit);
        for claimed_name in claimed {
            self.claimed_names.insert(claimed_name, family_name.clone());
        }
        self.metrics.insert(
            family_name,
            RegisteredMetric {
                metadata,
                const_labels: Arc::clone(&self.const_labels),
                metric: Box::new(metric),
            },
        );
        Ok(self)
    }
}

// subsystem
impl Registry {
    /// Creates a subsystem to register metrics with a subsystem `name` (as a part of prefix).
    /// If the subsystem `name` already exists, the previous created subsystem will be returned.
    ///
    /// # Note
    ///
    /// The subsystem name cannot be an empty string and must satisfy the OpenMetrics metric name
    /// rules.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     registry::Registry
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::builder()
    ///     .with_namespace("myapp")
    ///     .with_const_labels([("env", "prod")])
    ///     .build()?;
    /// assert_eq!(registry.namespace(), Some("myapp"));
    /// assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);
    ///
    /// {
    ///     let subsystem1 = registry.subsystem("subsystem1")?;
    ///     assert_eq!(subsystem1.namespace(), Some("myapp_subsystem1"));
    ///     assert_eq!(subsystem1.constant_labels(), [("env".into(), "prod".into())]);
    /// }
    ///
    /// {
    ///     let subsystem2 = registry.subsystem("subsystem2")?;
    ///     assert_eq!(subsystem2.namespace(), Some("myapp_subsystem2"));
    ///     assert_eq!(subsystem2.constant_labels(), [("env".into(), "prod".into())]);
    /// }
    ///
    /// {
    ///     let mut subsystem1 = registry.subsystem("subsystem1")?;
    ///     let nested_subsystem = subsystem1.subsystem("subsystem2")?;
    ///     assert_eq!(nested_subsystem.namespace(), Some("myapp_subsystem1_subsystem2"));
    ///     assert_eq!(nested_subsystem.constant_labels(), [("env".into(), "prod".into())]);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn subsystem(&mut self, name: impl Into<Cow<'static, str>>) -> Result<SubsystemGuard<'_>> {
        self.subsystem_builder(name).build()
    }

    /// Creates a builder for constructing a subsystem with custom configuration.
    ///
    /// This method provides more flexibility than [`subsystem`](Registry::subsystem) by allowing
    /// you to configure additional properties like constant labels specific to the subsystem.
    ///
    /// # Note
    ///
    /// The subsystem name cannot be an empty string and must satisfy the OpenMetrics metric name
    /// rules.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     registry::Registry
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::builder()
    ///     .with_namespace("myapp")
    ///     .with_const_labels([("env", "prod")])
    ///     .build()?;
    ///
    /// let mut db = registry.subsystem("database")?;
    ///
    /// let mysql = db
    ///     .subsystem_builder("mysql")
    ///     .with_const_labels([("engine", "innodb")])
    ///     .build()?;
    ///
    /// assert_eq!(mysql.namespace(), Some("myapp_database_mysql"));
    /// assert_eq!(
    ///     mysql.constant_labels(),
    ///     [("env".into(), "prod".into()), ("engine".into(), "innodb".into())]
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn subsystem_builder(
        &mut self,
        name: impl Into<Cow<'static, str>>,
    ) -> RegistrySubsystemBuilder<'_> {
        let name = name.into();
        RegistrySubsystemBuilder::new(self, name)
    }
}

/// A scoped mutable handle to a [`Registry`] subsystem.
///
/// Returned by [`Registry::subsystem`] and [`RegistrySubsystemBuilder::build`].
///
/// Because [`Registry`] stores all metrics in a single flat table, entering a subsystem
/// temporarily swaps the registry's active `namespace` and `const_labels` in place instead of
/// allocating a nested child registry. While this guard is alive:
///
/// - It dereferences to [`Registry`] (`Deref` / `DerefMut`), so all registration methods and
///   [`Register::register`] work directly against it.
/// - It exclusively borrows the parent [`Registry`], preventing accidental registration under
///   the parent scope until the guard is dropped.
/// - Nested subsystems can be opened through this guard and unwind in LIFO order.
///
/// When the guard is dropped (including on early `?` error returns), its [`Drop`] implementation
/// automatically restores the previous `namespace` and `const_labels` on the parent [`Registry`].
/// To open a sibling subsystem or resume registering on the parent registry, end the guard's
/// scope or explicitly `drop(guard)` first.
pub struct SubsystemGuard<'a> {
    registry: &'a mut Registry,
    prev_namespace: Option<Cow<'static, str>>,
    prev_const_labels: ConstLabels,
}

impl Deref for SubsystemGuard<'_> {
    type Target = Registry;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.registry
    }
}

impl DerefMut for SubsystemGuard<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.registry
    }
}

impl Drop for SubsystemGuard<'_> {
    fn drop(&mut self) {
        self.registry.namespace = self.prev_namespace.take();
        self.registry.const_labels = std::mem::take(&mut self.prev_const_labels);
    }
}

/// A builder for constructing subsystems with custom configuration.
///
/// This builder allows you to create subsystems with additional constant labels
/// beyond those inherited from the parent registry. The subsystem will inherit
/// the parent's namespace and constant labels, with any additional labels specified
/// through this builder being merged in.
pub struct RegistrySubsystemBuilder<'a> {
    parent: &'a mut Registry,
    name: Cow<'static, str>,
    const_labels: Option<Vec<(Cow<'static, str>, Cow<'static, str>)>>,
}

impl<'a> RegistrySubsystemBuilder<'a> {
    fn new(parent: &'a mut Registry, name: Cow<'static, str>) -> RegistrySubsystemBuilder<'a> {
        Self { parent, name, const_labels: None }
    }

    /// Sets additional constant labels for the subsystem.
    ///
    /// These labels will be merged with the parent registry's constant labels.
    /// If there are any label key conflicts, the subsystem's labels will take precedence.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     registry::Registry
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::builder()
    ///     .with_namespace("myapp")
    ///     .with_const_labels([("env", "prod")])
    ///     .build()?;
    ///
    /// let subsystem = registry
    ///     .subsystem_builder("database")
    ///     .with_const_labels([("engine", "innodb"), ("instance", "primary")])
    ///     .build()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn with_const_labels<N, V>(mut self, labels: impl IntoIterator<Item = (N, V)>) -> Self
    where
        N: Into<Cow<'static, str>>,
        V: Into<Cow<'static, str>>,
    {
        let labels = labels
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect::<Vec<_>>();
        self.const_labels = Some(labels);
        self
    }

    /// Builds and returns a scoped [`SubsystemGuard`] for the subsystem.
    ///
    /// If a subsystem with the same namespace already exists, its previously configured constant
    /// labels are reused (or validated for equality if new constant labels are specified).
    ///
    /// The resulting subsystem will have:
    /// - A namespace combining the parent's namespace with the subsystem name
    /// - Constant labels merged from parent and subsystem-specific labels
    pub fn build(self) -> Result<SubsystemGuard<'a>> {
        let RegistrySubsystemBuilder { parent, name, const_labels } = self;

        // 1. Validate the subsystem name segment
        if name.is_empty() {
            return Err(Error::invalid("subsystem name cannot be an empty string"));
        }
        validate_metric_name_with_rule(&name, parent.namespace.is_none(), parent.name_rule)
            .map_err(|err| Error::invalid(err.to_string()).with_context("subsystem", &name))?;

        // 2. Resolve the full subsystem namespace prefix
        let full_namespace = match &parent.namespace {
            Some(namespace) => Cow::Owned(format!("{namespace}_{name}")),
            None => name.clone(),
        };

        // 3. Reuse or record the subsystem's effective constant labels
        let effective_const_labels = match parent.subsystems.entry(full_namespace.clone()) {
            hash_map::Entry::Occupied(entry) => match const_labels {
                None => Arc::clone(entry.get()),
                Some(subsystem_const_labels) => {
                    validate_const_labels_config(&subsystem_const_labels, parent.name_rule)?;

                    let merged = merge_const_labels(&parent.const_labels, subsystem_const_labels);

                    let existing_const_labels = entry.get();
                    if merged.as_slice() != existing_const_labels.as_ref() {
                        return Err(Error::invalid(
                            "subsystem already exists with different constant labels",
                        )
                        .with_context("subsystem", &name)
                        .with_context("existing_const_labels", format!("{existing_const_labels:?}"))
                        .with_context("requested_const_labels", format!("{merged:?}")));
                    }

                    Arc::clone(existing_const_labels)
                },
            },
            hash_map::Entry::Vacant(entry) => {
                let const_labels: ConstLabels = match const_labels {
                    Some(subsystem_const_labels) => {
                        validate_const_labels_config(&subsystem_const_labels, parent.name_rule)?;
                        merge_const_labels(&parent.const_labels, subsystem_const_labels).into()
                    },
                    None => Arc::clone(&parent.const_labels),
                };

                Arc::clone(entry.insert(const_labels))
            },
        };

        // 4. Swap active registry context in place; `SubsystemGuard::drop` restores previous values
        let prev_namespace = parent.namespace.replace(full_namespace);
        let prev_const_labels = std::mem::replace(&mut parent.const_labels, effective_const_labels);

        Ok(SubsystemGuard { registry: parent, prev_namespace, prev_const_labels })
    }
}

fn build_family_name(
    namespace: Option<&str>,
    name: Cow<'static, str>,
    unit: Option<&Unit>,
) -> Cow<'static, str> {
    match (namespace, unit) {
        (Some(namespace), Some(unit)) => {
            Cow::Owned(format!("{namespace}_{}_{}", name.as_ref(), unit.as_str()))
        },
        (Some(namespace), None) => Cow::Owned(format!("{namespace}_{}", name.as_ref())),
        (None, Some(unit)) => Cow::Owned(format!("{}_{}", name.as_ref(), unit.as_str())),
        (None, None) => name,
    }
}

fn collect_claimed_names(
    family_name: Cow<'static, str>,
    metric_type: MetricType,
) -> Vec<Cow<'static, str>> {
    let mut claimed = Vec::with_capacity(5);
    match metric_type {
        MetricType::Unknown | MetricType::Gauge | MetricType::StateSet => {},
        MetricType::Info => {
            claimed.push(Cow::Owned(format!("{family_name}_info")));
        },
        MetricType::Counter => {
            if let Some(base) = family_name.strip_suffix("_total")
                && !base.is_empty()
            {
                claimed.push(Cow::Owned(format!("{base}_created")));
            } else {
                if !family_name.ends_with("_total") {
                    claimed.push(Cow::Owned(format!("{family_name}_total")));
                }
                claimed.push(Cow::Owned(format!("{family_name}_created")));
            }
        },
        MetricType::Histogram => {
            claimed.push(Cow::Owned(format!("{family_name}_bucket")));
            claimed.push(Cow::Owned(format!("{family_name}_count")));
            claimed.push(Cow::Owned(format!("{family_name}_sum")));
            claimed.push(Cow::Owned(format!("{family_name}_created")));
        },
        MetricType::GaugeHistogram => {
            claimed.push(Cow::Owned(format!("{family_name}_bucket")));
            claimed.push(Cow::Owned(format!("{family_name}_gcount")));
            claimed.push(Cow::Owned(format!("{family_name}_gsum")));
        },
        MetricType::Summary => {
            claimed.push(Cow::Owned(format!("{family_name}_count")));
            claimed.push(Cow::Owned(format!("{family_name}_sum")));
            claimed.push(Cow::Owned(format!("{family_name}_created")));
        },
    }
    claimed.push(family_name);
    claimed
}

fn merge_const_labels(
    parent_labels: &[(Cow<'static, str>, Cow<'static, str>)],
    subsystem_const_labels: Vec<(Cow<'static, str>, Cow<'static, str>)>,
) -> Vec<(Cow<'static, str>, Cow<'static, str>)> {
    // If there are any label key conflicts,
    // the subsystem's labels will take precedence.
    let mut merged = parent_labels.to_vec();
    for (new_key, new_value) in subsystem_const_labels {
        if let Some(pos) = merged.iter().position(|(key, _)| key == &new_key) {
            merged[pos] = (new_key, new_value);
        } else {
            merged.push((new_key, new_value));
        }
    }
    merged
}

fn validate_const_labels_config(
    const_labels: &[(Cow<'static, str>, Cow<'static, str>)],
    name_rule: NameRule,
) -> Result<()> {
    let mut names = HashSet::new();

    for (name, _) in const_labels.iter() {
        validate_label_name_with_rule(name.as_ref(), name_rule)
            .map_err(|err| Error::invalid(err.to_string()).with_context("label", name))?;

        if !names.insert(name.clone()) {
            return Err(Error::invalid("duplicate label name in constant labels")
                .with_context("label", name));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{encoder::MetricEncoder, error::ErrorKind};

    #[test]
    fn test_registry_subsystem() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "prod")])
            .build()?;
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);

        {
            let subsystem1 = registry.subsystem("subsystem1")?;
            assert_eq!(subsystem1.namespace(), Some("myapp_subsystem1"));
            assert_eq!(subsystem1.constant_labels(), [("env".into(), "prod".into())]);
        }
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);

        {
            let subsystem2 = registry.subsystem("subsystem2")?;
            assert_eq!(subsystem2.namespace(), Some("myapp_subsystem2"));
            assert_eq!(subsystem2.constant_labels(), [("env".into(), "prod".into())]);
        }

        {
            let mut subsystem1 = registry.subsystem("subsystem1")?;
            let nested_subsystem = subsystem1.subsystem("subsystem2")?;
            assert_eq!(nested_subsystem.namespace(), Some("myapp_subsystem1_subsystem2"));
            assert_eq!(nested_subsystem.constant_labels(), [("env".into(), "prod".into())]);
        }
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);

        Ok(())
    }

    #[test]
    fn test_name_rule_default_is_legacy() {
        let registry = Registry::default();
        assert_eq!(registry.name_rule(), NameRule::Legacy);
    }

    #[test]
    fn test_legacy_mode_rejects_utf8_metric_name() {
        let mut registry = Registry::default();
        let result = registry.register("指标", "help", DummyCounter);
        assert!(result.is_err());
        if let Err(err) = result {
            assert_eq!(err.kind(), ErrorKind::Invalid);
        }
    }

    #[test]
    fn test_utf8_mode_accepts_utf8_names() -> Result<()> {
        let mut registry = Registry::builder()
            .with_name_rule(NameRule::Utf8)
            .with_const_labels([("标签", "值")])
            .build()?;

        registry.register("指标", "help", DummyCounter)?;
        Ok(())
    }

    #[test]
    fn test_registry_subsystem_with_const_labels() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "prod")])
            .build()?;
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.constant_labels(), [("env".into(), "prod".into())]);

        let subsystem1 = registry
            .subsystem_builder("subsystem1")
            .with_const_labels([("name", "value")])
            .build()?;
        assert_eq!(subsystem1.namespace(), Some("myapp_subsystem1"));
        assert_eq!(
            subsystem1.constant_labels(),
            [("env".into(), "prod".into()), ("name".into(), "value".into())]
        );

        Ok(())
    }

    #[test]
    fn test_subsystem_const_labels_override() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "dev"), ("region", "us-west")])
            .build()?;

        let subsystem = registry
            .subsystem_builder("cache")
            .with_const_labels([("env", "prod"), ("type", "redis")])
            .build()?;

        let labels = subsystem.constant_labels();

        assert_eq!(labels.iter().filter(|(k, _)| k == "env").count(), 1);
        assert_eq!(labels.len(), 3);

        assert!(labels.iter().any(|(k, v)| k == "env" && v == "prod"));
        assert!(labels.iter().any(|(k, v)| k == "region" && v == "us-west"));
        assert!(labels.iter().any(|(k, v)| k == "type" && v == "redis"));

        Ok(())
    }

    #[test]
    fn test_subsystem_const_labels_validation() -> Result<()> {
        let mut registry = Registry::builder().with_namespace("myapp").build()?;

        let result = registry
            .subsystem_builder("cache")
            .with_const_labels([("1invalid", "value")])
            .build();

        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn test_subsystem_const_labels_existing_behaviors() -> Result<()> {
        let mut registry = Registry::builder().with_namespace("myapp").build()?;
        registry
            .subsystem_builder("cache")
            .with_const_labels([("role", "primary")])
            .build()?;

        // Existing subsystem with invalid constant labels should error
        assert!(
            registry
                .subsystem_builder("cache")
                .with_const_labels([("1invalid", "value")])
                .build()
                .is_err()
        );

        // Existing subsystem with different constant labels should error
        assert!(
            registry
                .subsystem_builder("cache")
                .with_const_labels([("role", "secondary")])
                .build()
                .is_err()
        );

        // Same subsystem with identical constant labels should be reused
        assert!(
            registry
                .subsystem_builder("cache")
                .with_const_labels([("role", "primary")])
                .build()
                .is_ok()
        );

        // Re-entering existing subsystem via `subsystem()` preserves stored constant labels
        let reopened = registry.subsystem("cache")?;
        assert_eq!(reopened.constant_labels(), [("role".into(), "primary".into())]);

        Ok(())
    }

    #[test]
    fn test_subsystem_accepts_numeric_segment() -> Result<()> {
        let mut registry = Registry::builder().with_namespace("myapp").build()?;

        let mut subsystem = registry.subsystem("123cache")?;
        assert_eq!(subsystem.namespace(), Some("myapp_123cache"));

        assert!(subsystem.register("hits_total", "Total hits", DummyCounter).is_ok());
        Ok(())
    }

    #[test]
    fn test_root_subsystem_requires_initial_char() {
        let mut registry = Registry::default();
        assert!(registry.subsystem("123cache").is_err());
    }

    struct DummyMetric<const KIND: u8>;

    impl<const KIND: u8> TypedMetric for DummyMetric<KIND> {
        const TYPE: MetricType = match KIND {
            0 => MetricType::Unknown,
            1 => MetricType::Gauge,
            2 => MetricType::Counter,
            3 => MetricType::StateSet,
            4 => MetricType::Info,
            5 => MetricType::Histogram,
            6 => MetricType::GaugeHistogram,
            7 => MetricType::Summary,
            _ => MetricType::Unknown,
        };
    }

    impl<const KIND: u8> MetricLabelSet for DummyMetric<KIND> {
        type LabelSet = ();
    }

    impl<const KIND: u8> EncodeMetric for DummyMetric<KIND> {
        fn encode(&self, _encoder: &mut dyn MetricEncoder) -> Result<()> {
            Ok(())
        }
    }

    #[allow(non_upper_case_globals)]
    const DummyGauge: DummyMetric<1> = DummyMetric;
    #[allow(non_upper_case_globals)]
    const DummyCounter: DummyMetric<2> = DummyMetric;
    #[allow(non_upper_case_globals)]
    const DummyInfo: DummyMetric<4> = DummyMetric;
    #[allow(non_upper_case_globals)]
    const DummyHistogram: DummyMetric<5> = DummyMetric;
    #[allow(non_upper_case_globals)]
    const DummyGaugeHistogram: DummyMetric<6> = DummyMetric;

    #[test]
    fn test_register_same_metric() -> Result<()> {
        let mut registry = Registry::default();

        // Register first counter
        registry.register("my_dummy_counter", "", DummyCounter)?;

        // Try to register another counter with the same name and type - this will fail
        let result = registry.register("my_dummy_counter", "Another dummy counter", DummyCounter);
        let err = result.err().expect("expected duplicated error");
        assert_eq!(err.kind(), ErrorKind::Duplicated);
        assert_eq!(err.message(), "metric already exists");

        // Same name with a different metric type must also fail
        let result = registry.register("my_dummy_counter", "Gauge collision", DummyGauge);
        let err = result.err().expect("expected duplicated error");
        assert_eq!(err.kind(), ErrorKind::Duplicated);

        Ok(())
    }

    #[test]
    fn test_register_unit_suffix_collision() -> Result<()> {
        let mut registry = Registry::default();

        registry.register_with_unit("duration", "Duration", Unit::Seconds, DummyHistogram)?;
        let err = registry
            .register("duration_seconds", "Conflicting gauge", DummyGauge)
            .err()
            .expect("expected unit suffix collision");
        assert_eq!(err.kind(), ErrorKind::Duplicated);

        Ok(())
    }

    #[test]
    fn test_register_sample_suffix_collisions() -> Result<()> {
        // Counter `req` claims `req`, `req_total`, `req_created`
        let mut registry = Registry::default();
        registry.register("req", "Requests", DummyCounter)?;
        assert_eq!(
            registry.register("req_total", "Dup total", DummyCounter).err().unwrap().kind(),
            ErrorKind::Duplicated
        );
        assert_eq!(
            registry.register("req_total", "Gauge total", DummyGauge).err().unwrap().kind(),
            ErrorKind::Duplicated
        );
        assert_eq!(
            registry
                .register("req_created", "Gauge created", DummyGauge)
                .err()
                .unwrap()
                .kind(),
            ErrorKind::Duplicated
        );

        // Reverse order: Counter `jobs_total` claims `jobs_total` and `jobs_created`,
        // so Counter `jobs` collides, while Gauge `jobs` is distinct.
        let mut registry = Registry::default();
        registry.register("jobs_total", "Jobs", DummyCounter)?;
        assert_eq!(
            registry.register("jobs", "Dup counter", DummyCounter).err().unwrap().kind(),
            ErrorKind::Duplicated
        );
        assert_eq!(
            registry
                .register("jobs_created", "Dup created", DummyGauge)
                .err()
                .unwrap()
                .kind(),
            ErrorKind::Duplicated
        );
        registry.register("jobs", "Active jobs gauge", DummyGauge)?;

        // Histogram `lat` claims `_bucket`, `_count`, `_sum`, `_created`
        let mut registry = Registry::default();
        registry.register("lat", "Latency", DummyHistogram)?;
        for suffix in ["lat_bucket", "lat_count", "lat_sum", "lat_created"] {
            assert_eq!(
                registry.register(suffix, "Collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated,
                "expected collision for {suffix}"
            );
        }

        // Info `build` claims `build_info`
        let mut registry = Registry::default();
        registry.register("build", "Build info", DummyInfo)?;
        assert_eq!(
            registry.register("build_info", "Collision", DummyGauge).err().unwrap().kind(),
            ErrorKind::Duplicated
        );

        // GaugeHistogram `gh` claims `_bucket`, `_gcount`, `_gsum`
        let mut registry = Registry::default();
        registry.register("gh", "Gauge histogram", DummyGaugeHistogram)?;
        for suffix in ["gh_bucket", "gh_gcount", "gh_gsum"] {
            assert_eq!(
                registry.register(suffix, "Collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated,
                "expected collision for {suffix}"
            );
        }

        Ok(())
    }

    #[test]
    fn test_register_cross_subsystem_collisions() -> Result<()> {
        let mut registry = Registry::default();

        // Root `db_conn` vs subsystem `db` + metric `conn`
        registry.register("db_conn", "Root metric", DummyGauge)?;
        {
            let mut db = registry.subsystem("db")?;
            assert_eq!(
                db.register("conn", "Subsystem collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
        }

        // Nested `a` -> `b` + `c` vs `a_b` + `c`
        {
            let mut a = registry.subsystem("a")?;
            let mut b = a.subsystem("b")?;
            b.register("c", "Nested metric", DummyCounter)?;
        }
        {
            let mut ab = registry.subsystem("a_b")?;
            assert_eq!(
                ab.register("c", "Flat collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
            // Cross-subsystem sample suffix collision (`a_b_c_total`)
            assert_eq!(
                ab.register("c_total", "Suffix collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
        }

        Ok(())
    }

    #[test]
    fn test_metrics_stored_in_global_alphabetical_order() -> Result<()> {
        let mut registry = Registry::default();
        registry.register("z_root", "Z", DummyGauge)?;
        {
            let mut sub = registry.subsystem("m_sub")?;
            sub.register("b_metric", "B", DummyGauge)?;
            sub.register("a_metric", "A", DummyGauge)?;
        }
        registry.register("a_root", "A", DummyGauge)?;

        let names: Vec<&str> = registry.metrics.keys().map(Cow::as_ref).collect();
        assert_eq!(names, vec!["a_root", "m_sub_a_metric", "m_sub_b_metric", "z_root"]);

        Ok(())
    }

    #[test]
    fn test_custom_unit_accepts_metricname_chars() {
        let mut registry = Registry::default();

        assert!(
            registry
                .register_metric(
                    "custom_unit_metricname_chars",
                    "help",
                    Some(Unit::Other("foo:bar_123".into())),
                    DummyCounter,
                )
                .is_ok()
        );
    }
}
