use crate::error::{Error, ErrorCode};
use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

/// License metadata used by an OpenSCENARIO FileHeader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License {
    name: String,
    resource: Option<String>,
    spdx_id: Option<String>,
}

impl License {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            resource: None,
            spdx_id: None,
        }
    }

    pub fn with_resource(mut self, resource: impl Into<String>) -> Self {
        self.resource = Some(resource.into());
        self
    }

    pub fn with_spdx_id(mut self, spdx_id: impl Into<String>) -> Self {
        self.spdx_id = Some(spdx_id.into());
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn resource(&self) -> Option<&str> {
        self.resource.as_deref()
    }

    pub fn spdx_id(&self) -> Option<&str> {
        self.spdx_id.as_deref()
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        let mut attributes = vec![("name", self.name())];
        if let Some(resource) = self.resource() {
            attributes.push(("resource", resource));
        }
        if let Some(spdx_id) = self.spdx_id() {
            attributes.push(("spdxId", spdx_id));
        }
        attributes
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut element = BytesStart::new("License");
        for (name, value) in self.attributes() {
            element.push_attribute((name, value));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write License: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("License") && !node.has_tag_name("license") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `License`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(node, "name")?;
        let mut license = Self::new(name);
        if let Some(resource) = node.attribute("resource") {
            license = license.with_resource(resource);
        }
        if let Some(spdx_id) = node.attribute("spdxId") {
            license = license.with_spdx_id(spdx_id);
        }
        Ok(license)
    }
}

pub(crate) fn required_attribute<'a>(
    node: roxmltree::Node<'a, '_>,
    name: &str,
) -> Result<&'a str, Error> {
    node.attribute(name)
        .ok_or_else(|| Error::missing_attribute(name))
}
