use std::{borrow::Cow, fmt::Write as _};

use super::{
    EscapingScheme,
    config::{NamePolicy, ProfileConfig},
    write,
};
use crate::{
    error::{Error, Result},
    raw::MetricType,
    registry::{is_legacy_label_name, is_legacy_metric_name},
};

#[derive(Clone, Copy)]
enum NameKind {
    Metric,
    Label,
}

impl NameKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Metric => "metric",
            Self::Label => "label",
        }
    }

    fn is_legacy_name(self, name: &str) -> bool {
        match self {
            Self::Metric => is_legacy_metric_name(name, true),
            Self::Label => is_legacy_label_name(name),
        }
    }

    fn is_legacy_char(self, ch: char, is_first: bool) -> bool {
        match self {
            Self::Metric => {
                if is_first {
                    is_legacy_metric_initial_char(ch)
                } else {
                    is_legacy_metric_char(ch)
                }
            },
            Self::Label => {
                if is_first {
                    is_legacy_label_initial_char(ch)
                } else {
                    is_legacy_label_char(ch)
                }
            },
        }
    }
}

pub(super) fn needs_metric_name_quoting(name: &str, policy: NamePolicy) -> bool {
    matches!(policy, NamePolicy::V1Escaping(EscapingScheme::AllowUtf8))
        && !is_legacy_metric_name(name, true)
}

pub(super) fn escape_metric_name(name: &str, policy: NamePolicy) -> Result<Cow<'_, str>> {
    escape_name(name, policy, NameKind::Metric)
}

pub(super) fn escape_label_name(name: &str, policy: NamePolicy) -> Result<Cow<'_, str>> {
    let escaped = escape_name(name, policy, NameKind::Label)?;
    if matches!(policy, NamePolicy::V1Escaping(EscapingScheme::AllowUtf8))
        && !is_legacy_label_name(escaped.as_ref())
    {
        return Ok(Cow::Owned(quote_escaped_name(escaped.as_ref())));
    }
    Ok(escaped)
}

fn quote_escaped_name(name: &str) -> String {
    let mut quoted = String::with_capacity(name.len() + 2);
    quoted.push('"');
    write::escaped_quoted(&mut quoted, name).expect("writing quoted name into String cannot fail");
    quoted.push('"');
    quoted
}

/// Resolves the canonical family name used for encoding headers and deriving sample suffixes.
///
/// Under OpenMetrics profiles (`append_counter_total_suffix == true`), a Counter registered with a
/// trailing `_total` suffix (e.g. `http_requests_total`) is normalized to its base name
/// (`http_requests`) so `# TYPE`/`# HELP`/`# UNIT` headers and `<base>_total`/`<base>_created`
/// samples share the same OpenMetrics MetricFamily name.
pub(super) fn family_base_name(
    canonical_name: &str,
    metric_type: MetricType,
    config: ProfileConfig,
) -> &str {
    if metric_type == MetricType::Counter
        && config.append_counter_total_suffix
        && let Some(base) = canonical_name.strip_suffix("_total")
        && !base.is_empty()
    {
        return base;
    }
    canonical_name
}

fn escape_name(name: &str, policy: NamePolicy, kind: NameKind) -> Result<Cow<'_, str>> {
    match policy {
        NamePolicy::Legacy => {
            if kind.is_legacy_name(name) {
                Ok(Cow::Borrowed(name))
            } else {
                Err(Error::invalid(format!(
                    "{kind_name} name `{name}` is not valid for legacy text profiles",
                    kind_name = kind.as_str()
                )))
            }
        },
        NamePolicy::V1Escaping(scheme) => match scheme {
            EscapingScheme::AllowUtf8 => Ok(Cow::Borrowed(name)),
            EscapingScheme::Underscores => Ok(escape_underscores(name, kind)),
            EscapingScheme::Dots => Ok(escape_dots(name, kind)),
            EscapingScheme::Values => Ok(escape_values(name, kind)),
        },
    }
}

fn escape_underscores(name: &str, kind: NameKind) -> Cow<'_, str> {
    if kind.is_legacy_name(name) {
        return Cow::Borrowed(name);
    }

    let escaped = name
        .chars()
        .enumerate()
        .map(|(idx, ch)| if kind.is_legacy_char(ch, idx == 0) { ch } else { '_' })
        .collect::<String>();

    Cow::Owned(escaped)
}

fn escape_dots(name: &str, kind: NameKind) -> Cow<'_, str> {
    let needs_rewrite = name
        .chars()
        .enumerate()
        .any(|(idx, ch)| ch == '.' || ch == '_' || !kind.is_legacy_char(ch, idx == 0));

    if !needs_rewrite {
        return Cow::Borrowed(name);
    }

    let mut escaped = String::with_capacity(name.len() + 8);
    for (idx, ch) in name.chars().enumerate() {
        match ch {
            '.' => escaped.push_str("_dot_"),
            '_' => escaped.push_str("__"),
            _ if kind.is_legacy_char(ch, idx == 0) => escaped.push(ch),
            _ => escaped.push('_'),
        }
    }

    Cow::Owned(escaped)
}

fn escape_values(name: &str, kind: NameKind) -> Cow<'_, str> {
    if kind.is_legacy_name(name) && !name.starts_with("U__") {
        return Cow::Borrowed(name);
    }

    let mut escaped = String::with_capacity(name.len() + 8);
    escaped.push_str("U__");

    for (idx, ch) in name.chars().enumerate() {
        match ch {
            '_' => escaped.push_str("__"),
            _ if kind.is_legacy_char(ch, idx == 0) => escaped.push(ch),
            _ => {
                escaped.push('_');
                write!(&mut escaped, "{:X}", ch as u32)
                    .expect("writing UTF-8 codepoint into String should not fail");
                escaped.push('_');
            },
        }
    }

    Cow::Owned(escaped)
}

const fn is_legacy_metric_initial_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || matches!(ch, '_' | ':')
}

const fn is_legacy_metric_char(ch: char) -> bool {
    is_legacy_metric_initial_char(ch) || ch.is_ascii_digit()
}

const fn is_legacy_label_initial_char(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

const fn is_legacy_label_char(ch: char) -> bool {
    is_legacy_label_initial_char(ch) || ch.is_ascii_digit()
}
