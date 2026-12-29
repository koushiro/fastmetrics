//! Metric registration, organization, and schema metadata contracts.
//!
//! The [`Registry`] is the central container holding all registered metrics in an application.
//! It supports hierarchical naming via namespaces and subsystems, scoped constant labels,
//! configurable [`NameRule`] validation, and an optional process-wide global registry.
//!
//! This module also defines the metadata, schema, and read-only scrape traits/types:
//!
//! - [`Metric`], [`TypedMetric`], [`MetricType`], [`Unit`]: metric type and unit contracts
//! - [`LabelSetSchema`], [`MetricLabelSet`]: compile-time/registration-time label schema validation
//! - [`Register`]: batch registration for metric structs (also derivable via `#[derive(Register)]`)
//! - [`Registry::scrape`], [`ScrapeView`], [`MetricEntry`]: read-only traversal for built-in and
//!   custom exposition formats
//!
//! See [`Registry`] for more details.

mod global;
mod label_set;
mod register;
pub(crate) mod scrape;
mod types;
mod unit;
mod validate;

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    fmt,
    sync::Arc,
};

pub(crate) use self::validate::{is_legacy_label_name, is_legacy_metric_name};
pub use self::{
    global::*,
    label_set::*,
    register::*,
    scrape::{ScrapeIter, ScrapeView},
    types::*,
    unit::*,
    validate::NameRule,
};
use crate::{
    encoder::{BUCKET_LABEL, EncodeMetric, QUANTILE_LABEL},
    error::{Error, Result},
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
/// #     metrics::{Counter, Gauge},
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
/// assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);
///
/// // Register metrics into the registry
/// let uptime_seconds = <Gauge>::default();
/// registry.register("uptime_seconds", "Application uptime", uptime_seconds.clone())?;
///
/// // Register metrics under a `database` subsystem
/// registry.with_subsystem("database", |db| {
///     assert_eq!(db.namespace(), Some("myapp_database"));
///     assert_eq!(db.const_labels(), [("env".into(), "prod".into())]);
///
///     let db_connections = <Gauge>::default();
///     db.register("connections", "Active database connections", db_connections.clone())?;
///
///     // Nest a `mysql` subsystem and attach additional constant labels
///     db.with_subsystem("mysql", |mysql| {
///         mysql.with_const_labels([("engine", "innodb")], |mysql| {
///             assert_eq!(mysql.namespace(), Some("myapp_database_mysql"));
///             assert_eq!(
///                 mysql.const_labels(),
///                 [("env".into(), "prod".into()), ("engine".into(), "innodb".into())],
///             );
///
///             let mysql_queries = <Counter>::default();
///             mysql.register("queries", "Total MySQL queries", mysql_queries.clone())?;
///             Ok(())
///         })
///     })
/// })?;
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
pub struct Registry {
    namespace: Option<Cow<'static, str>>,
    name_rule: NameRule,
    const_labels: ConstLabels,

    // mapping: [namespace_]name[_unit] => metric entry
    metrics: BTreeMap<Cow<'static, str>, MetricEntry>,
    // mapping: claimed name => [namespace_]name[_unit]
    claimed_names: HashMap<Cow<'static, str>, Cow<'static, str>>,
}

impl fmt::Debug for Registry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registry")
            .field("namespace", &self.namespace)
            .field("name_rule", &self.name_rule)
            .field("const_labels", &self.const_labels)
            .field("metrics", &self.metrics)
            .finish()
    }
}

type ConstLabels = Arc<[(Cow<'static, str>, Cow<'static, str>)]>;

/// A read-only entry for a metric family registered in a [`Registry`].
///
/// Entries are exposed to exposition encoders through [`Registry::scrape`] and [`ScrapeView`].
pub struct MetricEntry {
    help: Cow<'static, str>,
    metric_type: MetricType,
    unit: Option<Unit>,
    const_labels: ConstLabels,
    metric: Box<dyn EncodeMetric + 'static>,
}

impl fmt::Debug for MetricEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MetricEntry")
            .field("metric_type", &self.metric_type)
            .field("unit", &self.unit)
            .field("help", &self.help)
            .field("const_labels", &self.const_labels)
            .finish_non_exhaustive()
    }
}

impl MetricEntry {
    /// Returns the raw UTF-8 help text for this metric family.
    #[inline]
    pub fn help(&self) -> &str {
        self.help.as_ref()
    }

    /// Returns the [`MetricType`] of this metric family.
    #[inline]
    pub const fn metric_type(&self) -> MetricType {
        self.metric_type
    }

    /// Returns the optional [`Unit`] associated with this metric family.
    #[inline]
    pub fn unit(&self) -> Option<&Unit> {
        self.unit.as_ref()
    }

    /// Returns the constant labels attached to this metric family.
    #[inline]
    pub fn const_labels(&self) -> &[(Cow<'static, str>, Cow<'static, str>)] {
        self.const_labels.as_ref()
    }

    /// Returns the metric instance to encode for this family.
    #[inline]
    pub fn metric(&self) -> &dyn EncodeMetric {
        self.metric.as_ref()
    }
}

/// A builder for constructing [`Registry`] instances with custom configuration.
#[derive(Clone, Debug, Default)]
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

    /// Returns the constant labels of [`Registry`].
    pub fn const_labels(&self) -> &[(Cow<'static, str>, Cow<'static, str>)] {
        &self.const_labels
    }

    /// Returns the configured register-time name rule.
    pub fn name_rule(&self) -> NameRule {
        self.name_rule
    }

    /// Returns the number of registered metric families in this [`Registry`].
    #[inline]
    pub fn len(&self) -> usize {
        self.metrics.len()
    }

    /// Returns `true` if no metric families are registered in this [`Registry`].
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.metrics.is_empty()
    }

    /// Runs `f` within a scrape scope, providing read-only access to all registered metric
    /// families in deterministic alphabetical order.
    ///
    /// Both built-in exposition encoders ([`crate::format::text::encode`],
    /// `crate::format::protobuf::encode`) and custom format implementations should traverse a
    /// [`Registry`] through this method so scrape-scoped samplers (such as
    /// [`crate::metrics::LazyGroup`]) share a single snapshot for the duration of the scrape.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     metrics::Counter,
    /// #     registry::{MetricType, Registry},
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::default();
    /// registry.register("requests", "Total requests", <Counter>::default())?;
    ///
    /// let names: Vec<(String, MetricType)> = registry.scrape(|view| {
    ///     view.iter()
    ///         .map(|(name, entry)| (name.to_owned(), entry.metric_type()))
    ///         .collect()
    /// });
    /// assert_eq!(names, vec![("requests".to_owned(), MetricType::Counter)]);
    /// # Ok(())
    /// # }
    /// ```
    #[inline]
    pub fn scrape<R>(&self, f: impl FnOnce(ScrapeView<'_>) -> R) -> R {
        scrape::with_scope(|| f(ScrapeView::new(self)))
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
    /// #     metrics::Counter,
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
    /// #     error::Result,
    /// #     metrics::Histogram,
    /// #     registry::{Registry, Unit},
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
    /// #     metrics::{Counter, Histogram},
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
        // 1. Validate metric metadata (name and unit)
        let name: Cow<'static, str> = name.into();
        validate_metric_name_with_rule(&name, self.namespace().is_none(), self.name_rule)
            .map_err(|err| Error::invalid(err.to_string()).with_context("metric", &name))?;

        let help = help.into();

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
        let mut validation_error = None;
        <M::LabelSet as LabelSetSchema>::for_each_name(&mut |name| {
            if validation_error.is_some() {
                return;
            }

            if let Err(err) = validate_label_name_with_rule(name, self.name_rule) {
                validation_error =
                    Some(Error::invalid(err.to_string()).with_context("label", name));
                return;
            }

            if let Some(reason) = reserved_label_reason(name) {
                validation_error = Some(Error::invalid(reason).with_context("label", name));
                return;
            }

            if const_label_names.contains(name) {
                validation_error = Some(
                    Error::invalid("label name conflicts with a constant label")
                        .with_context("label", name),
                );
                return;
            }

            if !variable_label_names.insert(name.to_owned()) {
                validation_error = Some(
                    Error::invalid("duplicate label name in variable labels")
                        .with_context("label", name),
                );
            }
        });
        if let Some(err) = validation_error {
            return Err(err);
        }

        // 3. Build canonical family name and check name / sample-suffix collisions
        let family_name = build_family_name(self.namespace(), name, unit.as_ref());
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
        for claimed_name in claimed {
            self.claimed_names.insert(claimed_name, family_name.clone());
        }
        self.metrics.insert(
            family_name,
            MetricEntry {
                help,
                metric_type,
                unit,
                const_labels: self.const_labels.clone(),
                metric: Box::new(metric),
            },
        );
        Ok(self)
    }
}

// scoped subsystem and constant labels
impl Registry {
    /// Runs `f` with a subsystem prefix appended to the registry's namespace.
    ///
    /// Metrics registered inside `f` inherit the extended namespace and the current constant
    /// labels. When `f` returns (or unwinds), the previous namespace is automatically restored.
    ///
    /// # Note
    ///
    /// The subsystem name cannot be an empty string and must satisfy the configured metric name
    /// rules.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::builder()
    ///     .with_namespace("myapp")
    ///     .with_const_labels([("env", "prod")])
    ///     .build()?;
    ///
    /// registry.with_subsystem("subsystem1", |sub1| {
    ///     assert_eq!(sub1.namespace(), Some("myapp_subsystem1"));
    ///     assert_eq!(sub1.const_labels(), [("env".into(), "prod".into())]);
    ///
    ///     sub1.with_subsystem("subsystem2", |sub2| {
    ///         assert_eq!(sub2.namespace(), Some("myapp_subsystem1_subsystem2"));
    ///         assert_eq!(sub2.const_labels(), [("env".into(), "prod".into())]);
    ///         Ok(())
    ///     })
    /// })?;
    ///
    /// assert_eq!(registry.namespace(), Some("myapp"));
    /// # Ok(())
    /// # }
    /// ```
    pub fn with_subsystem<R>(
        &mut self,
        name: impl Into<Cow<'static, str>>,
        f: impl FnOnce(&mut Self) -> Result<R>,
    ) -> Result<R> {
        let name: Cow<'static, str> = name.into();
        if name.is_empty() {
            return Err(Error::invalid("subsystem name cannot be an empty string"));
        }
        validate_metric_name_with_rule(&name, self.namespace.is_none(), self.name_rule)
            .map_err(|err| Error::invalid(err.to_string()).with_context("subsystem", &name))?;

        let full_namespace = match &self.namespace {
            Some(namespace) => Cow::Owned(format!("{namespace}_{name}")),
            None => name,
        };

        struct NamespaceGuard<'a> {
            registry: &'a mut Registry,
            prev_namespace: Option<Cow<'static, str>>,
        }

        impl Drop for NamespaceGuard<'_> {
            fn drop(&mut self) {
                self.registry.namespace = self.prev_namespace.take();
            }
        }

        let prev_namespace = self.namespace.replace(full_namespace);
        let guard = NamespaceGuard { registry: self, prev_namespace };
        f(guard.registry)
    }

    /// Runs `f` with additional constant labels merged into the registry's current constant labels.
    ///
    /// Parent constant labels are preserved; if a label name matches an existing parent constant
    /// label, the inner value overrides the parent's value for the duration of `f`. When `f`
    /// returns (or unwinds), the previous constant labels are automatically restored.
    ///
    /// # Example
    ///
    /// ```rust
    /// # use fastmetrics::{
    /// #     error::Result,
    /// #     registry::Registry,
    /// # };
    /// #
    /// # fn main() -> Result<()> {
    /// let mut registry = Registry::builder()
    ///     .with_namespace("myapp")
    ///     .with_const_labels([("env", "dev"), ("region", "us-west")])
    ///     .build()?;
    ///
    /// registry.with_const_labels([("env", "prod"), ("service", "api")], |reg| {
    ///     assert_eq!(
    ///         reg.const_labels(),
    ///         [
    ///             ("env".into(), "prod".into()),
    ///             ("region".into(), "us-west".into()),
    ///             ("service".into(), "api".into()),
    ///         ]
    ///     );
    ///     Ok(())
    /// })?;
    ///
    /// assert_eq!(
    ///     registry.const_labels(),
    ///     [("env".into(), "dev".into()), ("region".into(), "us-west".into())]
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn with_const_labels<N, V, R>(
        &mut self,
        labels: impl IntoIterator<Item = (N, V)>,
        f: impl FnOnce(&mut Self) -> Result<R>,
    ) -> Result<R>
    where
        N: Into<Cow<'static, str>>,
        V: Into<Cow<'static, str>>,
    {
        let labels = labels
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect::<Vec<_>>();
        validate_const_labels_config(&labels, self.name_rule)?;

        let merged: ConstLabels = merge_const_labels(&self.const_labels, labels).into();

        struct ConstLabelsGuard<'a> {
            registry: &'a mut Registry,
            prev_const_labels: ConstLabels,
        }

        impl Drop for ConstLabelsGuard<'_> {
            fn drop(&mut self) {
                self.registry.const_labels = std::mem::take(&mut self.prev_const_labels);
            }
        }

        let prev_const_labels = std::mem::replace(&mut self.const_labels, merged);
        let guard = ConstLabelsGuard { registry: self, prev_const_labels };
        f(guard.registry)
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
                claimed.push(Cow::Owned(base.to_owned()));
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
    fn test_registry_with_subsystem() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "prod")])
            .build()?;
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);

        registry.with_subsystem("subsystem1", |sub1| {
            assert_eq!(sub1.namespace(), Some("myapp_subsystem1"));
            assert_eq!(sub1.const_labels(), [("env".into(), "prod".into())]);
            Ok(())
        })?;
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);

        registry.with_subsystem("subsystem2", |sub2| {
            assert_eq!(sub2.namespace(), Some("myapp_subsystem2"));
            assert_eq!(sub2.const_labels(), [("env".into(), "prod".into())]);
            Ok(())
        })?;

        registry.with_subsystem("subsystem1", |sub1| {
            sub1.with_subsystem("subsystem2", |nested| {
                assert_eq!(nested.namespace(), Some("myapp_subsystem1_subsystem2"));
                assert_eq!(nested.const_labels(), [("env".into(), "prod".into())]);
                Ok(())
            })
        })?;
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);

        // Restores namespace even when the closure returns an error
        let err = registry
            .with_subsystem("failing", |_| Err::<(), _>(Error::invalid("boom")))
            .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Invalid);
        assert_eq!(registry.namespace(), Some("myapp"));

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
    fn test_registry_with_const_labels_merge_and_override() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "dev"), ("region", "us-west")])
            .build()?;

        registry.with_subsystem("cache", |cache| {
            cache.with_const_labels([("env", "prod"), ("type", "redis")], |cache| {
                assert_eq!(cache.namespace(), Some("myapp_cache"));
                let labels = cache.const_labels();
                assert_eq!(labels.iter().filter(|(k, _)| k == "env").count(), 1);
                assert_eq!(labels.len(), 3);
                assert!(labels.iter().any(|(k, v)| k == "env" && v == "prod"));
                assert!(labels.iter().any(|(k, v)| k == "region" && v == "us-west"));
                assert!(labels.iter().any(|(k, v)| k == "type" && v == "redis"));
                cache.register("hits", "Cache hits", DummyCounter)?;
                Ok(())
            })
        })?;

        // Parent namespace and constant labels are restored
        assert_eq!(registry.namespace(), Some("myapp"));
        assert_eq!(
            registry.const_labels(),
            [("env".into(), "dev".into()), ("region".into(), "us-west".into())]
        );
        assert_eq!(
            registry.metrics["myapp_cache_hits"].const_labels(),
            [
                ("env".into(), "prod".into()),
                ("region".into(), "us-west".into()),
                ("type".into(), "redis".into()),
            ]
        );

        Ok(())
    }

    #[test]
    fn test_with_const_labels_validation_and_error_restore() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("myapp")
            .with_const_labels([("env", "prod")])
            .build()?;

        assert!(registry.with_const_labels([("1invalid", "value")], |_| Ok(())).is_err());
        assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);

        let err = registry
            .with_const_labels([("role", "primary")], |_| Err::<(), _>(Error::invalid("boom")))
            .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Invalid);
        assert_eq!(registry.const_labels(), [("env".into(), "prod".into())]);

        Ok(())
    }

    #[test]
    fn test_subsystem_accepts_numeric_segment() -> Result<()> {
        let mut registry = Registry::builder().with_namespace("myapp").build()?;

        registry.with_subsystem("123cache", |subsystem| {
            assert_eq!(subsystem.namespace(), Some("myapp_123cache"));
            subsystem.register("hits_total", "Total hits", DummyCounter)?;
            Ok(())
        })?;
        Ok(())
    }

    #[test]
    fn test_root_subsystem_requires_initial_char() {
        let mut registry = Registry::default();
        assert!(registry.with_subsystem("123cache", |_| Ok(())).is_err());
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
        let err = result.expect_err("expected duplicated error");
        assert_eq!(err.kind(), ErrorKind::Duplicated);
        assert_eq!(err.message(), "metric already exists");

        // Same name with a different metric type must also fail
        let result = registry.register("my_dummy_counter", "Gauge collision", DummyGauge);
        let err = result.expect_err("expected duplicated error");
        assert_eq!(err.kind(), ErrorKind::Duplicated);

        Ok(())
    }

    #[test]
    fn test_register_unit_suffix_collision() -> Result<()> {
        let mut registry = Registry::default();

        registry.register_with_unit("duration", "Duration", Unit::Seconds, DummyHistogram)?;
        let err = registry
            .register("duration_seconds", "Conflicting gauge", DummyGauge)
            .expect_err("expected unit suffix collision");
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

        // Reverse order: Counter `jobs_total` claims `jobs`, `jobs_total`, and `jobs_created`,
        // matching OpenMetrics family header normalization (`# TYPE jobs counter`).
        let mut registry = Registry::default();
        registry.register("jobs_total", "Jobs", DummyCounter)?;
        assert_eq!(
            registry.register("jobs", "Dup counter", DummyCounter).err().unwrap().kind(),
            ErrorKind::Duplicated
        );
        assert_eq!(
            registry.register("jobs", "Conflicting gauge", DummyGauge).err().unwrap().kind(),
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
        registry.with_subsystem("db", |db| {
            assert_eq!(
                db.register("conn", "Subsystem collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
            Ok(())
        })?;

        // Nested `a` -> `b` + `c` vs `a_b` + `c`
        registry.with_subsystem("a", |a| {
            a.with_subsystem("b", |b| {
                b.register("c", "Nested metric", DummyCounter)?;
                Ok(())
            })
        })?;
        registry.with_subsystem("a_b", |ab| {
            assert_eq!(
                ab.register("c", "Flat collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
            // Cross-subsystem sample suffix collision (`a_b_c_total`)
            assert_eq!(
                ab.register("c_total", "Suffix collision", DummyGauge).err().unwrap().kind(),
                ErrorKind::Duplicated
            );
            Ok(())
        })?;

        Ok(())
    }

    #[test]
    fn test_metrics_stored_in_global_alphabetical_order() -> Result<()> {
        let mut registry = Registry::default();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);

        registry.register("z_root", "Z", DummyGauge)?;
        registry.with_subsystem("m_sub", |sub| {
            sub.register("b_metric", "B", DummyGauge)?;
            sub.register("a_metric", "A", DummyGauge)?;
            Ok(())
        })?;
        registry.register("a_root", "A", DummyGauge)?;

        assert!(!registry.is_empty());
        assert_eq!(registry.len(), 4);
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

    #[test]
    fn test_registry_scrape_view_and_metric_entry() -> Result<()> {
        let mut registry = Registry::builder()
            .with_namespace("app")
            .with_name_rule(NameRule::Utf8)
            .with_const_labels([("env", "prod")])
            .build()?;

        registry.register("z_gauge", "Z help", DummyGauge)?;
        registry.register_with_unit("a_lat", "Latency help", Unit::Seconds, DummyHistogram)?;

        registry.scrape(|view| {
            assert_eq!(view.name_rule(), NameRule::Utf8);
            assert_eq!(view.len(), 2);
            assert!(!view.is_empty());

            // Multi-pass iteration yields identical deterministic alphabetical order
            let first_pass: Vec<(&str, &str, MetricType, Option<&str>)> = view
                .iter()
                .map(|(name, entry)| {
                    assert_eq!(entry.const_labels(), &[("env".into(), "prod".into())]);
                    assert!(!entry.metric().is_empty());
                    (name, entry.help(), entry.metric_type(), entry.unit().map(Unit::as_str))
                })
                .collect();
            let second_pass: Vec<&str> = view.into_iter().map(|(name, _)| name).collect();

            assert_eq!(
                first_pass,
                vec![
                    ("app_a_lat_seconds", "Latency help", MetricType::Histogram, Some("seconds")),
                    ("app_z_gauge", "Z help", MetricType::Gauge, None),
                ]
            );
            assert_eq!(second_pass, vec!["app_a_lat_seconds", "app_z_gauge"]);
        });

        Ok(())
    }
}
