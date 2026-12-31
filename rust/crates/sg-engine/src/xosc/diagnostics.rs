/// Machine-readable warning classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningCode {
    DeprecatedFeature,
}

/// Language-neutral warning emitted while preparing an XML operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    code: WarningCode,
    message: String,
}

impl Warning {
    pub(crate) fn deprecated(message: impl Into<String>) -> Self {
        Self {
            code: WarningCode::DeprecatedFeature,
            message: message.into(),
        }
    }

    pub fn code(&self) -> WarningCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Serialized XML plus any non-fatal diagnostics produced during rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedXml {
    xml: String,
    warnings: Vec<Warning>,
}

impl RenderedXml {
    pub(crate) fn new(xml: String, warnings: Vec<Warning>) -> Self {
        Self { xml, warnings }
    }

    pub fn xml(&self) -> &str {
        &self.xml
    }

    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    pub fn into_parts(self) -> (String, Vec<Warning>) {
        (self.xml, self.warnings)
    }
}

/// Attribute map plus diagnostics produced while resolving versioned values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedAttributes {
    attributes: Vec<(String, String)>,
    warnings: Vec<Warning>,
}

impl RenderedAttributes {
    pub(crate) fn new(attributes: Vec<(String, String)>, warnings: Vec<Warning>) -> Self {
        Self {
            attributes,
            warnings,
        }
    }

    pub fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}
