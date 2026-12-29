use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::Error;

use super::license::required_attribute;

/// Reference to an entity by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityRef {
    entity: String,
}

impl EntityRef {
    pub fn new(entity: impl Into<String>) -> Self {
        Self {
            entity: entity.into(),
        }
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![("entityRef", self.entity())]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        self.to_xml_named("EntityRef")
    }

    pub fn to_xml_named(&self, element_name: &str) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(node, "entityRef")?))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new(element_name);
        element.push_attribute(("entityRef", self.entity.as_str()));
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write EntityRef: {error}")))
    }
}
