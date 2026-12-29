use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::license::required_attribute;
use super::numeric::NumericValue;

/// Center point of an entity bounding box.
#[derive(Debug, Clone)]
pub struct Center {
    x: NumericValue,
    y: NumericValue,
    z: NumericValue,
}

impl Center {
    pub fn new(x: NumericValue, y: NumericValue, z: NumericValue) -> Self {
        Self { x, y, z }
    }

    pub fn x(&self) -> &NumericValue {
        &self.x
    }

    pub fn y(&self) -> &NumericValue {
        &self.y
    }

    pub fn z(&self) -> &NumericValue {
        &self.z
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("x".to_owned(), self.x.python_string()),
            ("y".to_owned(), self.y.python_string()),
            ("z".to_owned(), self.z.python_string()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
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
            NumericValue::parse(required_attribute(node, "x")?)?,
            NumericValue::parse(required_attribute(node, "y")?)?,
            NumericValue::parse(required_attribute(node, "z")?)?,
        ))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut element = BytesStart::new("Center");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write Center: {error}")))
    }
}

impl PartialEq for Center {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
    }
}

impl Eq for Center {}

/// Width, length, and height of an entity.
#[derive(Debug, Clone)]
pub struct Dimensions {
    width: NumericValue,
    length: NumericValue,
    height: NumericValue,
}

impl Dimensions {
    pub fn new(width: NumericValue, length: NumericValue, height: NumericValue) -> Self {
        Self {
            width,
            length,
            height,
        }
    }

    pub fn width(&self) -> &NumericValue {
        &self.width
    }

    pub fn length(&self) -> &NumericValue {
        &self.length
    }

    pub fn height(&self) -> &NumericValue {
        &self.height
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("width".to_owned(), self.width.python_string()),
            ("length".to_owned(), self.length.python_string()),
            ("height".to_owned(), self.height.python_string()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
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
            NumericValue::parse(required_attribute(node, "width")?)?,
            NumericValue::parse(required_attribute(node, "length")?)?,
            NumericValue::parse(required_attribute(node, "height")?)?,
        ))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut element = BytesStart::new("Dimensions");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write Dimensions: {error}")))
    }
}

impl PartialEq for Dimensions {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
    }
}

impl Eq for Dimensions {}

/// OpenSCENARIO BoundingBox made of Center and Dimensions children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundingBox {
    center: Center,
    dimensions: Dimensions,
}

impl BoundingBox {
    pub fn new(center: Center, dimensions: Dimensions) -> Self {
        Self { center, dimensions }
    }

    pub fn center(&self) -> &Center {
        &self.center
    }

    pub fn dimensions(&self) -> &Dimensions {
        &self.dimensions
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new("BoundingBox")))
            .map_err(|error| Error::xml(format!("failed to write BoundingBox: {error}")))?;
        self.center.write_to(writer)?;
        self.dimensions.write_to(writer)?;
        writer
            .write_event(Event::End(BytesEnd::new("BoundingBox")))
            .map_err(|error| Error::xml(format!("failed to write BoundingBox: {error}")))?;
        Ok(())
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("BoundingBox") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `BoundingBox`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let center_node = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Center"))
            .ok_or_else(|| Error::missing_field("Center", "BoundingBox"))?;
        let dimensions_node = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Dimensions"))
            .ok_or_else(|| Error::missing_field("Dimensions", "BoundingBox"))?;

        Ok(Self::new(
            Center::parse_node(center_node)?,
            Dimensions::parse_node(dimensions_node)?,
        ))
    }
}
