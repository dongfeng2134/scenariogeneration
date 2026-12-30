use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::catalog_reference::CatalogReference;
use super::controller::Controller;
use super::diagnostics::Warning;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::pedestrian::Pedestrian;
use super::properties::Properties;
use super::vehicle::Vehicle;
use super::version::OpenScenarioVersion;

fn find_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

fn append_rendered(writer: &mut Writer<Vec<u8>>, xml: &str) -> Result<(), Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse generated XML: {error}")))?;
    append_node(writer, document.root_element())
}

fn append_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in node.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}

fn finish(
    writer: Writer<Vec<u8>>,
    warnings: Vec<Warning>,
) -> Result<(String, Vec<Warning>), Error> {
    let xml = String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
    Ok((xml, warnings))
}

/// Entity object accepted by {@link EntityDistributionEntry}.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DistributionEntity {
    CatalogReference(CatalogReference),
    Vehicle(Box<Vehicle>),
    Pedestrian(Box<Pedestrian>),
}

impl DistributionEntity {
    fn parse_node(
        template: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if let Some(reference) = template
            .children()
            .find(|child| child.is_element() && child.has_tag_name("CatalogReference"))
        {
            return CatalogReference::parse_node(reference).map(Self::CatalogReference);
        }
        if let Some(vehicle) = template
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Vehicle"))
        {
            return Vehicle::parse_node(vehicle).map(|vehicle| Self::Vehicle(Box::new(vehicle)));
        }
        if let Some(pedestrian) = template
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Pedestrian"))
        {
            return Pedestrian::parse_node(pedestrian)
                .map(|pedestrian| Self::Pedestrian(Box::new(pedestrian)));
        }
        let _ = version;
        Err(Error::new(
            ErrorCode::XmlStructure,
            "EntityDistributionEntry does not contain a valid EntityObject",
        ))
    }

    fn append(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference"),
            Self::Vehicle(vehicle) => {
                let rendered = vehicle.to_xml(version)?;
                warnings.extend_from_slice(rendered.warnings());
                append_rendered(writer, rendered.xml())
            }
            Self::Pedestrian(pedestrian) => {
                let rendered = pedestrian.to_xml(version)?;
                warnings.extend_from_slice(rendered.warnings());
                append_rendered(writer, rendered.xml())
            }
        }
    }
}

/// Controller reference accepted by {@link EntityDistributionEntry}.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DistributionController {
    CatalogReference(CatalogReference),
    Controller(Controller),
}

impl DistributionController {
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if let Some(controller) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Controller"))
        {
            return Controller::parse_node(controller).map(Self::Controller);
        }
        if let Some(reference) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("CatalogReference"))
        {
            return CatalogReference::parse_node(reference).map(Self::CatalogReference);
        }
        Err(Error::missing_field("Controller", node.tag_name().name()))
    }

    fn append(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference"),
            Self::Controller(controller) => {
                let rendered = controller.to_xml(version)?;
                warnings.extend_from_slice(rendered.warnings());
                append_rendered(writer, rendered.xml())
            }
        }
    }
}

/// One weighted entity template in an entity distribution.
#[derive(Debug, Clone)]
pub struct EntityDistributionEntry {
    weight: NumericValue,
    entity_object: DistributionEntity,
    controllers: Vec<DistributionController>,
}

impl PartialEq for EntityDistributionEntry {
    fn eq(&self, other: &Self) -> bool {
        self.weight.python_string() == other.weight.python_string()
            && self.entity_object == other.entity_object
            && self.controllers == other.controllers
    }
}
impl Eq for EntityDistributionEntry {}

impl EntityDistributionEntry {
    pub fn new(
        weight: NumericValue,
        entity_object: DistributionEntity,
        controllers: Vec<DistributionController>,
    ) -> Self {
        Self {
            weight,
            entity_object,
            controllers,
        }
    }

    pub fn weight(&self) -> &NumericValue {
        &self.weight
    }

    pub fn entity_object(&self) -> &DistributionEntity {
        &self.entity_object
    }

    pub fn controllers(&self) -> &[DistributionController] {
        &self.controllers
    }
}

/// Weighted entity distribution introduced in OpenSCENARIO 1.3.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntityDistribution {
    entries: Vec<EntityDistributionEntry>,
}

impl EntityDistribution {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[EntityDistributionEntry] {
        &self.entries
    }

    pub fn add_entry(
        &mut self,
        weight: NumericValue,
        entity_object: DistributionEntity,
        controllers: Vec<DistributionController>,
    ) -> Result<&mut Self, Error> {
        if let NumericValue::Number(weight) = &weight
            && *weight < 0.0
        {
            return Err(Error::validation("Weight must be a non-negative value"));
        }
        self.entries.push(EntityDistributionEntry::new(
            weight,
            entity_object,
            controllers,
        ));
        Ok(self)
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if !(1 <= version.major() && 3 <= version.minor()) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "EntityDistribution was introduced in OpenSCENARIO V1.3",
            ));
        }
        if self.entries.is_empty() {
            return Err(Error::validation(
                "EntityDistribution must contain at least one EntityDistributionEntry",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        writer
            .write_event(Event::Start(BytesStart::new("EntityDistribution")))
            .map_err(|error| Error::xml(format!("failed to write EntityDistribution: {error}")))?;
        for entry in &self.entries {
            let mut element = BytesStart::new("EntityDistributionEntry");
            element.push_attribute(("weight", entry.weight.python_string().as_str()));
            writer.write_event(Event::Start(element)).map_err(|error| {
                Error::xml(format!("failed to write EntityDistributionEntry: {error}"))
            })?;
            writer
                .write_event(Event::Start(BytesStart::new("ScenarioObjectTemplate")))
                .map_err(|error| {
                    Error::xml(format!("failed to write ScenarioObjectTemplate: {error}"))
                })?;
            entry
                .entity_object
                .append(&mut writer, version, &mut warnings)?;
            for controller in &entry.controllers {
                writer
                    .write_event(Event::Start(BytesStart::new("ObjectController")))
                    .map_err(|error| {
                        Error::xml(format!("failed to write ObjectController: {error}"))
                    })?;
                controller.append(&mut writer, version, &mut warnings)?;
                writer
                    .write_event(Event::End(BytesEnd::new("ObjectController")))
                    .map_err(|error| {
                        Error::xml(format!("failed to write ObjectController: {error}"))
                    })?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("ScenarioObjectTemplate")))
                .map_err(|error| {
                    Error::xml(format!("failed to write ScenarioObjectTemplate: {error}"))
                })?;
            writer
                .write_event(Event::End(BytesEnd::new("EntityDistributionEntry")))
                .map_err(|error| {
                    Error::xml(format!("failed to write EntityDistributionEntry: {error}"))
                })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("EntityDistribution")))
            .map_err(|error| Error::xml(format!("failed to write EntityDistribution: {error}")))?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("EntityDistribution") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `EntityDistribution`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let mut distribution = Self::new();
        for entry in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("EntityDistributionEntry"))
        {
            let weight = NumericValue::parse(required_attribute(entry, "weight")?)?;
            let template = find_child(entry, "ScenarioObjectTemplate")?;
            let entity_object = DistributionEntity::parse_node(template, version)?;
            let mut controllers = Vec::new();
            for controller in template
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("ObjectController"))
            {
                controllers.push(DistributionController::parse_node(controller)?);
            }
            distribution.entries.push(EntityDistributionEntry::new(
                weight,
                entity_object,
                controllers,
            ));
        }
        Ok(distribution)
    }
}

/// One weighted traffic distribution entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficDistributionEntry {
    weight: String,
    entity_distribution: EntityDistribution,
    properties: Option<Properties>,
}

impl TrafficDistributionEntry {
    pub fn weight(&self) -> &str {
        &self.weight
    }

    pub fn entity_distribution(&self) -> &EntityDistribution {
        &self.entity_distribution
    }

    pub fn properties(&self) -> Option<&Properties> {
        self.properties.as_ref()
    }
}

/// Weighted traffic distribution introduced in OpenSCENARIO 1.3.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrafficDistribution {
    entries: Vec<TrafficDistributionEntry>,
}

impl TrafficDistribution {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[TrafficDistributionEntry] {
        &self.entries
    }

    pub fn add_entry(
        &mut self,
        weight: impl Into<String>,
        entity_distribution: EntityDistribution,
        properties: Option<Properties>,
    ) -> Result<&mut Self, Error> {
        let weight = weight.into();
        if let NumericValue::Number(number) = NumericValue::parse(&weight)?
            && number < 0.0
        {
            return Err(Error::validation("Weight must be a non-negative value"));
        }
        self.entries.push(TrafficDistributionEntry {
            weight,
            entity_distribution,
            properties,
        });
        Ok(self)
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if !(1 <= version.major() && 3 <= version.minor()) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "TrafficDistribution was introduced in OpenSCENARIO V1.3",
            ));
        }
        if self.entries.is_empty() {
            return Err(Error::validation(
                "TrafficDistribution must contain at least one TrafficDistributionEntry",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        writer
            .write_event(Event::Start(BytesStart::new("TrafficDistribution")))
            .map_err(|error| Error::xml(format!("failed to write TrafficDistribution: {error}")))?;
        for entry in &self.entries {
            let mut element = BytesStart::new("TrafficDistributionEntry");
            element.push_attribute(("weight", entry.weight.as_str()));
            writer.write_event(Event::Start(element)).map_err(|error| {
                Error::xml(format!("failed to write TrafficDistributionEntry: {error}"))
            })?;
            let (xml, mut entry_warnings) =
                entry.entity_distribution.to_xml_with_warnings(version)?;
            warnings.append(&mut entry_warnings);
            append_rendered(&mut writer, &xml)?;
            if let Some(properties) = &entry.properties
                && let Some(xml) = properties.to_xml(version)?
            {
                append_rendered(&mut writer, &xml)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("TrafficDistributionEntry")))
                .map_err(|error| {
                    Error::xml(format!("failed to write TrafficDistributionEntry: {error}"))
                })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("TrafficDistribution")))
            .map_err(|error| Error::xml(format!("failed to write TrafficDistribution: {error}")))?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("TrafficDistribution") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `TrafficDistribution`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let mut distribution = Self::new();
        for entry in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("TrafficDistributionEntry"))
        {
            let weight = NumericValue::parse(required_attribute(entry, "weight")?)
                .map(|value| value.python_string())
                .map_err(|_| {
                    Error::invalid_attribute(
                        "weight",
                        entry.attribute("weight").unwrap_or(""),
                        "a number",
                    )
                })?;
            let entity = find_child(entry, "EntityDistribution")?;
            let entity_distribution = {
                let mut writer = Writer::new(Vec::new());
                append_node(&mut writer, entity)?;
                let xml = String::from_utf8(writer.into_inner()).map_err(|error| {
                    Error::xml(format!("serialized XML is not valid UTF-8: {error}"))
                })?;
                EntityDistribution::parse_xml(&xml, version)?
            };
            let properties = entry
                .children()
                .find(|child| child.is_element() && child.has_tag_name("Properties"))
                .map(|node| {
                    let mut writer = Writer::new(Vec::new());
                    append_node(&mut writer, node)?;
                    let xml = String::from_utf8(writer.into_inner()).map_err(|error| {
                        Error::xml(format!("serialized XML is not valid UTF-8: {error}"))
                    })?;
                    Properties::parse_xml(&xml)
                })
                .transpose()?;
            distribution.entries.push(TrafficDistributionEntry {
                weight,
                entity_distribution,
                properties,
            });
        }
        Ok(distribution)
    }
}
