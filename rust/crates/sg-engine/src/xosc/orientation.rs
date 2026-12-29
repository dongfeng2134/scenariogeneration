use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::Error;

use super::enums::ReferenceContext;
use super::numeric::NumericValue;

/// Entity angular orientation.
#[derive(Debug, Clone, Default)]
pub struct Orientation {
    h: Option<NumericValue>,
    p: Option<NumericValue>,
    r: Option<NumericValue>,
    reference: Option<ReferenceContext>,
}

impl Orientation {
    pub fn new(
        h: Option<NumericValue>,
        p: Option<NumericValue>,
        r: Option<NumericValue>,
        reference: Option<ReferenceContext>,
    ) -> Self {
        Self { h, p, r, reference }
    }

    pub fn h(&self) -> Option<&NumericValue> {
        self.h.as_ref()
    }

    pub fn p(&self) -> Option<&NumericValue> {
        self.p.as_ref()
    }

    pub fn r(&self) -> Option<&NumericValue> {
        self.r.as_ref()
    }

    pub fn reference(&self) -> Option<&ReferenceContext> {
        self.reference.as_ref()
    }

    pub fn is_filled(&self) -> bool {
        self.h.is_some() || self.p.is_some() || self.r.is_some() || self.reference.is_some()
    }

    pub fn attributes(
        &self,
        version: super::version::OpenScenarioVersion,
    ) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = Vec::new();
        if let Some(h) = &self.h {
            attributes.push(("h".to_owned(), h.python_string()));
        }
        if let Some(p) = &self.p {
            attributes.push(("p".to_owned(), p.python_string()));
        }
        if let Some(r) = &self.r {
            attributes.push(("r".to_owned(), r.python_string()));
        }
        if let Some(reference) = &self.reference {
            attributes.push((
                "type".to_owned(),
                reference.wire_name(version)?.0.to_owned(),
            ));
        }
        Ok(attributes)
    }

    pub fn to_xml(&self, version: super::version::OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: super::version::OpenScenarioVersion,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new("Orientation");
        for (name, value) in self.attributes(version)? {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write Orientation: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            node.attribute("h").map(NumericValue::parse).transpose()?,
            node.attribute("p").map(NumericValue::parse).transpose()?,
            node.attribute("r").map(NumericValue::parse).transpose()?,
            node.attribute("type")
                .map(ReferenceContext::parse)
                .transpose()?,
        ))
    }
}

impl PartialEq for Orientation {
    fn eq(&self, other: &Self) -> bool {
        self.h.as_ref().map(NumericValue::python_string)
            == other.h.as_ref().map(NumericValue::python_string)
            && self.p.as_ref().map(NumericValue::python_string)
                == other.p.as_ref().map(NumericValue::python_string)
            && self.r.as_ref().map(NumericValue::python_string)
                == other.r.as_ref().map(NumericValue::python_string)
            && self.reference == other.reference
    }
}

impl Eq for Orientation {}
