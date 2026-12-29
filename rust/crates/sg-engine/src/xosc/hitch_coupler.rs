use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::license::required_attribute;
use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;

/// Trailer hitch or coupler position.
#[derive(Debug, Clone)]
pub struct HitchCoupler {
    dx: NumericValue,
    dz: Option<NumericValue>,
}

impl HitchCoupler {
    pub fn new(dx: NumericValue, dz: Option<NumericValue>) -> Self {
        Self { dx, dz }
    }

    pub fn dx(&self) -> &NumericValue {
        &self.dx
    }

    pub fn dz(&self) -> Option<&NumericValue> {
        self.dz.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("dx".to_owned(), self.dx.python_string())];
        if let Some(dz) = &self.dz {
            attributes.push(("dz".to_owned(), dz.python_string()));
        }
        attributes
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        if element_name != "Hitch" && element_name != "Coupler" {
            return Err(Error::validation(format!(
                "{element_name} has to be either Hitch or Coupler"
            )));
        }
        if 1 >= version.major() && 2 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                format!("Trailer{element_name} was introduced in OpenScenario 1.3"),
            ));
        }

        let mut writer = Writer::new(Vec::new());
        let mut element = BytesStart::new(format!("Trailer{element_name}"));
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write TrailerCoupler: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let dx = NumericValue::parse(required_attribute(node, "dx")?)?;
        let dz = node.attribute("dz").map(NumericValue::parse).transpose()?;
        Ok(Self::new(dx, dz))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if element_name != "Hitch" && element_name != "Coupler" {
            return Err(Error::validation(format!(
                "{element_name} has to be either Hitch or Coupler"
            )));
        }
        if 1 >= version.major() && 2 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                format!("Trailer{element_name} was introduced in OpenScenario 1.3"),
            ));
        }
        let mut element = BytesStart::new(format!("Trailer{element_name}"));
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write TrailerCoupler: {error}")))
    }
}

impl PartialEq for HitchCoupler {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
    }
}

impl Eq for HitchCoupler {}
