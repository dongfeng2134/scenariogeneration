use quick_xml::Writer;
use quick_xml::events::{BytesCData, BytesEnd, BytesStart, BytesText, Event};

use crate::error::Error;

/// Small XML tree used by OpenDRIVE models.
///
/// Keeping an explicit tree makes ordering and attribute order part of the
/// domain model instead of an XML-library side effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<XmlElement>,
    text: Option<String>,
}

impl XmlElement {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
            text: None,
        }
    }

    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    pub fn child(mut self, child: XmlElement) -> Self {
        self.children.push(child);
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn add_attr(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.attributes.push((name.into(), value.into()));
    }

    pub fn add_child(&mut self, child: XmlElement) {
        self.children.push(child);
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    pub fn children(&self) -> &[XmlElement] {
        &self.children
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn to_document_xml(&self) -> Result<String, Error> {
        let body = self.to_xml()?;
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}"
        ))
    }

    pub fn to_pretty_document_xml(&self, encoding: &str) -> Result<String, Error> {
        if !encoding.eq_ignore_ascii_case("utf-8") && !encoding.eq_ignore_ascii_case("utf8") {
            return Err(Error::validation(format!(
                "{encoding} is not a valid encoding option."
            )));
        }
        let mut writer = Writer::new_with_indent(Vec::new(), b' ', 4);
        self.write_to_formatted(&mut writer)?;
        let body = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{body}\n"
        ))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Ok(Self::from_node(document.root_element()))
    }

    fn from_node(node: roxmltree::Node<'_, '_>) -> Self {
        let mut element = Self::new(node.tag_name().name());
        for attribute in node.attributes() {
            element.add_attr(attribute.name(), attribute.value());
        }
        let text = node
            .children()
            .filter(|child| child.is_text())
            .filter_map(|child| child.text())
            .collect::<String>();
        if !text.is_empty() {
            element.text = Some(text);
        }
        for child in node.children().filter(|child| child.is_element()) {
            element.add_child(Self::from_node(child));
        }
        element
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut start = BytesStart::new(self.name.as_str());
        for (name, value) in &self.attributes {
            start.push_attribute((name.as_str(), value.as_str()));
        }

        if self.children.is_empty() && self.text.is_none() {
            writer
                .write_event(Event::Empty(start))
                .map_err(|error| Error::xml(format!("failed to write {}: {error}", self.name)))?;
            return Ok(());
        }

        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to write {}: {error}", self.name)))?;
        if let Some(text) = &self.text {
            writer
                .write_event(Event::Text(BytesText::new(text)))
                .map_err(|error| {
                    Error::xml(format!("failed to write text in {}: {error}", self.name))
                })?;
        }
        for child in &self.children {
            child.write_to(writer)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(self.name.as_str())))
            .map_err(|error| Error::xml(format!("failed to close {}: {error}", self.name)))
    }

    pub(crate) fn write_to_formatted(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut start = BytesStart::new(self.name.as_str());
        for (name, value) in &self.attributes {
            start.push_attribute((name.as_str(), value.as_str()));
        }
        if self.children.is_empty() && self.text.is_none() {
            writer
                .write_event(Event::Empty(start))
                .map_err(|error| Error::xml(format!("failed to write {}: {error}", self.name)))?;
            return Ok(());
        }
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to write {}: {error}", self.name)))?;
        if let Some(text) = &self.text {
            if let Some(cdata) = text
                .strip_prefix("<![CDATA[")
                .and_then(|value| value.strip_suffix("]]>"))
            {
                writer
                    .write_event(Event::CData(BytesCData::new(cdata)))
                    .map_err(|error| {
                        Error::xml(format!("failed to write CDATA in {}: {error}", self.name))
                    })?;
            } else {
                writer
                    .write_event(Event::Text(BytesText::new(text)))
                    .map_err(|error| {
                        Error::xml(format!("failed to write text in {}: {error}", self.name))
                    })?;
            }
        }
        for child in &self.children {
            child.write_to_formatted(writer)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(self.name.as_str())))
            .map_err(|error| Error::xml(format!("failed to close {}: {error}", self.name)))
    }
}
