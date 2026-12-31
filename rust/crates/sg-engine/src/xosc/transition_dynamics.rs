use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};

use crate::error::Error;

use super::enums::{DynamicsDimension, DynamicsShapes, FollowingMode};
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;

/// OpenSCENARIO transition dynamics.
#[derive(Debug, Clone)]
pub struct TransitionDynamics {
    shape: DynamicsShapes,
    dimension: DynamicsDimension,
    value: NumericValue,
    following_mode: Option<FollowingMode>,
}

impl TransitionDynamics {
    pub fn new(
        shape: DynamicsShapes,
        dimension: DynamicsDimension,
        value: NumericValue,
        following_mode: Option<FollowingMode>,
    ) -> Self {
        Self {
            shape,
            dimension,
            value,
            following_mode,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            (
                "dynamicsShape".to_owned(),
                self.shape.wire_name(version)?.0.to_owned(),
            ),
            ("value".to_owned(), self.value.python_string()),
            (
                "dynamicsDimension".to_owned(),
                self.dimension.wire_name(version)?.0.to_owned(),
            ),
        ];
        if let Some(following_mode) = &self.following_mode {
            attributes.push((
                "followingMode".to_owned(),
                following_mode.wire_name(version)?.0.to_owned(),
            ));
        }
        Ok(attributes)
    }

    pub fn to_xml_named(&self, name: &str, version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut element = BytesStart::new(name);
        for (attr_name, value) in self.attributes(version)? {
            element.push_attribute((attr_name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write TransitionDynamics: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_named("TransitionDynamics", version)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            DynamicsShapes::parse(required_attribute(node, "dynamicsShape")?)?,
            DynamicsDimension::parse(required_attribute(node, "dynamicsDimension")?)?,
            NumericValue::parse(required_attribute(node, "value")?)?,
            node.attribute("followingMode")
                .map(FollowingMode::parse)
                .transpose()?,
        ))
    }
}

impl PartialEq for TransitionDynamics {
    fn eq(&self, other: &Self) -> bool {
        self.shape == other.shape
            && self.dimension == other.dimension
            && self.value.python_string() == other.value.python_string()
            && self.following_mode == other.following_mode
    }
}

impl Eq for TransitionDynamics {}
