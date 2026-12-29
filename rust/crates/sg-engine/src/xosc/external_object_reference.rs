use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::license::required_attribute;
use super::version::OpenScenarioVersion;

/// Reference to an externally defined object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalObjectReference {
    name: String,
}

impl ExternalObjectReference {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![("name", self.name())]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ExternalObjectReference was introduced in OSC 1.1",
            ));
        }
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
        Ok(Self::new(required_attribute(node, "name")?))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut element = BytesStart::new("ExternalObjectReference");
        element.push_attribute(("name", self.name.as_str()));
        writer.write_event(Event::Empty(element)).map_err(|error| {
            Error::xml(format!("failed to write ExternalObjectReference: {error}"))
        })
    }
}
