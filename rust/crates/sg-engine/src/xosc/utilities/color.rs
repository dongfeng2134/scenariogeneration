use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;
use super::common::{UtilityCodec, impl_utility_api};
use super::enums::ColorType;
use super::xml;

/// RGB color definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorRGB {
    red: String,
    green: String,
    blue: String,
}

impl Default for ColorRGB {
    fn default() -> Self {
        Self::new(0, 0, 0)
    }
}

impl ColorRGB {
    pub fn new(red: impl ToString, green: impl ToString, blue: impl ToString) -> Self {
        Self {
            red: red.to_string(),
            green: green.to_string(),
            blue: blue.to_string(),
        }
    }

    pub fn red(&self) -> &str {
        &self.red
    }

    pub fn green(&self) -> &str {
        &self.green
    }

    pub fn blue(&self) -> &str {
        &self.blue
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("red".to_owned(), self.red.clone()),
            ("green".to_owned(), self.green.clone()),
            ("blue".to_owned(), self.blue.clone()),
        ]
    }
}

impl UtilityCodec for ColorRGB {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ColorRGB was introduced in OpenSCENARIO V1.2",
            ));
        }
        xml::empty(writer, "ColorRgb", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "red")?,
            required_attribute(node, "green")?,
            required_attribute(node, "blue")?,
        ))
    }
}
impl_utility_api!(ColorRGB);

/// CMYK color definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorCMYK {
    cyan: String,
    magenta: String,
    yellow: String,
    key: String,
}

impl Default for ColorCMYK {
    fn default() -> Self {
        Self::new(0, 0, 0, 0)
    }
}

impl ColorCMYK {
    pub fn new(
        cyan: impl ToString,
        magenta: impl ToString,
        yellow: impl ToString,
        key: impl ToString,
    ) -> Self {
        Self {
            cyan: cyan.to_string(),
            magenta: magenta.to_string(),
            yellow: yellow.to_string(),
            key: key.to_string(),
        }
    }

    pub fn cyan(&self) -> &str {
        &self.cyan
    }

    pub fn magenta(&self) -> &str {
        &self.magenta
    }

    pub fn yellow(&self) -> &str {
        &self.yellow
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("cyan".to_owned(), self.cyan.clone()),
            ("magenta".to_owned(), self.magenta.clone()),
            ("yellow".to_owned(), self.yellow.clone()),
            ("key".to_owned(), self.key.clone()),
        ]
    }
}

impl UtilityCodec for ColorCMYK {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ColorCMYK was introduced in OpenSCENARIO V1.2",
            ));
        }
        xml::empty(writer, "ColorCmyk", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "cyan")?,
            required_attribute(node, "magenta")?,
            required_attribute(node, "yellow")?,
            required_attribute(node, "key")?,
        ))
    }
}
impl_utility_api!(ColorCMYK);

/// Either supported color-space representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorDefinition {
    Rgb(ColorRGB),
    Cmyk(ColorCMYK),
}

impl From<ColorRGB> for ColorDefinition {
    fn from(value: ColorRGB) -> Self {
        Self::Rgb(value)
    }
}

impl From<ColorCMYK> for ColorDefinition {
    fn from(value: ColorCMYK) -> Self {
        Self::Cmyk(value)
    }
}

/// Semantic color and its RGB/CMYK definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Color {
    color_type: ColorType,
    definition: ColorDefinition,
}

impl Color {
    pub fn new(color_type: ColorType, definition: impl Into<ColorDefinition>) -> Self {
        Self {
            color_type,
            definition: definition.into(),
        }
    }

    pub fn color_type(&self) -> &ColorType {
        &self.color_type
    }

    pub fn definition(&self) -> &ColorDefinition {
        &self.definition
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        Ok(vec![(
            "colorType".to_owned(),
            self.color_type.wire_name(version)?.0.to_owned(),
        )])
    }
}

impl UtilityCodec for Color {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Color was introduced in OpenSCENARIO V1.2",
            ));
        }
        xml::start(writer, "Color", &self.attributes(version)?)?;
        match &self.definition {
            ColorDefinition::Rgb(definition) => {
                definition.write_xml(writer, version, &mut Vec::new())?
            }
            ColorDefinition::Cmyk(definition) => {
                definition.write_xml(writer, version, &mut Vec::new())?
            }
        }
        xml::end(writer, "Color")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let color_type = ColorType::parse(required_attribute(node, "colorType")?)?;
        let definition = if let Some(definition) = xml::optional_child(node, "ColorRgb") {
            ColorDefinition::Rgb(UtilityCodec::parse_node(
                definition,
                OpenScenarioVersion::latest(),
            )?)
        } else if let Some(definition) = xml::optional_child(node, "ColorCmyk") {
            ColorDefinition::Cmyk(UtilityCodec::parse_node(
                definition,
                OpenScenarioVersion::latest(),
            )?)
        } else {
            return Err(Error::missing_field("ColorRgb", "Color"));
        };
        Ok(Self {
            color_type,
            definition,
        })
    }
}
impl_utility_api!(Color);
