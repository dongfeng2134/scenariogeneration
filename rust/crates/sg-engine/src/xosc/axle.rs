use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::Error;

use super::license::required_attribute;
use super::numeric::NumericValue;

/// Axle geometry and steering properties.
#[derive(Debug, Clone)]
pub struct Axle {
    max_steer: NumericValue,
    wheel_diameter: NumericValue,
    track_width: NumericValue,
    position_x: NumericValue,
    position_z: NumericValue,
}

impl Axle {
    pub fn new(
        max_steer: NumericValue,
        wheel_diameter: NumericValue,
        track_width: NumericValue,
        position_x: NumericValue,
        position_z: NumericValue,
    ) -> Self {
        Self {
            max_steer,
            wheel_diameter,
            track_width,
            position_x,
            position_z,
        }
    }

    pub fn max_steer(&self) -> &NumericValue {
        &self.max_steer
    }

    pub fn wheel_diameter(&self) -> &NumericValue {
        &self.wheel_diameter
    }

    pub fn track_width(&self) -> &NumericValue {
        &self.track_width
    }

    pub fn position_x(&self) -> &NumericValue {
        &self.position_x
    }

    pub fn position_z(&self) -> &NumericValue {
        &self.position_z
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("maxSteering".to_owned(), self.max_steer.python_string()),
            (
                "wheelDiameter".to_owned(),
                self.wheel_diameter.python_string(),
            ),
            ("trackWidth".to_owned(), self.track_width.python_string()),
            ("positionX".to_owned(), self.position_x.python_string()),
            ("positionZ".to_owned(), self.position_z.python_string()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        self.to_xml_named("AdditionalAxle")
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
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "maxSteering")?)?,
            NumericValue::parse(required_attribute(node, "wheelDiameter")?)?,
            NumericValue::parse(required_attribute(node, "trackWidth")?)?,
            NumericValue::parse(required_attribute(node, "positionX")?)?,
            NumericValue::parse(required_attribute(node, "positionZ")?)?,
        ))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new(element_name);
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write Axle: {error}")))
    }
}

impl PartialEq for Axle {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
    }
}

impl Eq for Axle {}
