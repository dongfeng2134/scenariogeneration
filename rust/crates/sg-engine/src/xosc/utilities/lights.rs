use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::actions::LightMode;
use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::version::OpenScenarioVersion;
use super::color::Color;
use super::common::{UtilityCodec, impl_utility_api};
use super::xml;

/// User-defined light type identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDefinedLight {
    light_type: String,
}

impl UserDefinedLight {
    pub fn new(light_type: impl Into<String>) -> Self {
        Self {
            light_type: light_type.into(),
        }
    }

    pub fn light_type(&self) -> &str {
        &self.light_type
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("userDefinedLightType".to_owned(), self.light_type.clone())]
    }
}

impl UtilityCodec for UserDefinedLight {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() <= 1 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "UserDefinedLight was introduced in OSC 1.2",
            ));
        }
        xml::empty(writer, "UserDefinedLight", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(node, "userDefinedLightType")?))
    }
}
impl_utility_api!(UserDefinedLight);

/// State attached to a vehicle or user-defined light.
#[derive(Debug, Clone, PartialEq)]
pub struct LightState {
    mode: LightMode,
    color: Option<Color>,
    intensity: Option<NumericValue>,
    flashing_off_duration: Option<NumericValue>,
    flashing_on_duration: Option<NumericValue>,
}

impl LightState {
    pub fn new(
        mode: LightMode,
        color: Option<Color>,
        intensity: Option<NumericValue>,
        flashing_off_duration: Option<NumericValue>,
        flashing_on_duration: Option<NumericValue>,
    ) -> Self {
        let flashing = mode == LightMode::flashing();
        Self {
            mode,
            color,
            intensity,
            flashing_off_duration: flashing_off_duration
                .or_else(|| flashing.then(|| NumericValue::number(0.5))),
            flashing_on_duration: flashing_on_duration
                .or_else(|| flashing.then(|| NumericValue::number(0.5))),
        }
    }

    pub fn mode(&self) -> &LightMode {
        &self.mode
    }

    pub fn color(&self) -> Option<&Color> {
        self.color.as_ref()
    }

    pub fn intensity(&self) -> Option<&NumericValue> {
        self.intensity.as_ref()
    }

    pub fn flashing_on_duration(&self) -> Option<&NumericValue> {
        self.flashing_on_duration.as_ref()
    }

    pub fn flashing_off_duration(&self) -> Option<&NumericValue> {
        self.flashing_off_duration.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = Vec::new();
        if let Some(value) = &self.flashing_on_duration {
            attributes.push(("flashingOnDuration".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.flashing_off_duration {
            attributes.push(("flashingOffDuration".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.intensity {
            attributes.push(("luminousIntensity".to_owned(), value.python_string()));
        }
        attributes.push((
            "mode".to_owned(),
            self.mode.wire_name(version)?.0.to_owned(),
        ));
        Ok(attributes)
    }
}

impl UtilityCodec for LightState {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        if let Some(color) = &self.color {
            xml::start(writer, "LightState", &attributes)?;
            color.write_xml(writer, version, &mut Vec::new())?;
            xml::end(writer, "LightState")
        } else {
            xml::empty(writer, "LightState", &attributes)
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            LightMode::parse(required_attribute(node, "mode")?)?,
            xml::optional_child(node, "Color")
                .map(|color| UtilityCodec::parse_node(color, OpenScenarioVersion::latest()))
                .transpose()?,
            node.attribute("luminousIntensity")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("flashingOffDuration")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("flashingOnDuration")
                .map(NumericValue::parse)
                .transpose()?,
        ))
    }
}
impl_utility_api!(LightState);
