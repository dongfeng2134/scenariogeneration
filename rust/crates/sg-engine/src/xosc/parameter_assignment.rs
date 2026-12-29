use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::Error;

use super::license::required_attribute;

/// Parameter assignment used by a catalog reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterAssignment {
    parameter_ref: String,
    value: String,
}

impl ParameterAssignment {
    pub fn new(parameter_ref: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            parameter_ref: parameter_ref.into(),
            value: value.into(),
        }
    }

    pub fn parameter_ref(&self) -> &str {
        &self.parameter_ref
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![
            ("parameterRef", self.parameter_ref()),
            ("value", self.value()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "parameterRef")?,
            required_attribute(node, "value")?,
        ))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut element = BytesStart::new("ParameterAssignment");
        for (name, value) in self.attributes() {
            element.push_attribute((name, value));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write ParameterAssignment: {error}")))
    }
}
