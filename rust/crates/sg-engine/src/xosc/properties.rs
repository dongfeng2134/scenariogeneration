use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::version::OpenScenarioVersion;

/// One OpenSCENARIO property name/value pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    name: String,
    value: String,
}

impl Property {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Version-aware Properties element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Properties {
    properties: Vec<Property>,
    files: Vec<String>,
}

impl Properties {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.properties.push(Property::new(name, value));
        self
    }

    pub fn add_file(&mut self, filename: impl Into<String>) -> &mut Self {
        self.files.push(filename.into());
        self
    }

    pub fn properties(&self) -> &[Property] {
        &self.properties
    }

    pub fn files(&self) -> &[String] {
        &self.files
    }

    pub fn is_empty(&self) -> bool {
        self.properties.is_empty() && self.files.is_empty()
    }

    /// Return `None` for an empty Properties element in OpenSCENARIO 1.3+.
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<Option<String>, Error> {
        let mut writer = Writer::new(Vec::new());
        if !self.write_to(&mut writer, version)? {
            return Ok(None);
        }

        String::from_utf8(writer.into_inner())
            .map(Some)
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<bool, Error> {
        if self.is_empty() && version.supports_at_least(1, 3) {
            return Ok(false);
        }

        if self.is_empty() {
            writer
                .write_event(Event::Empty(BytesStart::new("Properties")))
                .map_err(|error| Error::xml(format!("failed to write Properties: {error}")))?;
        } else {
            writer
                .write_event(Event::Start(BytesStart::new("Properties")))
                .map_err(|error| Error::xml(format!("failed to write Properties: {error}")))?;

            for property in &self.properties {
                let mut element = BytesStart::new("Property");
                element.push_attribute(("name", property.name()));
                element.push_attribute(("value", property.value()));
                writer
                    .write_event(Event::Empty(element))
                    .map_err(|error| Error::xml(format!("failed to write Property: {error}")))?;
            }

            for file in &self.files {
                let mut element = BytesStart::new("File");
                element.push_attribute(("filepath", file.as_str()));
                writer
                    .write_event(Event::Empty(element))
                    .map_err(|error| Error::xml(format!("failed to write File: {error}")))?;
            }

            writer
                .write_event(Event::End(BytesEnd::new("Properties")))
                .map_err(|error| Error::xml(format!("failed to write Properties: {error}")))?;
        }

        Ok(true)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("Properties") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `Properties`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let mut properties = Self::new();
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("Property") {
                let name = child
                    .attribute("name")
                    .ok_or_else(|| Error::missing_attribute("name"))?;
                let value = child
                    .attribute("value")
                    .ok_or_else(|| Error::missing_attribute("value"))?;
                properties.add_property(name, value);
            } else if child.has_tag_name("File") {
                let filepath = child
                    .attribute("filepath")
                    .ok_or_else(|| Error::missing_attribute("filepath"))?;
                properties.add_file(filepath);
            }
        }
        Ok(properties)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }
}
