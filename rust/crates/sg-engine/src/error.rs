use std::fmt;

/// Stable machine-readable error classification.
///
/// Bindings map this code to their own error representation. Display text is
/// intended for callers and is not used as the machine contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Xml,
    MissingAttribute,
    InvalidAttribute,
    VersionFeature,
}

/// Engine error with a structured code and actionable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    code: ErrorCode,
    message: String,
}

impl Error {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn xml(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Xml, message)
    }

    pub(crate) fn missing_attribute(name: &str) -> Self {
        Self::new(
            ErrorCode::MissingAttribute,
            format!("required XML attribute `{name}` is missing"),
        )
    }

    pub(crate) fn invalid_attribute(name: &str, value: &str, expected: &str) -> Self {
        Self::new(
            ErrorCode::InvalidAttribute,
            format!("XML attribute `{name}` with value `{value}` is not {expected}"),
        )
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
