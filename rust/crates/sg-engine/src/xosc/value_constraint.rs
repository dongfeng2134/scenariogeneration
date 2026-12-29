use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedAttributes, RenderedXml, Warning};
use super::enums::Rule;
use super::license::required_attribute;
use super::version::OpenScenarioVersion;

/// A version-aware value constraint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueConstraint {
    rule: Rule,
    value: String,
}

impl ValueConstraint {
    pub fn new(rule: Rule, value: impl Into<String>) -> Self {
        Self {
            rule,
            value: value.into(),
        }
    }

    pub fn rule(&self) -> &Rule {
        &self.rule
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<RenderedAttributes, Error> {
        let (rule, warnings) = self.rule.wire_name(version)?;
        Ok(RenderedAttributes::new(
            vec![
                ("rule".to_owned(), rule.to_owned()),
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
        if !node.has_tag_name("ValueConstraint") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `ValueConstraint`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }
        let rule = Rule::parse(required_attribute(node, "rule")?)?;
        let value = required_attribute(node, "value")?;
        Ok(Self::new(rule, value))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ValueConstraint was introduced in OpenSCENARIO V1.1",
            ));
        }

        let attributes = self.attributes(version)?;
        warnings.extend_from_slice(attributes.warnings());
        let mut element = BytesStart::new("ValueConstraint");
        for (name, value) in attributes.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write ValueConstraint: {error}")))
    }
}

/// An ordered group of value constraints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueConstraintGroup {
    constraints: Vec<ValueConstraint>,
}

impl ValueConstraintGroup {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_value_constraint(&mut self, constraint: ValueConstraint) -> &mut Self {
        self.constraints.push(constraint);
        self
    }

    pub fn constraints(&self) -> &[ValueConstraint] {
        &self.constraints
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
        if !node.has_tag_name("ConstraintGroup") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `ConstraintGroup`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }
        let mut group = Self::new();
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ValueConstraint") {
                group.add_value_constraint(ValueConstraint::parse_node(child)?);
            }
        }
        Ok(group)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ValueConstraintGroup was introduced in OpenSCENARIO V1.1",
            ));
        }
        if self.constraints.is_empty() {
            return Err(Error::validation(
                "No Value Constraints in the Value Contraint Group",
            ));
        }

        writer
            .write_event(Event::Start(BytesStart::new("ConstraintGroup")))
            .map_err(|error| Error::xml(format!("failed to write ConstraintGroup: {error}")))?;
        for constraint in &self.constraints {
            constraint.write_to(writer, version, warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ConstraintGroup")))
            .map_err(|error| Error::xml(format!("failed to write ConstraintGroup: {error}")))
    }
}
