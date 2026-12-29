use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::catalog_reference::CatalogReference;
use super::controller::Controller;
use super::diagnostics::{RenderedXml, Warning};
use super::external_object_reference::ExternalObjectReference;
use super::license::required_attribute;
use super::misc_object::MiscObject;
use super::pedestrian::Pedestrian;
use super::vehicle::Vehicle;
use super::version::OpenScenarioVersion;

/// Entity object contained in a ScenarioObject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityObject {
    CatalogReference(CatalogReference),
    Vehicle(Box<Vehicle>),
    Pedestrian(Pedestrian),
    MiscObject(MiscObject),
    ExternalObjectReference(ExternalObjectReference),
}

/// Controller binding contained in a ScenarioObject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControllerEntry {
    CatalogReference(CatalogReference),
    Controller(Controller),
}

/// OpenSCENARIO ScenarioObject wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioObject {
    name: String,
    entity_object: EntityObject,
    controllers: Vec<ControllerEntry>,
}

impl ScenarioObject {
    pub fn new(name: impl Into<String>, entity_object: EntityObject) -> Self {
        Self {
            name: name.into(),
            entity_object,
            controllers: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn entity_object(&self) -> &EntityObject {
        &self.entity_object
    }

    pub fn controllers(&self) -> &[ControllerEntry] {
        &self.controllers
    }

    pub fn add_controller(&mut self, controller: ControllerEntry) -> &mut Self {
        self.controllers.push(controller);
        self
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![("name", self.name())]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        self.to_xml_named("ScenarioObject", version)
    }

    pub fn to_xml_named(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to_named(&mut writer, element_name, version, &mut warnings)?;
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
        let name = required_attribute(root, "name")?;
        let mut entity_object = None;
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("CatalogReference") {
                entity_object = Some(EntityObject::CatalogReference(
                    CatalogReference::parse_node(child)?,
                ));
                break;
            }
            if child.has_tag_name("Vehicle") {
                entity_object = Some(EntityObject::Vehicle(Box::new(Vehicle::parse_node(child)?)));
                break;
            }
            if child.has_tag_name("Pedestrian") {
                entity_object = Some(EntityObject::Pedestrian(Pedestrian::parse_node(child)?));
                break;
            }
            if child.has_tag_name("MiscObject") {
                entity_object = Some(EntityObject::MiscObject(MiscObject::parse_node(child)?));
                break;
            }
            if child.has_tag_name("ExternalObjectReference") {
                entity_object = Some(EntityObject::ExternalObjectReference(
                    ExternalObjectReference::parse_node(child)?,
                ));
                break;
            }
        }
        let entity_object = entity_object.ok_or_else(|| {
            Error::new(
                ErrorCode::XmlStructure,
                concat!(
                    "ScenarioObject does not contain a valid CatalogReference, Vehicle, ",
                    "Pedestrian, MiscObject, or ExternalObjectReference"
                ),
            )
        })?;

        let mut scenario_object = Self::new(name, entity_object);
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ObjectController") {
                if let Some(controller) = child
                    .children()
                    .find(|node| node.is_element() && node.has_tag_name("Controller"))
                {
                    scenario_object
                        .controllers
                        .push(ControllerEntry::Controller(Controller::parse_node(
                            controller,
                        )?));
                } else {
                    let reference = child
                        .children()
                        .find(|node| node.is_element() && node.has_tag_name("CatalogReference"))
                        .ok_or_else(|| {
                            Error::missing_field("CatalogReference", "ObjectController")
                        })?;
                    scenario_object
                        .controllers
                        .push(ControllerEntry::CatalogReference(
                            CatalogReference::parse_node(reference)?,
                        ));
                }
            }
        }
        Ok(scenario_object)
    }

    pub(crate) fn write_to_named(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let mut root = BytesStart::new(element_name);
        root.push_attribute(("name", self.name.as_str()));
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write ScenarioObject: {error}")))?;

        match &self.entity_object {
            EntityObject::CatalogReference(reference) => {
                reference.write_to(writer, "CatalogReference")?;
            }
            EntityObject::Vehicle(vehicle) => {
                vehicle.write_to(writer, version, warnings)?;
            }
            EntityObject::Pedestrian(pedestrian) => {
                pedestrian.write_to(writer, version, warnings)?;
            }
            EntityObject::MiscObject(object) => {
                object.write_to(writer, version, warnings)?;
            }
            EntityObject::ExternalObjectReference(reference) => {
                if version == OpenScenarioVersion::new(1, 0) {
                    return Err(Error::new(
                        ErrorCode::VersionFeature,
                        "ExternalObjectReference was introduced in OSC 1.1",
                    ));
                }
                reference.write_to(writer)?;
            }
        }

        if self.controllers.len() > 1 && 1 >= version.major() && 1 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "multiple controllers were added in OSC V1.2",
            ));
        }
        for controller in &self.controllers {
            writer
                .write_event(Event::Start(BytesStart::new("ObjectController")))
                .map_err(|error| {
                    Error::xml(format!("failed to write ObjectController: {error}"))
                })?;
            match controller {
                ControllerEntry::CatalogReference(reference) => {
                    reference.write_to(writer, "CatalogReference")?;
                }
                ControllerEntry::Controller(controller) => {
                    controller.write_to(writer, version, warnings)?;
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("ObjectController")))
                .map_err(|error| {
                    Error::xml(format!("failed to write ObjectController: {error}"))
                })?;
        }

        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write ScenarioObject: {error}")))
    }
}
