use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedAttributes, RenderedXml, Warning};
use super::enums::ParameterType;
use super::license::required_attribute;
use super::version::OpenScenarioVersion;

/// A declaration of an OpenSCENARIO variable, introduced in V1.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    name: String,
    variable_type: ParameterType,
    value: String,
}

impl Variable {
    pub fn new(
        name: impl Into<String>,
        variable_type: ParameterType,
        value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            variable_type,
            value: value.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn variable_type(&self) -> &ParameterType {
        &self.variable_type
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<RenderedAttributes, Error> {
        let (variable_type, warnings) = self.variable_type.wire_name(version)?;
        Ok(RenderedAttributes::new(
            vec![
                ("name".to_owned(), self.name.clone()),
                ("variableType".to_owned(), variable_type.to_owned()),
                ("value".to_owned(), self.value.clone()),
            ],
            warnings,
        ))
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        ensure_variables_supported(version)?;
        let attributes = self.attributes(version)?;
        warnings.extend(attributes.warnings().iter().cloned());
        let mut element = BytesStart::new("VariableDeclaration");
        for (name, value) in attributes.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write VariableDeclaration: {error}")))?;
        Ok(())
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("VariableDeclaration") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `VariableDeclaration`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(node, "name")?;
        let variable_type = ParameterType::parse(required_attribute(node, "variableType")?)?;
        let value = required_attribute(node, "value")?;
        Ok(Self::new(name, variable_type, value))
    }
}

pub(crate) fn ensure_variables_supported(version: OpenScenarioVersion) -> Result<(), Error> {
    if 1 >= version.major() && 1 >= version.minor() {
        return Err(Error::new(
            ErrorCode::VersionFeature,
            "Variables were introduced in OSC 1.2",
        ));
    }
    Ok(())
}
