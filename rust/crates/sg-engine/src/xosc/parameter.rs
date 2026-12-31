use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedAttributes, RenderedXml, Warning};
use super::enums::ParameterType;
use super::license::required_attribute;
use super::value_constraint::ValueConstraintGroup;
use super::version::OpenScenarioVersion;

/// A declaration of an OpenSCENARIO parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    name: String,
    parameter_type: ParameterType,
    value: String,
    constraint_groups: Vec<ValueConstraintGroup>,
}

impl Parameter {
    pub fn new(
        name: impl Into<String>,
        parameter_type: ParameterType,
        value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            parameter_type,
            value: value.into(),
            constraint_groups: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn parameter_type(&self) -> &ParameterType {
        &self.parameter_type
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn constraint_groups(&self) -> &[ValueConstraintGroup] {
        &self.constraint_groups
    }

    pub fn add_value_constraint_group(
        &mut self,
        constraint_group: ValueConstraintGroup,
    ) -> &mut Self {
        self.constraint_groups.push(constraint_group);
        self
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<RenderedAttributes, Error> {
        let (parameter_type, warnings) = self.parameter_type.wire_name(version)?;
        Ok(RenderedAttributes::new(
            vec![
                ("name".to_owned(), self.name.clone()),
                ("parameterType".to_owned(), parameter_type.to_owned()),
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

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("ParameterDeclaration") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `ParameterDeclaration`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(node, "name")?;
        let parameter_type = ParameterType::parse(required_attribute(node, "parameterType")?)?;
        let value = required_attribute(node, "value")?;
        let mut parameter = Self::new(name, parameter_type, value);

        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ConstraintGroup") {
                parameter.add_value_constraint_group(ValueConstraintGroup::parse_node(child)?);
            }
        }
        Ok(parameter)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        warnings.extend(attributes.warnings().iter().cloned());

        let mut element = BytesStart::new("ParameterDeclaration");
        for (name, value) in attributes.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }

        if self.constraint_groups.is_empty() {
            writer.write_event(Event::Empty(element)).map_err(|error| {
                Error::xml(format!("failed to write ParameterDeclaration: {error}"))
            })?;
            return Ok(());
        }

        writer.write_event(Event::Start(element)).map_err(|error| {
            Error::xml(format!("failed to write ParameterDeclaration: {error}"))
        })?;
        for group in &self.constraint_groups {
            group.write_to(writer, version, warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ParameterDeclaration")))
            .map_err(|error| Error::xml(format!("failed to write ParameterDeclaration: {error}")))
    }
}
