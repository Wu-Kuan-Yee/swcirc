//! Error type shared by the parser, the synthesiser and the report writer.

use alloc::string::String;
use core::fmt;

/// Broad category of a failure. It is reported to the user and serialised in
/// the JSON error object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The design source is malformed or semantically inconsistent.
    Parse,
    /// The engine could not build a circuit for a valid design.
    Synthesis,
    /// The design exceeds a hard technical limit of the engine.
    Limit,
    /// An internal invariant was violated (a bug in swcirc).
    Internal,
}

impl ErrorKind {
    /// Stable machine-readable name used in the JSON report.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Synthesis => "synthesis",
            Self::Limit => "limit",
            Self::Internal => "internal",
        }
    }
}

/// A diagnostic produced while reading or synthesising a design.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// Category of the failure.
    pub kind: ErrorKind,
    /// Human-readable description of the problem.
    pub message: String,
    /// 1-based line in the design source, when known.
    pub line: Option<u32>,
    /// 1-based column in the design source, when known.
    pub column: Option<u32>,
    /// The offending source line, when available.
    pub snippet: Option<String>,
}

impl Error {
    /// Create a parse error with a source position.
    #[must_use]
    pub fn parse(
        message: impl Into<String>,
        line: u32,
        column: u32,
        snippet: Option<String>,
    ) -> Self {
        Self {
            kind: ErrorKind::Parse,
            message: message.into(),
            line: Some(line),
            column: Some(column),
            snippet,
        }
    }

    /// Create an error that has no source position.
    #[must_use]
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            line: None,
            column: None,
            snippet: None,
        }
    }

    /// Shorthand for a synthesis failure.
    #[must_use]
    pub fn synthesis(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Synthesis, message)
    }

    /// Shorthand for a hard limit violation.
    #[must_use]
    pub fn limit(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Limit, message)
    }

    /// Shorthand for an internal invariant violation.
    #[must_use]
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Internal, message)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.column) {
            (Some(line), Some(column)) => {
                write!(f, "line {line}, column {column}: {}", self.message)
            }
            _ => f.write_str(&self.message),
        }
    }
}

/// Convenient result alias used throughout the engine.
pub type Result<T> = core::result::Result<T, Error>;
