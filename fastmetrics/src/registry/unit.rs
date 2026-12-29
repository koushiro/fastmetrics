use std::{
    borrow::Cow,
    fmt,
    hash::{Hash, Hasher},
};

/// The standard measurement units according to the [OpenMetrics specification].
///
/// [OpenMetrics specification]: https://github.com/prometheus/OpenMetrics/blob/main/specification/OpenMetrics.md#units-and-base-units
#[allow(missing_docs)]
#[non_exhaustive]
#[derive(Clone, Debug)]
pub enum Unit {
    Seconds,
    Bytes,
    Joules,
    Grams,
    Meters,
    Ratios,
    Volts,
    Amperes,
    Celsius,
    Other(Cow<'static, str>),
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Unit {}

impl Hash for Unit {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl Unit {
    /// Returns the string representation for the specified metric unit.
    pub fn as_str(&self) -> &str {
        match self {
            Unit::Seconds => "seconds",
            Unit::Bytes => "bytes",
            Unit::Joules => "joules",
            Unit::Grams => "grams",
            Unit::Meters => "meters",
            Unit::Ratios => "ratios",
            Unit::Volts => "volts",
            Unit::Amperes => "amperes",
            Unit::Celsius => "celsius",
            Unit::Other(other) => other.as_ref(),
        }
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<T> From<T> for Unit
where
    T: Into<Cow<'static, str>>,
{
    fn from(name: T) -> Self {
        Unit::Other(name.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash_of(unit: &Unit) -> u64 {
        let mut hasher = std::hash::DefaultHasher::new();
        unit.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn test_unit_eq_and_hash_by_str() {
        let builtin = Unit::Seconds;
        let from_str = Unit::from("seconds");

        assert_eq!(builtin, from_str);
        assert_eq!(hash_of(&builtin), hash_of(&from_str));
        assert_ne!(Unit::Seconds, Unit::Bytes);
    }
}
