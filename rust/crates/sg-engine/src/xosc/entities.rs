use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::RenderedXml;
use super::entity::Entity;
use super::entity_ref::EntityRef;
use super::enums::ObjectType;
use super::scenario_object::ScenarioObject;
use super::version::OpenScenarioVersion;

/// OpenSCENARIO Entities collection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entities {
    scenario_objects: Vec<ScenarioObject>,
    entities: Vec<Entity>,
}

impl Entities {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn scenario_objects(&self) -> &[ScenarioObject] {
        &self.scenario_objects
    }

    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    pub fn add_scenario_object(&mut self, scenario_object: ScenarioObject) -> &mut Self {
        self.scenario_objects.push(scenario_object);
        self
    }

    pub fn add_entity_by_type(
        &mut self,
        name: impl Into<String>,
        object_types: Vec<ObjectType>,
    ) -> &mut Self {
        self.entities
            .push(Entity::from_object_types(name, object_types));
        self
    }

    pub fn add_entity_by_ref(
        &mut self,
        name: impl Into<String>,
        entity_ref: EntityRef,
    ) -> &mut Self {
        self.entities
            .push(Entity::from_entity_refs(name, vec![entity_ref]));
        self
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        writer
            .write_event(Event::Start(BytesStart::new("Entities")))
            .map_err(|error| Error::xml(format!("failed to write Entities: {error}")))?;
        for scenario_object in &self.scenario_objects {
            scenario_object.write_to_named(
                &mut writer,
                "ScenarioObject",
                version,
                &mut warnings,
            )?;
        }
        for entity in &self.entities {
            entity.write_to(&mut writer, version, &mut warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Entities")))
            .map_err(|error| Error::xml(format!("failed to write Entities: {error}")))?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("Entities") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `Entities`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let mut entities = Self::new();
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ScenarioObject") {
                entities
                    .scenario_objects
                    .push(ScenarioObject::parse_node(child)?);
            } else if child.has_tag_name("EntitySelection") {
                entities.entities.push(Entity::parse_node(child)?);
            }
        }
        Ok(entities)
    }
}
