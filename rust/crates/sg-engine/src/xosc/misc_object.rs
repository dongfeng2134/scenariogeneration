use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::bounding_box::BoundingBox;
use super::diagnostics::{RenderedXml, Warning};
use super::enums::MiscObjectCategory;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter::Parameter;
use super::parameter_declarations::ParameterDeclarations;
use super::properties::Properties;
use super::version::OpenScenarioVersion;

/// OpenSCENARIO miscellaneous-object catalog entity.
#[derive(Debug, Clone)]
pub struct MiscObject {
    name: String,
    mass: NumericValue,
    category: MiscObjectCategory,
    bounding_box: BoundingBox,
    model3d: Option<String>,
    properties: Properties,
    parameters: ParameterDeclarations,
}

impl MiscObject {
    pub fn new(
        name: impl Into<String>,
        mass: NumericValue,
        category: MiscObjectCategory,
        bounding_box: BoundingBox,
    ) -> Self {
        Self {
            name: name.into(),
            mass,
            category,
            bounding_box,
            model3d: None,
            properties: Properties::new(),
            parameters: ParameterDeclarations::new(),
        }
    }

    pub fn with_model3d(mut self, model3d: impl Into<String>) -> Self {
        self.model3d = Some(model3d.into());
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn mass(&self) -> &NumericValue {
        &self.mass
    }

    pub fn category(&self) -> &MiscObjectCategory {
        &self.category
    }

    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    pub fn model3d(&self) -> Option<&str> {
        self.model3d.as_deref()
    }

    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.properties.add_property(name, value);
        self
    }

    pub fn add_property_file(&mut self, filename: impl Into<String>) -> &mut Self {
        self.properties.add_file(filename);
        self
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            ("name".to_owned(), self.name.clone()),
            (
                "miscObjectCategory".to_owned(),
                self.category.wire_name(version)?.0.to_owned(),
            ),
            ("mass".to_owned(), self.mass.python_string()),
        ];
        if version != OpenScenarioVersion::new(1, 0)
            && let Some(model3d) = &self.model3d
            && !model3d.is_empty()
        {
            attributes.push(("model3d".to_owned(), model3d.clone()));
        }
        Ok(attributes)
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        let mut element = BytesStart::new("MiscObject");
        for (name, value) in attributes {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write MiscObject: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        self.bounding_box.write_to(writer)?;
        self.properties.write_to(writer, version)?;
        writer
            .write_event(Event::End(BytesEnd::new("MiscObject")))
            .map_err(|error| Error::xml(format!("failed to write MiscObject: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("MiscObject") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `MiscObject`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(root, "name")?;
        let mass = NumericValue::parse(required_attribute(root, "mass")?)?;
        let category = MiscObjectCategory::parse(required_attribute(root, "miscObjectCategory")?)?;
        let model3d = root.attribute("model3d").map(str::to_owned);

        let mut parameters = ParameterDeclarations::new();
        let mut bounding_box = None;
        let mut properties = Properties::new();
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ParameterDeclarations") {
                parameters = ParameterDeclarations::parse_node(child)?;
            } else if child.has_tag_name("BoundingBox") {
                bounding_box = Some(BoundingBox::parse_node(child)?);
            } else if child.has_tag_name("Properties") {
                properties = Properties::parse_node(child)?;
            }
        }
        let Some(bounding_box) = bounding_box else {
            return Err(Error::missing_field("BoundingBox", "MiscObject"));
        };

        let mut object = Self::new(name, mass, category, bounding_box);
        object.model3d = model3d;
        object.properties = properties;
        object.parameters = parameters;
        Ok(object)
    }
}

impl PartialEq for MiscObject {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.mass.python_string() == other.mass.python_string()
            && self.category == other.category
            && self.bounding_box == other.bounding_box
            && self.model3d == other.model3d
            && self.properties == other.properties
            && self.parameters == other.parameters
    }
}

impl Eq for MiscObject {}
