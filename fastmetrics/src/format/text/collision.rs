use std::collections::HashMap;

use super::{
    config::ProfileConfig,
    names::{counter_created_base_name, escape_metric_name},
};
use crate::{
    error::{Error, Result},
    raw::MetricType,
    registry::Registry,
};

#[derive(Clone, Copy)]
struct Entry {
    escaped_start: usize,
    canonical_start: usize,
    canonical_end: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Checkpoint {
    arena_len: usize,
    entries_len: usize,
}

/// Reusable arena-backed tracker for detecting escaped label-name collisions within a label scope.
#[derive(Default)]
pub(super) struct LabelTracker {
    arena: String,
    entries: Vec<Entry>,
}

impl LabelTracker {
    #[inline]
    pub(super) fn clear(&mut self) {
        self.arena.clear();
        self.entries.clear();
    }

    #[inline]
    pub(super) fn checkpoint(&self) -> Checkpoint {
        Checkpoint { arena_len: self.arena.len(), entries_len: self.entries.len() }
    }

    #[inline]
    pub(super) fn rollback(&mut self, checkpoint: Checkpoint) {
        self.arena.truncate(checkpoint.arena_len);
        self.entries.truncate(checkpoint.entries_len);
    }

    #[inline]
    pub(super) fn find(&self, escaped: &str) -> Option<&str> {
        for entry in &self.entries {
            if &self.arena[entry.escaped_start..entry.canonical_start] == escaped {
                return Some(&self.arena[entry.canonical_start..entry.canonical_end]);
            }
        }
        None
    }

    pub(super) fn insert(&mut self, escaped: &str, canonical: &str) -> Result<()> {
        if let Some(existing) = self.find(escaped) {
            return Err(Error::duplicated("label names collide after escaping")
                .with_context("escaped_label", escaped)
                .with_context("existing_label", existing)
                .with_context("conflicting_label", canonical));
        }

        let escaped_start = self.arena.len();
        self.arena.push_str(escaped);
        let canonical_start = self.arena.len();
        self.arena.push_str(canonical);
        let canonical_end = self.arena.len();
        self.entries.push(Entry { escaped_start, canonical_start, canonical_end });
        Ok(())
    }
}

/// Checks that no two non-empty metric families or their emitted sample series collide after
/// lossy name escaping.
pub(super) fn check_family_names(registry: &Registry, config: ProfileConfig) -> Result<()> {
    let family_count = registry.metrics.len();
    // mapping: escaped metric family name => canonical metric family name
    let mut escaped_family_to_canonical: HashMap<String, &str> =
        HashMap::with_capacity(family_count);
    // mapping: emitted sample metric name => canonical metric family name
    let mut escaped_sample_to_canonical: HashMap<String, &str> =
        HashMap::with_capacity(family_count * 2);

    for (metric_name, entry) in &registry.metrics {
        if entry.metric.is_empty() {
            continue;
        }

        let canonical_name = metric_name.as_ref();
        let escaped_name = escape_metric_name(canonical_name, config.name_policy)?.into_owned();

        if let Some(&existing_name) = escaped_family_to_canonical.get(&escaped_name) {
            if existing_name != canonical_name {
                return Err(Error::duplicated("metric family names collide after escaping")
                    .with_context("escaped_metric", escaped_name)
                    .with_context("existing_metric", existing_name)
                    .with_context("conflicting_metric", canonical_name));
            }
        } else {
            escaped_family_to_canonical.insert(escaped_name.clone(), canonical_name);
        }

        check_escaped_sample_names(
            &mut escaped_sample_to_canonical,
            canonical_name,
            &escaped_name,
            entry.metadata.metric_type(),
            config,
        )?;
    }

    Ok(())
}

fn check_escaped_sample_names<'r>(
    seen: &mut HashMap<String, &'r str>,
    canonical_name: &'r str,
    escaped_name: &str,
    metric_type: MetricType,
    config: ProfileConfig,
) -> Result<()> {
    let mut record = |sample_name: String| -> Result<()> {
        if let Some(&existing_name) = seen.get(&sample_name) {
            if existing_name != canonical_name {
                return Err(Error::duplicated("metric sample names collide after escaping")
                    .with_context("sample_metric", &sample_name)
                    .with_context("existing_metric", existing_name)
                    .with_context("conflicting_metric", canonical_name));
            }
        } else {
            seen.insert(sample_name, canonical_name);
        }
        Ok(())
    };

    match metric_type {
        MetricType::Unknown | MetricType::Gauge | MetricType::StateSet => {
            record(escaped_name.to_owned())?;
        },
        MetricType::Info => {
            record(format!("{escaped_name}_info"))?;
        },
        MetricType::Counter => {
            if config.append_counter_total_suffix && !canonical_name.ends_with("_total") {
                record(format!("{escaped_name}_total"))?;
            } else {
                record(escaped_name.to_owned())?;
            }

            if config.emit_created_series {
                let base =
                    counter_created_base_name(canonical_name, escaped_name, config.name_policy)?;
                record(format!("{base}_created"))?;
            }
        },
        MetricType::Histogram => {
            record(format!("{escaped_name}_bucket"))?;
            record(format!("{escaped_name}_count"))?;
            record(format!("{escaped_name}_sum"))?;
            if config.emit_created_series {
                record(format!("{escaped_name}_created"))?;
            }
        },
        MetricType::GaugeHistogram => {
            record(format!("{escaped_name}_bucket"))?;
            record(format!("{escaped_name}_gcount"))?;
            record(format!("{escaped_name}_gsum"))?;
        },
        MetricType::Summary => {
            record(escaped_name.to_owned())?;
            record(format!("{escaped_name}_count"))?;
            record(format!("{escaped_name}_sum"))?;
            if config.emit_created_series {
                record(format!("{escaped_name}_created"))?;
            }
        },
    }
    Ok(())
}
