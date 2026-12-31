use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::bounding_box::BoundingBox;
use super::diagnostics::{RenderedXml, Warning};
use super::enums::{PedestrianCategory, Role};
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter::Parameter;
use super::parameter_declarations::ParameterDeclarations;
use super::properties::Properties;
use super::version::OpenScenarioVersion;

/// OpenSCENARIO Pedestrian catalog entity.
#[derive(Debug, Clone)]
pub struct Pedestrian {
    name: String,
    mass: NumericValue,
    category: PedestrianCategory,
    bounding_box: BoundingBox,
    model: Option<String>,
    role: Option<Role>,
    properties: Properties,
    parameters: ParameterDeclarations,
}

impl Pedestrian {
    pub fn new(
        name: impl Into<String>,
        mass: NumericValue,
        category: PedestrianCategory,
        bounding_box: BoundingBox,
    ) -> Self {
        Self {
            name: name.into(),
            mass,
            category,
            bounding_box,
            model: None,
            role: None,
            properties: Properties::new(),
            parameters: ParameterDeclarations::new(),
        }
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn with_role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn mass(&self) -> &NumericValue {
        &self.mass
    }

    pub fn category(&self) -> &PedestrianCategory {
        &self.category
    }

    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    pub fn role(&self) -> Option<&Role> {
        self.role.as_ref()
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
        let exact_1_0 = version == OpenScenarioVersion::new(1, 0);
        let mut attributes = vec![
            ("name".to_owned(), self.name.clone()),
            (
                "pedestrianCategory".to_owned(),
                self.category.wire_name(version)?.0.to_owned(),
            ),
        ];

        if exact_1_0 && self.model.is_none() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "model is required for OSC 1.0",
            ));
        }
        if let Some(model) = &self.model {
            attributes.push((
                if exact_1_0 { "model" } else { "model3d" }.to_owned(),
                model.clone(),
            ));
        }
        attributes.push(("mass".to_owned(), self.mass.python_string()));
        if let Some(role) = &self.role {
            if 1 >= version.major() && 1 >= version.minor() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "role for Pedestrian was added in OSC V1.2",
                ));
            }
            attributes.push(("role".to_owned(), role.wire_name(version)?.0.to_owned()));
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
        let mut element = BytesStart::new("Pedestrian");
        for (name, value) in attributes {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Pedestrian: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        self.bounding_box.write_to(writer)?;
        self.properties.write_to(writer, version)?;
        writer
            .write_event(Event::End(BytesEnd::new("Pedestrian")))
            .map_err(|error| Error::xml(format!("failed to write Pedestrian: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("Pedestrian") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `Pedestrian`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(root, "name")?;
        let mass = NumericValue::parse(required_attribute(root, "mass")?)?;
        let model = root
            .attribute("model3d")
            .or_else(|| root.attribute("model"))
            .map(str::to_owned);
        let category = PedestrianCategory::parse(required_attribute(root, "pedestrianCategory")?)?;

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
            return Err(Error::missing_field("BoundingBox", "Pedestrian"));
        };
        let role = root.attribute("role").map(Role::parse).transpose()?;

        let mut pedestrian = Self::new(name, mass, category, bounding_box);
        pedestrian.model = model;
        pedestrian.role = role;
        pedestrian.properties = properties;
        pedestrian.parameters = parameters;
        Ok(pedestrian)
    }
}

impl PartialEq for Pedestrian {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.mass.python_string() == other.mass.python_string()
            && self.category == other.category
            && self.bounding_box == other.bounding_box
            && self.model == other.model
            && self.role == other.role
            && self.properties == other.properties
            && self.parameters == other.parameters
    }
}

impl Eq for Pedestrian {}
