use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedXml, Warning};
use super::enums::ControllerType;
use super::license::required_attribute;
use super::parameter::Parameter;
use super::parameter_declarations::ParameterDeclarations;
use super::properties::Properties;
use super::version::OpenScenarioVersion;

/// OpenSCENARIO Controller catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controller {
    name: String,
    properties: Properties,
    parameters: ParameterDeclarations,
    controller_type: Option<ControllerType>,
}

impl Controller {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            properties: Properties::new(),
            parameters: ParameterDeclarations::new(),
            controller_type: None,
        }
    }

    pub fn with_properties(mut self, properties: Properties) -> Self {
        self.properties = properties;
        self
    }

    pub fn with_controller_type(mut self, controller_type: ControllerType) -> Self {
        self.controller_type = Some(controller_type);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn controller_type(&self) -> Option<&ControllerType> {
        self.controller_type.as_ref()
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
        let mut attributes = vec![("name".to_owned(), self.name.clone())];
        if let Some(controller_type) = &self.controller_type {
            if !(1 <= version.major() && 2 <= version.minor()) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "controllerType was introduced in OSC v1.2",
                ));
            }
            attributes.push((
                "controllerType".to_owned(),
                controller_type.wire_name(version)?.0.to_owned(),
            ));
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

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("Controller") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `Controller`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let mut controller = Self::new(required_attribute(root, "name")?);
        if let Some(controller_type) = root.attribute("controllerType") {
            controller.controller_type = Some(ControllerType::parse(controller_type)?);
        }
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("Properties") {
                controller.properties = Properties::parse_node(child)?;
            } else if child.has_tag_name("ParameterDeclarations") {
                controller.parameters = ParameterDeclarations::parse_node(child)?;
            }
        }
        Ok(controller)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        let mut element = BytesStart::new("Controller");
        for (name, value) in attributes {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Controller: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        self.properties.write_to(writer, version)?;
        writer
            .write_event(Event::End(BytesEnd::new("Controller")))
            .map_err(|error| Error::xml(format!("failed to write Controller: {error}")))
    }
}
