use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;

/// Optional dynamic performance constraints.
#[derive(Debug, Clone, Default)]
pub struct DynamicsConstraints {
    max_acceleration: Option<NumericValue>,
    max_deceleration: Option<NumericValue>,
    max_speed: Option<NumericValue>,
    max_acceleration_rate: Option<NumericValue>,
    max_deceleration_rate: Option<NumericValue>,
}

impl DynamicsConstraints {
    pub fn new(
        max_acceleration: Option<NumericValue>,
        max_deceleration: Option<NumericValue>,
        max_speed: Option<NumericValue>,
        max_acceleration_rate: Option<NumericValue>,
        max_deceleration_rate: Option<NumericValue>,
    ) -> Self {
        Self {
            max_acceleration,
            max_deceleration,
            max_speed,
            max_acceleration_rate,
            max_deceleration_rate,
        }
    }

    pub fn max_acceleration(&self) -> Option<&NumericValue> {
        self.max_acceleration.as_ref()
    }

    pub fn max_deceleration(&self) -> Option<&NumericValue> {
        self.max_deceleration.as_ref()
    }

    pub fn max_speed(&self) -> Option<&NumericValue> {
        self.max_speed.as_ref()
    }

    pub fn max_acceleration_rate(&self) -> Option<&NumericValue> {
        self.max_acceleration_rate.as_ref()
    }

    pub fn max_deceleration_rate(&self) -> Option<&NumericValue> {
        self.max_deceleration_rate.as_ref()
    }

    pub fn is_filled(&self) -> bool {
        self.max_acceleration
            .as_ref()
            .is_some_and(NumericValue::is_truthy)
            || self
                .max_deceleration
                .as_ref()
                .is_some_and(NumericValue::is_truthy)
            || self.max_speed.as_ref().is_some_and(NumericValue::is_truthy)
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = Vec::new();
        if let Some(value) = &self.max_speed {
            attributes.push(("maxSpeed".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.max_deceleration {
            attributes.push(("maxDeceleration".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.max_acceleration {
            attributes.push(("maxAcceleration".to_owned(), value.python_string()));
        }
        let rates_supported = 1 <= version.major() && 2 <= version.minor();
        if let Some(value) = &self.max_acceleration_rate {
            if !rates_supported {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "maxAccelerationRate was introduced in OpenSCENARIO V1.2",
                ));
            }
            attributes.push(("maxAccelerationRate".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.max_deceleration_rate {
            if !rates_supported {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "maxDecelerationRate was introduced in OpenSCENARIO V1.2",
                ));
            }
            attributes.push(("maxDecelerationRate".to_owned(), value.python_string()));
        }
        Ok(attributes)
    }

    pub fn to_xml_named(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_named("DynamicConstraints", version)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            parse_optional_numeric(node, "maxAcceleration")?,
            parse_optional_numeric(node, "maxDeceleration")?,
            parse_optional_numeric(node, "maxSpeed")?,
            parse_optional_numeric(node, "maxAccelerationRate")?,
            parse_optional_numeric(node, "maxDecelerationRate")?,
        ))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new(element_name);
        for (name, value) in self.attributes(version)? {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write DynamicsConstraints: {error}")))
    }
}

impl PartialEq for DynamicsConstraints {
    fn eq(&self, other: &Self) -> bool {
        self.max_acceleration
            .as_ref()
            .map(NumericValue::python_string)
            == other
                .max_acceleration
                .as_ref()
                .map(NumericValue::python_string)
            && self
                .max_deceleration
                .as_ref()
                .map(NumericValue::python_string)
                == other
                    .max_deceleration
                    .as_ref()
                    .map(NumericValue::python_string)
            && self.max_speed.as_ref().map(NumericValue::python_string)
                == other.max_speed.as_ref().map(NumericValue::python_string)
            && self
                .max_acceleration_rate
                .as_ref()
                .map(NumericValue::python_string)
                == other
                    .max_acceleration_rate
                    .as_ref()
                    .map(NumericValue::python_string)
            && self
                .max_deceleration_rate
                .as_ref()
                .map(NumericValue::python_string)
                == other
                    .max_deceleration_rate
                    .as_ref()
                    .map(NumericValue::python_string)
    }
}

impl Eq for DynamicsConstraints {}

fn parse_optional_numeric(
    node: roxmltree::Node<'_, '_>,
    name: &str,
) -> Result<Option<NumericValue>, Error> {
    node.attribute(name).map(NumericValue::parse).transpose()
}
