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
    InvalidEnum,
    Validation,
    XmlStructure,
}

/// Optional structured context consumed by language bindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorDetail {
    MissingAttribute { name: String },
    InvalidEnum { enum_name: String, value: String },
    MissingField { field: String, parent: String },
    InvalidFloat { value: String },
    NamedException { class_name: String },
}

/// Engine error with a structured code and actionable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    code: ErrorCode,
    message: String,
    detail: Option<ErrorDetail>,
}

impl Error {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    pub(crate) fn xml(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Xml, message)
    }

    pub(crate) fn missing_attribute(name: &str) -> Self {
        let mut error = Self::new(
            ErrorCode::MissingAttribute,
            format!("required XML attribute `{name}` is missing"),
        );
        error.detail = Some(ErrorDetail::MissingAttribute {
            name: name.to_owned(),
        });
        error
    }

    pub(crate) fn invalid_attribute(name: &str, value: &str, expected: &str) -> Self {
        Self::new(
            ErrorCode::InvalidAttribute,
            format!("XML attribute `{name}` with value `{value}` is not {expected}"),
        )
    }

    pub(crate) fn invalid_enum(enum_name: &str, value: &str) -> Self {
        let mut error = Self::new(
            ErrorCode::InvalidEnum,
            format!("`{value}` is not a valid {enum_name} value"),
        );
        error.detail = Some(ErrorDetail::InvalidEnum {
            enum_name: enum_name.to_owned(),
            value: value.to_owned(),
        });
        error
    }

    pub(crate) fn missing_field(field: &str, parent: &str) -> Self {
        let mut error = Self::new(
            ErrorCode::XmlStructure,
            format!("Mandatory field {field} not found in {parent}"),
        );
        error.detail = Some(ErrorDetail::MissingField {
            field: field.to_owned(),
            parent: parent.to_owned(),
        });
        error
    }

    pub(crate) fn invalid_float(value: &str) -> Self {
        let mut error = Self::new(
            ErrorCode::InvalidAttribute,
            format!("`{value}` is not a valid floating-point value"),
        );
        error.detail = Some(ErrorDetail::InvalidFloat {
            value: value.to_owned(),
        });
        error
    }

    pub(crate) fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Validation, message)
    }

    pub(crate) fn named_exception(class_name: &str, message: impl Into<String>) -> Self {
        let mut error = Self::new(ErrorCode::Validation, message);
        error.detail = Some(ErrorDetail::NamedException {
            class_name: class_name.to_owned(),
        });
        error
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn detail(&self) -> Option<&ErrorDetail> {
        self.detail.as_ref()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}
