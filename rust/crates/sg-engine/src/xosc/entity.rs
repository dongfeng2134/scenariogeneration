use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedXml, Warning};
use super::entity_ref::EntityRef;
use super::enums::ObjectType;
use super::license::required_attribute;
use super::version::OpenScenarioVersion;

/// Selection of entities by type or by explicit entity reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityMembers {
    ObjectTypes(Vec<ObjectType>),
    References(Vec<EntityRef>),
}

/// OpenSCENARIO EntitySelection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    name: String,
    members: EntityMembers,
}

impl Entity {
    pub fn from_object_types(name: impl Into<String>, object_types: Vec<ObjectType>) -> Self {
        Self {
            name: name.into(),
            members: EntityMembers::ObjectTypes(object_types),
        }
    }

    pub fn from_entity_refs(name: impl Into<String>, entity_refs: Vec<EntityRef>) -> Self {
        Self {
            name: name.into(),
            members: EntityMembers::References(entity_refs),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn members(&self) -> &EntityMembers {
        &self.members
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![("name", self.name())]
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
        let mut root = BytesStart::new("EntitySelection");
        root.push_attribute(("name", self.name.as_str()));
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write EntitySelection: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("Members")))
            .map_err(|error| Error::xml(format!("failed to write Members: {error}")))?;

        match &self.members {
            EntityMembers::References(entity_refs) => {
                for entity_ref in entity_refs {
                    entity_ref.write_to(writer, "EntityRef")?;
                }
            }
            EntityMembers::ObjectTypes(object_types) => {
                for object_type in object_types {
                    let (name, object_warnings) = object_type.wire_name(version)?;
                    warnings.extend(object_warnings);
                    let mut element = BytesStart::new("ByType");
                    element.push_attribute(("objectType", name));
                    writer
                        .write_event(Event::Empty(element))
                        .map_err(|error| Error::xml(format!("failed to write ByType: {error}")))?;
                }
            }
        }

        writer
            .write_event(Event::End(BytesEnd::new("Members")))
            .map_err(|error| Error::xml(format!("failed to write Members: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("EntitySelection")))
            .map_err(|error| Error::xml(format!("failed to write EntitySelection: {error}")))?;

        Ok(())
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("EntitySelection") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `EntitySelection`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let name = required_attribute(root, "name")?;
        let members = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Members"))
            .ok_or_else(|| Error::missing_field("Members", "EntitySelection"))?;

        let by_types: Vec<_> = members
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ByType"))
            .collect();
        if !by_types.is_empty() {
            let mut object_types = Vec::with_capacity(by_types.len());
            for by_type in by_types {
                object_types.push(ObjectType::parse(required_attribute(
                    by_type,
                    "objectType",
                )?)?);
            }
            return Ok(Self::from_object_types(name, object_types));
        }

        let by_ref: Vec<_> = members
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("EntityRef"))
            .collect();
        if !by_ref.is_empty() {
            let mut entity_refs = Vec::with_capacity(by_ref.len());
            for entity_ref in by_ref {
                entity_refs.push(EntityRef::parse_node(entity_ref)?);
            }
            return Ok(Self::from_entity_refs(name, entity_refs));
        }

        Err(Error::validation(
            "Members must contain ByType or EntityRef elements",
        ))
    }
}
