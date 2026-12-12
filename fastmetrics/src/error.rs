//! Errors that are returned by FastMetrics.

use std::{
    backtrace::{Backtrace, BacktraceStatus},
    borrow::Cow,
    error::Error as StdError,
    fmt,
};

const _: () = assert!(std::mem::size_of::<Result<()>>() == std::mem::size_of::<usize>());

/// Result that is a wrapper of `Result<T, fastmetrics::Error>`.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The boxed, thread-safe source error type.
pub type ErrorSource = Box<dyn StdError + Send + Sync + 'static>;

/// All kinds of error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// We don't know what happened here, and no actions other than just returning it back.
    Unexpected,
    /// The operation is not supported.
    Unsupported,
    /// The definition is invalid.
    Invalid,
    /// The operation is duplicated.
    Duplicated,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unexpected => f.write_str("Unexpected"),
            Self::Unsupported => f.write_str("Unsupported"),
            Self::Invalid => f.write_str("Invalid"),
            Self::Duplicated => f.write_str("Duplicated"),
        }
    }
}

impl ErrorKind {
    /// Capturing a backtrace can be a quite expensive runtime operation.
    /// For some kinds of errors, backtrace is not useful and we can skip it.
    fn enable_backtrace(&self) -> bool {
        matches!(self, ErrorKind::Unexpected)
    }
}

/// The error struct returned by all fastmetrics functions.
pub struct Error(Box<ErrorInner>);

struct ErrorInner {
    kind: ErrorKind,
    message: Cow<'static, str>,
    context: Vec<(&'static str, String)>,

    source: Option<ErrorSource>,
    backtrace: Option<Backtrace>,
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            return f
                .debug_struct("Error")
                .field("kind", &self.0.kind)
                .field("message", &self.0.message)
                .field("context", &self.0.context)
                .field("source", &self.0.source)
                .finish();
        }

        write!(f, "{}", self.0.kind)?;
        if !self.0.message.is_empty() {
            write!(f, ": {}", self.0.message)?;
        }
        writeln!(f)?;

        if !self.0.context.is_empty() {
            writeln!(f, "Context:")?;
            for (key, value) in &self.0.context {
                writeln!(f, "    {key}: {value}")?;
            }
        }

        if let Some(source) = &self.0.source {
            writeln!(f, "Source: {source}")?;
        }

        if let Some(backtrace) = &self.0.backtrace {
            writeln!(f, "Backtrace:\n{backtrace}")?;
        }

        Ok(())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.kind)?;
        if !self.0.message.is_empty() {
            write!(f, ": {}", self.0.message)?;
        }

        if !self.0.context.is_empty() {
            f.write_str(" { ")?;
            for (index, (key, value)) in self.0.context.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write!(f, "{key}={value}")?;
            }
            f.write_str(" }")?;
        }

        Ok(())
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.0.source.as_deref().map(|err| err as &(dyn StdError + 'static))
    }
}

impl Error {
    /// Create a new [`Error`] with error kind and message.
    pub fn new(kind: ErrorKind, message: impl Into<Cow<'static, str>>) -> Self {
        Self(Box::new(ErrorInner {
            kind,
            message: message.into(),
            context: Vec::new(),

            source: None,
            backtrace: kind
                .enable_backtrace()
                // `Backtrace::capture()` will check if backtrace has been enabled internally.
                // It's zero cost if backtrace is disabled.
                .then(Backtrace::capture)
                .filter(|bt| bt.status() == BacktraceStatus::Captured),
        }))
    }

    /// Create a new unexpected [`Error`] with message.
    pub fn unexpected(message: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::Unexpected, message)
    }

    /// Create a new unsupported [`Error`] with message.
    pub fn unsupported(message: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::Unsupported, message)
    }

    /// Create a new invalid [`Error`] with message.
    pub fn invalid(message: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::Invalid, message)
    }

    /// Create a new duplicated [`Error`] with message.
    pub fn duplicated(message: impl Into<Cow<'static, str>>) -> Self {
        Self::new(ErrorKind::Duplicated, message)
    }

    /// Returns the kind of the error.
    pub const fn kind(&self) -> ErrorKind {
        self.0.kind
    }

    /// Returns the message of the error.
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// Returns the error context entries.
    pub fn context(&self) -> &[(&'static str, String)] {
        &self.0.context
    }

    /// Add more context in error.
    pub(crate) fn with_context(mut self, key: &'static str, value: impl ToString) -> Self {
        self.0.context.push((key, value.to_string()));
        self
    }

    /// Set source for error.
    ///
    /// # Notes
    ///
    /// If the source has been set, we will raise a debug assertion failure here.
    pub(crate) fn set_source(mut self, src: impl Into<ErrorSource>) -> Self {
        debug_assert!(self.0.source.is_none(), "the source error has been set");
        self.0.source = Some(src.into());
        self
    }
}

impl From<fmt::Error> for Error {
    fn from(err: fmt::Error) -> Self {
        Self::unexpected("failed to encode text").set_source(err)
    }
}
