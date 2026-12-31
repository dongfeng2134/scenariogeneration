use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::position_basic::Position;
use super::super::utilities::{AnimationType, Color, FinalSpeed, LightState, UserDefinedLight};
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::enums::{LightMode, VehicleLightType};
use super::xml;

fn write_position(
    writer: &mut Writer<Vec<u8>>,
    position: &Position,
    element_name: &str,
    version: OpenScenarioVersion,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let (position_xml, position_warnings) = position.to_xml_with_warnings(element_name, version)?;
    warnings.extend(position_warnings);
    xml::write_fragment(writer, &position_xml)
}

/// Light selector accepted by [`LightStateAction`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightType {
    Vehicle(VehicleLightType),
    UserDefined(UserDefinedLight),
}

/// Controls a vehicle or user-defined light.
#[derive(Debug, Clone, PartialEq)]
pub struct LightStateAction {
    light_type: LightType,
    light_state: LightState,
    transition_time: NumericValue,
}

impl LightStateAction {
    pub fn new(
        light_type: LightType,
        light_state: LightState,
        transition_time: NumericValue,
    ) -> Self {
        Self {
            light_type,
            light_state,
            transition_time,
        }
    }

    pub fn from_parts(
        light_type: LightType,
        mode: LightMode,
        transition_time: NumericValue,
        flashing_off_duration: Option<NumericValue>,
        flashing_on_duration: Option<NumericValue>,
        intensity: Option<NumericValue>,
        color: Option<Color>,
    ) -> Self {
        Self::new(
            light_type,
            LightState::new(
                mode,
                color,
                intensity,
                flashing_off_duration,
                flashing_on_duration,
            ),
            transition_time,
        )
    }

    pub fn light_type(&self) -> &LightType {
        &self.light_type
    }

    pub fn light_state(&self) -> &LightState {
        &self.light_state
    }

    pub fn transition_time(&self) -> &NumericValue {
        &self.transition_time
    }
}

impl ActionCodec for LightStateAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "AppearanceAction", &[])?;
        xml::write_start(
            writer,
            "LightStateAction",
            &[(
                "transitionTime".to_owned(),
                self.transition_time.python_string(),
            )],
        )?;
        let (state, mut state_warnings) = self.light_state.to_xml_with_warnings(version)?;
        warnings.append(&mut state_warnings);
        xml::write_fragment(writer, &state)?;
        xml::write_start(writer, "LightType", &[])?;
        match &self.light_type {
            LightType::Vehicle(light_type) => {
                xml::write_empty(
                    writer,
                    "VehicleLight",
                    &[(
                        "vehicleLightType".to_owned(),
                        light_type.wire_name(version)?.0.to_owned(),
                    )],
                )?;
            }
            LightType::UserDefined(light_type) => {
                xml::write_fragment(writer, &light_type.to_xml(version)?)?;
            }
        }
        xml::write_end(writer, "LightType")?;
        xml::write_end(writer, "LightStateAction")?;
        xml::write_end(writer, "AppearanceAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["AppearanceAction", "LightStateAction"])?;
        let state_node = xml::child(action, "LightState")?;
        let light_type = if let Some(vehicle) =
            xml::optional_child(xml::child(action, "LightType")?, "VehicleLight")
        {
            LightType::Vehicle(VehicleLightType::parse(required_attribute(
                vehicle,
                "vehicleLightType",
            )?)?)
        } else if let Some(user_defined) =
            xml::optional_child(xml::child(action, "LightType")?, "UserDefinedLight")
        {
            LightType::UserDefined(UserDefinedLight::parse_xml(
                &xml::node_xml(user_defined)?,
                version,
            )?)
        } else {
            return Err(Error::missing_field("VehicleLight", "LightType"));
        };
        Ok(Self::new(
            light_type,
            LightState::parse_xml(&xml::node_xml(state_node)?, version)?,
            NumericValue::parse(required_attribute(action, "transitionTime")?)?,
        ))
    }
}
impl_action_api!(LightStateAction);

/// Applies a component, pedestrian or file animation.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationAction {
    animation_type: AnimationType,
    duration: Option<NumericValue>,
    looping: Option<bool>,
    state: Option<NumericValue>,
}

impl AnimationAction {
    pub fn new(
        animation_type: AnimationType,
        duration: Option<NumericValue>,
        looping: Option<bool>,
        state: Option<NumericValue>,
    ) -> Self {
        Self {
            animation_type,
            duration,
            looping,
            state,
        }
    }

    pub fn animation_type(&self) -> &AnimationType {
        &self.animation_type
    }

    pub fn duration(&self) -> Option<&NumericValue> {
        self.duration.as_ref()
    }

    pub fn looping(&self) -> Option<bool> {
        self.looping
    }

    pub fn state(&self) -> Option<&NumericValue> {
        self.state.as_ref()
    }
}

impl ActionCodec for AnimationAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let mut attributes = Vec::new();
        if let Some(duration) = &self.duration {
            attributes.push(("animationDuration".to_owned(), duration.python_string()));
        }
        if let Some(looping) = self.looping {
            attributes.push(("loop".to_owned(), xml::bool_string(looping)));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "AppearanceAction", &[])?;
        xml::write_start(writer, "AnimationAction", &attributes)?;
        xml::write_start(writer, "AnimationType", &[])?;
        xml::write_fragment(writer, &self.animation_type.to_xml(version)?)?;
        xml::write_end(writer, "AnimationType")?;
        if let Some(state) = &self.state {
            xml::write_empty(
                writer,
                "AnimationState",
                &[("state".to_owned(), state.python_string())],
            )?;
        }
        xml::write_end(writer, "AnimationAction")?;
        xml::write_end(writer, "AppearanceAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["AppearanceAction", "AnimationAction"])?;
        let animation = xml::child(action, "AnimationType")?
            .children()
            .find(roxmltree::Node::is_element)
            .ok_or_else(|| Error::missing_field("AnimationType", "AnimationAction"))?;
        Ok(Self::new(
            AnimationType::parse_xml(&xml::node_xml(animation)?, version)?,
            action
                .attribute("animationDuration")
                .map(NumericValue::parse)
                .transpose()?,
            action.attribute("loop").map(xml::parse_bool).transpose()?,
            xml::optional_child(action, "AnimationState")
                .map(|state| NumericValue::parse(required_attribute(state, "state")?))
                .transpose()?,
        ))
    }
}
impl_action_api!(AnimationAction);

/// Synchronizes the reference entity with another entity's trajectory target.
#[derive(Debug, Clone, PartialEq)]
pub struct SynchronizeAction {
    entity: String,
    entity_position: Position,
    target_position: Position,
    target_tolerance_master: Option<NumericValue>,
    target_tolerance: Option<NumericValue>,
    final_speed: Option<FinalSpeed>,
}

impl SynchronizeAction {
    pub fn new(
        entity: impl Into<String>,
        entity_position: Position,
        target_position: Position,
        target_tolerance_master: Option<NumericValue>,
        target_tolerance: Option<NumericValue>,
        final_speed: Option<FinalSpeed>,
    ) -> Self {
        Self {
            entity: entity.into(),
            entity_position,
            target_position,
            target_tolerance_master,
            target_tolerance,
            final_speed,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = vec![("masterEntityRef".to_owned(), self.entity.clone())];
        if version == OpenScenarioVersion::new(1, 0) {
            return attributes;
        }
        if let Some(value) = &self.target_tolerance_master {
            attributes.push(("targetToleranceMaster".to_owned(), value.python_string()));
        }
        if let Some(value) = &self.target_tolerance {
            attributes.push(("targetTolerance".to_owned(), value.python_string()));
        }
        attributes
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn entity_position(&self) -> &Position {
        &self.entity_position
    }

    pub fn target_position(&self) -> &Position {
        &self.target_position
    }

    pub fn target_tolerance_master(&self) -> Option<&NumericValue> {
        self.target_tolerance_master.as_ref()
    }

    pub fn target_tolerance(&self) -> Option<&NumericValue> {
        self.target_tolerance.as_ref()
    }

    pub fn final_speed(&self) -> Option<&FinalSpeed> {
        self.final_speed.as_ref()
    }
}

impl ActionCodec for SynchronizeAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "SynchronizeAction", &self.attributes(version))?;
        write_position(
            writer,
            &self.entity_position,
            "TargetPositionMaster",
            version,
            warnings,
        )?;
        write_position(
            writer,
            &self.target_position,
            "TargetPosition",
            version,
            warnings,
        )?;
        if let Some(speed) = &self.final_speed {
            xml::write_fragment(writer, &speed.to_xml(version)?)?;
        }
        xml::write_end(writer, "SynchronizeAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "SynchronizeAction")?;
        let entity_position = xml::node_xml(xml::child(action, "TargetPositionMaster")?)?;
        let target_position = xml::node_xml(xml::child(action, "TargetPosition")?)?;
        let final_speed = xml::optional_child(action, "FinalSpeed")
            .map(|node| FinalSpeed::parse_xml(&xml::node_xml(node)?, version))
            .transpose()?;
        Ok(Self::new(
            required_attribute(action, "masterEntityRef")?,
            Position::parse_xml(&entity_position, version)?,
            Position::parse_xml(&target_position, version)?,
            action
                .attribute("targetToleranceMaster")
                .map(NumericValue::parse)
                .transpose()?,
            action
                .attribute("targetTolerance")
                .map(NumericValue::parse)
                .transpose()?,
            final_speed,
        ))
    }
}
impl_action_api!(SynchronizeAction);
