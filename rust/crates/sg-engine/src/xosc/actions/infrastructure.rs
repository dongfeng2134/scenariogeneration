use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::position_basic::Position;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

/// Sets one traffic signal to a named state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalStateAction {
    name: String,
    state: String,
}

impl TrafficSignalStateAction {
    pub fn new(name: impl Into<String>, state: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: state.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            ("state".to_owned(), self.state.clone()),
        ]
    }
}

impl ActionCodec for TrafficSignalStateAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(writer, "InfrastructureAction", &[])?;
        xml::write_start(writer, "TrafficSignalAction", &[])?;
        xml::write_empty(writer, "TrafficSignalStateAction", &self.attributes())?;
        xml::write_end(writer, "TrafficSignalAction")?;
        xml::write_end(writer, "InfrastructureAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(
            node,
            &[
                "InfrastructureAction",
                "TrafficSignalAction",
                "TrafficSignalStateAction",
            ],
        )?;
        Ok(Self::new(
            required_attribute(action, "name")?,
            required_attribute(action, "state")?,
        ))
    }
}
impl_action_api!(TrafficSignalStateAction);

/// Selects a phase of a traffic signal controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalControllerAction {
    phase: String,
    traffic_signal_controller_ref: String,
}

impl TrafficSignalControllerAction {
    pub fn new(phase: impl Into<String>, traffic_signal_controller_ref: impl Into<String>) -> Self {
        Self {
            phase: phase.into(),
            traffic_signal_controller_ref: traffic_signal_controller_ref.into(),
        }
    }

    pub fn phase(&self) -> &str {
        &self.phase
    }

    pub fn traffic_signal_controller_ref(&self) -> &str {
        &self.traffic_signal_controller_ref
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("phase".to_owned(), self.phase.clone()),
            (
                "trafficSignalControllerRef".to_owned(),
                self.traffic_signal_controller_ref.clone(),
            ),
        ]
    }
}

impl ActionCodec for TrafficSignalControllerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(writer, "InfrastructureAction", &[])?;
        xml::write_start(writer, "TrafficSignalAction", &[])?;
        xml::write_empty(writer, "TrafficSignalControllerAction", &self.attributes())?;
        xml::write_end(writer, "TrafficSignalAction")?;
        xml::write_end(writer, "InfrastructureAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(
            node,
            &[
                "InfrastructureAction",
                "TrafficSignalAction",
                "TrafficSignalControllerAction",
            ],
        )?;
        Ok(Self::new(
            required_attribute(action, "phase")?,
            required_attribute(action, "trafficSignalControllerRef")?,
        ))
    }
}
impl_action_api!(TrafficSignalControllerAction);

/// Adds an entity at a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddEntityAction {
    entity_ref: String,
    position: Position,
}

impl AddEntityAction {
    pub fn new(entity_ref: impl Into<String>, position: Position) -> Self {
        Self {
            entity_ref: entity_ref.into(),
            position,
        }
    }

    pub fn entity_ref(&self) -> &str {
        &self.entity_ref
    }

    pub fn position(&self) -> &Position {
        &self.position
    }
}

impl ActionCodec for AddEntityAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "EntityAction",
            &[("entityRef".to_owned(), self.entity_ref.clone())],
        )?;
        xml::write_start(writer, "AddEntityAction", &[])?;
        let (position_xml, position_warnings) =
            self.position.to_xml_with_warnings("Position", version)?;
        warnings.extend(position_warnings);
        xml::write_fragment(writer, &position_xml)?;
        xml::write_end(writer, "AddEntityAction")?;
        xml::write_end(writer, "EntityAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let entity = xml::child(node, "EntityAction")?;
        let position = xml::path(entity, &["AddEntityAction", "Position"])?;
        Ok(Self::new(
            required_attribute(entity, "entityRef")?,
            Position::parse_xml(&xml::node_xml(position)?, version)?,
        ))
    }
}
impl_action_api!(AddEntityAction);

/// Removes an entity from the scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteEntityAction {
    entity_ref: String,
}

impl DeleteEntityAction {
    pub fn new(entity_ref: impl Into<String>) -> Self {
        Self {
            entity_ref: entity_ref.into(),
        }
    }

    pub fn entity_ref(&self) -> &str {
        &self.entity_ref
    }
}

impl ActionCodec for DeleteEntityAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "EntityAction",
            &[("entityRef".to_owned(), self.entity_ref.clone())],
        )?;
        xml::write_empty(writer, "DeleteEntityAction", &[])?;
        xml::write_end(writer, "EntityAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let entity = xml::child(node, "EntityAction")?;
        xml::child(entity, "DeleteEntityAction")?;
        Ok(Self::new(required_attribute(entity, "entityRef")?))
    }
}
impl_action_api!(DeleteEntityAction);

/// Stops a named traffic source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficStopAction {
    name: Option<String>,
}

impl TrafficStopAction {
    pub fn new(name: Option<String>) -> Self {
        Self { name }
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        if version.minor() == 0 {
            return Err(xml::version_error(
                "TrafficStopAction was introduced in OpenSCENARIO V1.1",
            ));
        }
        Ok(self
            .name
            .as_ref()
            .filter(|name| !name.is_empty())
            .map(|name| vec![("trafficName".to_owned(), name.clone())])
            .unwrap_or_default())
    }
}

impl ActionCodec for TrafficStopAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(writer, "TrafficAction", &self.attributes(version)?)?;
        xml::write_empty(writer, "TrafficStopAction", &[])?;
        xml::write_end(writer, "TrafficAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "TrafficAction")?;
        xml::child(action, "TrafficStopAction")?;
        Ok(Self::new(Some(
            required_attribute(action, "trafficName")?.to_owned(),
        )))
    }
}
impl_action_api!(TrafficStopAction);
