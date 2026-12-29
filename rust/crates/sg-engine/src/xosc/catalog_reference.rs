use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::Error;

use super::license::required_attribute;
use super::parameter_assignment::ParameterAssignment;

/// Reference to an entry in an OpenSCENARIO catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogReference {
    catalog_name: String,
    entry_name: String,
    parameter_assignments: Vec<ParameterAssignment>,
}

impl CatalogReference {
    pub fn new(catalog_name: impl Into<String>, entry_name: impl Into<String>) -> Self {
        Self {
            catalog_name: catalog_name.into(),
            entry_name: entry_name.into(),
            parameter_assignments: Vec::new(),
        }
    }

    pub fn catalog_name(&self) -> &str {
        &self.catalog_name
    }

    pub fn entry_name(&self) -> &str {
        &self.entry_name
    }

    pub fn parameter_assignments(&self) -> &[ParameterAssignment] {
        &self.parameter_assignments
    }

    pub fn add_parameter_assignment(
        &mut self,
        parameter_ref: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self {
        self.parameter_assignments
            .push(ParameterAssignment::new(parameter_ref, value));
        self
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![
            ("catalogName", self.catalog_name()),
            ("entryName", self.entry_name()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, "CatalogReference")?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut reference = Self::new(
            required_attribute(node, "catalogName")?,
            required_attribute(node, "entryName")?,
        );
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ParameterAssignments") {
                for assignment in child
                    .children()
                    .filter(|child| child.is_element() && child.has_tag_name("ParameterAssignment"))
                {
                    reference
                        .parameter_assignments
                        .push(ParameterAssignment::parse_node(assignment)?);
                }
            }
        }
        Ok(reference)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new(element_name);
        for (name, value) in self.attributes() {
            element.push_attribute((name, value));
        }
        if self.parameter_assignments.is_empty() {
            writer.write_event(Event::Empty(element)).map_err(|error| {
                Error::xml(format!("failed to write CatalogReference: {error}"))
            })?;
            return Ok(());
        }

        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write CatalogReference: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("ParameterAssignments")))
            .map_err(|error| {
                Error::xml(format!("failed to write ParameterAssignments: {error}"))
            })?;
        for assignment in &self.parameter_assignments {
            assignment.write_to(writer)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ParameterAssignments")))
            .map_err(|error| {
                Error::xml(format!("failed to write ParameterAssignments: {error}"))
            })?;
        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write CatalogReference: {error}")))
    }
}
