use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

/// Controls visibility to graphics, traffic, and sensors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityAction {
    graphics: bool,
    traffic: bool,
    sensors: bool,
    sensor_references: Vec<String>,
}

impl VisibilityAction {
    pub fn new(graphics: bool, traffic: bool, sensors: bool) -> Self {
        Self {
            graphics,
            traffic,
            sensors,
            sensor_references: Vec::new(),
        }
    }

    pub fn add_sensor_reference(&mut self, name: impl Into<String>) -> &mut Self {
        self.sensor_references.push(name.into());
        self
    }

    pub fn graphics(&self) -> bool {
        self.graphics
    }

    pub fn traffic(&self) -> bool {
        self.traffic
    }

    pub fn sensors(&self) -> bool {
        self.sensors
    }

    pub fn sensor_references(&self) -> &[String] {
        &self.sensor_references
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("graphics".to_owned(), xml::bool_string(self.graphics)),
            ("traffic".to_owned(), xml::bool_string(self.traffic)),
            ("sensors".to_owned(), xml::bool_string(self.sensors)),
        ]
    }
}

impl ActionCodec for VisibilityAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        if self.sensor_references.is_empty() {
            xml::write_empty(writer, "VisibilityAction", &self.attributes())?;
        } else {
            if version.minor() <= 1 {
                return Err(xml::version_error("SensorReference was added in OSC V1.2"));
            }
            xml::write_start(writer, "VisibilityAction", &self.attributes())?;
            xml::write_start(writer, "SensorReferenceSet", &[])?;
            for sensor in &self.sensor_references {
                xml::write_empty(
                    writer,
                    "SensorReference",
                    &[("name".to_owned(), sensor.clone())],
                )?;
            }
            xml::write_end(writer, "SensorReferenceSet")?;
            xml::write_end(writer, "VisibilityAction")?;
        }
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "VisibilityAction")?;
        let mut visibility = Self::new(
            xml::bool_attr(action, "graphics")?,
            xml::bool_attr(action, "traffic")?,
            xml::bool_attr(action, "sensors")?,
        );
        if let Some(sensor_set) = xml::optional_child(action, "SensorReferenceSet") {
            for sensor in sensor_set
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("SensorReference"))
            {
                visibility
                    .sensor_references
                    .push(required_attribute(sensor, "name")?.to_owned());
            }
        }
        Ok(visibility)
    }
}
impl_action_api!(VisibilityAction);
