use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::dynamics_constraints::DynamicsConstraints;
use super::super::enums::{DynamicsShapes, LaneLayerType};
use super::super::license::required_attribute;
use super::super::numeric::{IntegerValue, NumericValue};
use super::super::transition_dynamics::TransitionDynamics;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::enums::{CoordinateSystem, LateralDisplacement};
use super::xml;

fn write_transition_dynamics(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    dynamics: &TransitionDynamics,
    version: OpenScenarioVersion,
) -> Result<(), Error> {
    let xml = dynamics.to_xml_named(name, version)?;
    xml::write_fragment(writer, &xml)
}

/// Selects an entity's preferred lane layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferredLaneLayerAction {
    layer: LaneLayerType,
}

impl PreferredLaneLayerAction {
    pub fn new(layer: LaneLayerType) -> Self {
        Self { layer }
    }

    pub fn layer(&self) -> &LaneLayerType {
        &self.layer
    }
}

impl ActionCodec for PreferredLaneLayerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 4) {
            return Err(xml::version_error("Lane layers require OpenSCENARIO 1.4"));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "RoutingAction", &[])?;
        xml::write_empty(
            writer,
            "PreferredLaneLayerAction",
            &[("layer".to_owned(), self.layer.raw_name().to_owned())],
        )?;
        xml::write_end(writer, "RoutingAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["RoutingAction", "PreferredLaneLayerAction"])?;
        Ok(Self::new(LaneLayerType::parse(required_attribute(
            action, "layer",
        )?)?))
    }
}
impl_action_api!(PreferredLaneLayerAction);

fn lane_change_attributes(
    lane: &IntegerValue,
    layer: Option<&LaneLayerType>,
    version: OpenScenarioVersion,
) -> Result<Vec<(String, String)>, Error> {
    let mut attributes = vec![("value".to_owned(), lane.python_string())];
    if let Some(layer) = layer {
        if !xml::supported_at_least(version, 4) {
            return Err(xml::version_error("Lane layers require OpenSCENARIO 1.4"));
        }
        attributes.push(("layer".to_owned(), layer.raw_name().to_owned()));
    }
    Ok(attributes)
}

/// Changes to an absolute lane number.
#[derive(Debug, Clone, PartialEq)]
pub struct AbsoluteLaneChangeAction {
    lane: IntegerValue,
    transition_dynamics: TransitionDynamics,
    target_lane_offset: Option<NumericValue>,
    layer: Option<LaneLayerType>,
}

impl AbsoluteLaneChangeAction {
    pub fn new(
        lane: IntegerValue,
        transition_dynamics: TransitionDynamics,
        target_lane_offset: Option<NumericValue>,
        layer: Option<LaneLayerType>,
    ) -> Self {
        Self {
            lane,
            transition_dynamics,
            target_lane_offset,
            layer,
        }
    }

    pub fn lane(&self) -> &IntegerValue {
        &self.lane
    }

    pub fn transition_dynamics(&self) -> &TransitionDynamics {
        &self.transition_dynamics
    }

    pub fn target_lane_offset(&self) -> Option<&NumericValue> {
        self.target_lane_offset.as_ref()
    }

    pub fn layer(&self) -> Option<&LaneLayerType> {
        self.layer.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        lane_change_attributes(&self.lane, self.layer.as_ref(), version)
    }
}

impl ActionCodec for AbsoluteLaneChangeAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LateralAction", &[])?;
        let lane_change_attributes = self
            .target_lane_offset
            .as_ref()
            .filter(|offset| offset_is_truthy(offset))
            .map(|offset| vec![("targetLaneOffset".to_owned(), offset.python_string())])
            .unwrap_or_default();
        xml::write_start(writer, "LaneChangeAction", &lane_change_attributes)?;
        write_transition_dynamics(
            writer,
            "LaneChangeActionDynamics",
            &self.transition_dynamics,
            version,
        )?;
        xml::write_start(writer, "LaneChangeTarget", &[])?;
        xml::write_empty(writer, "AbsoluteTargetLane", &self.attributes(version)?)?;
        xml::write_end(writer, "LaneChangeTarget")?;
        xml::write_end(writer, "LaneChangeAction")?;
        xml::write_end(writer, "LateralAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LateralAction", "LaneChangeAction"])?;
        let dynamics = xml::child(action, "LaneChangeActionDynamics")?;
        let target = xml::path(action, &["LaneChangeTarget", "AbsoluteTargetLane"])?;
        Ok(Self::new(
            IntegerValue::parse(required_attribute(target, "value")?)?,
            TransitionDynamics::parse_node(dynamics)?,
            action
                .attribute("targetLaneOffset")
                .map(NumericValue::parse)
                .transpose()?,
            target
                .attribute("layer")
                .map(LaneLayerType::parse)
                .transpose()?,
        ))
    }
}
impl_action_api!(AbsoluteLaneChangeAction);

/// Changes to a lane relative to another entity.
#[derive(Debug, Clone, PartialEq)]
pub struct RelativeLaneChangeAction {
    lane: IntegerValue,
    entity: String,
    transition_dynamics: TransitionDynamics,
    target_lane_offset: Option<NumericValue>,
    layer: Option<LaneLayerType>,
}

impl RelativeLaneChangeAction {
    pub fn new(
        lane: IntegerValue,
        entity: impl Into<String>,
        transition_dynamics: TransitionDynamics,
        target_lane_offset: Option<NumericValue>,
        layer: Option<LaneLayerType>,
    ) -> Self {
        Self {
            lane,
            entity: entity.into(),
            transition_dynamics,
            target_lane_offset,
            layer,
        }
    }

    pub fn lane(&self) -> &IntegerValue {
        &self.lane
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn transition_dynamics(&self) -> &TransitionDynamics {
        &self.transition_dynamics
    }

    pub fn target_lane_offset(&self) -> Option<&NumericValue> {
        self.target_lane_offset.as_ref()
    }

    pub fn layer(&self) -> Option<&LaneLayerType> {
        self.layer.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            ("value".to_owned(), self.lane.python_string()),
            ("entityRef".to_owned(), self.entity.clone()),
        ];
        if let Some(layer) = &self.layer {
            if !xml::supported_at_least(version, 4) {
                return Err(xml::version_error("Lane layers require OpenSCENARIO 1.4"));
            }
            attributes.push(("layer".to_owned(), layer.raw_name().to_owned()));
        }
        Ok(attributes)
    }
}

impl ActionCodec for RelativeLaneChangeAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LateralAction", &[])?;
        let lane_change_attributes = self
            .target_lane_offset
            .as_ref()
            .map(|offset| vec![("targetLaneOffset".to_owned(), offset.python_string())])
            .unwrap_or_default();
        xml::write_start(writer, "LaneChangeAction", &lane_change_attributes)?;
        write_transition_dynamics(
            writer,
            "LaneChangeActionDynamics",
            &self.transition_dynamics,
            version,
        )?;
        xml::write_start(writer, "LaneChangeTarget", &[])?;
        xml::write_empty(writer, "RelativeTargetLane", &self.attributes(version)?)?;
        xml::write_end(writer, "LaneChangeTarget")?;
        xml::write_end(writer, "LaneChangeAction")?;
        xml::write_end(writer, "LateralAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LateralAction", "LaneChangeAction"])?;
        let dynamics = xml::child(action, "LaneChangeActionDynamics")?;
        let target = xml::path(action, &["LaneChangeTarget", "RelativeTargetLane"])?;
        Ok(Self::new(
            IntegerValue::parse(required_attribute(target, "value")?)?,
            required_attribute(target, "entityRef")?,
            TransitionDynamics::parse_node(dynamics)?,
            action
                .attribute("targetLaneOffset")
                .map(NumericValue::parse)
                .transpose()?,
            target
                .attribute("layer")
                .map(LaneLayerType::parse)
                .transpose()?,
        ))
    }
}
impl_action_api!(RelativeLaneChangeAction);

fn offset_dynamics_attributes(
    max_lateral_acc: Option<&NumericValue>,
    shape: &DynamicsShapes,
    version: OpenScenarioVersion,
) -> Result<Vec<(String, String)>, Error> {
    Ok(vec![
        (
            "maxLateralAcc".to_owned(),
            max_lateral_acc
                .map(NumericValue::python_string)
                .unwrap_or_else(|| "None".to_owned()),
        ),
        (
            "dynamicsShape".to_owned(),
            shape.wire_name(version)?.0.to_owned(),
        ),
    ])
}

fn offset_is_truthy(value: &NumericValue) -> bool {
    match value {
        NumericValue::Number(value) => *value != 0.0,
        NumericValue::Expression(value) => !value.is_empty(),
        NumericValue::Unset => false,
    }
}

/// Constrains an entity to an absolute lateral lane offset.
#[derive(Debug, Clone, PartialEq)]
pub struct AbsoluteLaneOffsetAction {
    value: NumericValue,
    shape: DynamicsShapes,
    max_lateral_acceleration: Option<NumericValue>,
    continuous: bool,
}

impl AbsoluteLaneOffsetAction {
    pub fn new(
        value: NumericValue,
        shape: DynamicsShapes,
        max_lateral_acceleration: Option<NumericValue>,
        continuous: bool,
    ) -> Self {
        Self {
            value,
            shape,
            max_lateral_acceleration,
            continuous,
        }
    }

    pub fn value(&self) -> &NumericValue {
        &self.value
    }

    pub fn shape(&self) -> &DynamicsShapes {
        &self.shape
    }

    pub fn max_lateral_acceleration(&self) -> Option<&NumericValue> {
        self.max_lateral_acceleration.as_ref()
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }
}

impl ActionCodec for AbsoluteLaneOffsetAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LateralAction", &[])?;
        xml::write_start(
            writer,
            "LaneOffsetAction",
            &[("continuous".to_owned(), xml::bool_string(self.continuous))],
        )?;
        xml::write_empty(
            writer,
            "LaneOffsetActionDynamics",
            &offset_dynamics_attributes(
                self.max_lateral_acceleration.as_ref(),
                &self.shape,
                version,
            )?,
        )?;
        xml::write_start(writer, "LaneOffsetTarget", &[])?;
        xml::write_empty(
            writer,
            "AbsoluteTargetLaneOffset",
            &[("value".to_owned(), self.value.python_string())],
        )?;
        xml::write_end(writer, "LaneOffsetTarget")?;
        xml::write_end(writer, "LaneOffsetAction")?;
        xml::write_end(writer, "LateralAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LateralAction", "LaneOffsetAction"])?;
        let dynamics = xml::child(action, "LaneOffsetActionDynamics")?;
        let target = xml::path(action, &["LaneOffsetTarget", "AbsoluteTargetLaneOffset"])?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(target, "value")?)?,
            DynamicsShapes::parse(required_attribute(dynamics, "dynamicsShape")?)?,
            dynamics
                .attribute("maxLateralAcc")
                .filter(|value| *value != "None")
                .map(NumericValue::parse)
                .transpose()?,
            xml::bool_attr(action, "continuous")?,
        ))
    }
}
impl_action_api!(AbsoluteLaneOffsetAction);

/// Constrains an entity to a lateral offset relative to another entity.
#[derive(Debug, Clone, PartialEq)]
pub struct RelativeLaneOffsetAction {
    value: NumericValue,
    entity: String,
    shape: DynamicsShapes,
    max_lateral_acceleration: Option<NumericValue>,
    continuous: bool,
}

impl RelativeLaneOffsetAction {
    pub fn new(
        value: NumericValue,
        entity: impl Into<String>,
        shape: DynamicsShapes,
        max_lateral_acceleration: Option<NumericValue>,
        continuous: bool,
    ) -> Self {
        Self {
            value,
            entity: entity.into(),
            shape,
            max_lateral_acceleration,
            continuous,
        }
    }

    pub fn value(&self) -> &NumericValue {
        &self.value
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn shape(&self) -> &DynamicsShapes {
        &self.shape
    }

    pub fn max_lateral_acceleration(&self) -> Option<&NumericValue> {
        self.max_lateral_acceleration.as_ref()
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }
}

impl ActionCodec for RelativeLaneOffsetAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LateralAction", &[])?;
        xml::write_start(
            writer,
            "LaneOffsetAction",
            &[("continuous".to_owned(), xml::bool_string(self.continuous))],
        )?;
        xml::write_empty(
            writer,
            "LaneOffsetActionDynamics",
            &offset_dynamics_attributes(
                self.max_lateral_acceleration.as_ref(),
                &self.shape,
                version,
            )?,
        )?;
        xml::write_start(writer, "LaneOffsetTarget", &[])?;
        xml::write_empty(
            writer,
            "RelativeTargetLaneOffset",
            &[
                ("value".to_owned(), self.value.python_string()),
                ("entityRef".to_owned(), self.entity.clone()),
            ],
        )?;
        xml::write_end(writer, "LaneOffsetTarget")?;
        xml::write_end(writer, "LaneOffsetAction")?;
        xml::write_end(writer, "LateralAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LateralAction", "LaneOffsetAction"])?;
        let dynamics = xml::child(action, "LaneOffsetActionDynamics")?;
        let target = xml::path(action, &["LaneOffsetTarget", "RelativeTargetLaneOffset"])?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(target, "value")?)?,
            required_attribute(target, "entityRef")?,
            DynamicsShapes::parse(required_attribute(dynamics, "dynamicsShape")?)?,
            dynamics
                .attribute("maxLateralAcc")
                .filter(|value| *value != "None")
                .map(NumericValue::parse)
                .transpose()?,
            xml::bool_attr(action, "continuous")?,
        ))
    }
}
impl_action_api!(RelativeLaneOffsetAction);

/// Keeps a lateral distance from another entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LateralDistanceAction {
    entity: String,
    distance: Option<String>,
    freespace: bool,
    continuous: bool,
    dynamics: DynamicsConstraints,
    coordinate_system: CoordinateSystem,
    displacement: LateralDisplacement,
}

impl LateralDistanceAction {
    pub fn new(
        entity: impl Into<String>,
        distance: Option<NumericValue>,
        freespace: bool,
        continuous: bool,
        dynamics: DynamicsConstraints,
        coordinate_system: CoordinateSystem,
        displacement: LateralDisplacement,
    ) -> Self {
        Self {
            entity: entity.into(),
            distance: distance.map(|value| value.python_string()),
            freespace,
            continuous,
            dynamics,
            coordinate_system,
            displacement,
        }
    }

    pub fn with_raw_distance(
        entity: impl Into<String>,
        distance: Option<String>,
        freespace: bool,
        continuous: bool,
        dynamics: DynamicsConstraints,
        coordinate_system: CoordinateSystem,
        displacement: LateralDisplacement,
    ) -> Self {
        Self {
            entity: entity.into(),
            distance,
            freespace,
            continuous,
            dynamics,
            coordinate_system,
            displacement,
        }
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn distance(&self) -> Option<&str> {
        self.distance.as_deref()
    }

    pub fn freespace(&self) -> bool {
        self.freespace
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }

    pub fn dynamics(&self) -> &DynamicsConstraints {
        &self.dynamics
    }

    pub fn coordinate_system(&self) -> &CoordinateSystem {
        &self.coordinate_system
    }

    pub fn displacement(&self) -> &LateralDisplacement {
        &self.displacement
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("freespace".to_owned(), xml::bool_string(self.freespace)),
            ("continuous".to_owned(), xml::bool_string(self.continuous)),
        ];
        if let Some(distance) = &self.distance {
            attributes.push(("distance".to_owned(), distance.clone()));
        }
        if version != OpenScenarioVersion::new(1, 0) {
            attributes.push((
                "coordinateSystem".to_owned(),
                self.coordinate_system.wire_name(version)?.0.to_owned(),
            ));
            attributes.push((
                "displacement".to_owned(),
                self.displacement.wire_name(version)?.0.to_owned(),
            ));
        }
        Ok(attributes)
    }
}

impl ActionCodec for LateralDistanceAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LateralAction", &[])?;
        xml::write_start(writer, "LateralDistanceAction", &self.attributes(version)?)?;
        if self.dynamics.is_filled() {
            let xml = self.dynamics.to_xml(version)?;
            xml::write_fragment(writer, &xml)?;
        }
        xml::write_end(writer, "LateralDistanceAction")?;
        xml::write_end(writer, "LateralAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LateralAction", "LateralDistanceAction"])?;
        let dynamics = xml::optional_child(action, "DynamicConstraints")
            .map(DynamicsConstraints::parse_node)
            .transpose()?
            .unwrap_or_default();
        let coordinate_system = match action.attribute("coordinateSystem") {
            Some(value) => CoordinateSystem::parse(value)?,
            None => CoordinateSystem::entity(),
        };
        let displacement = match action.attribute("displacement") {
            Some(value) => LateralDisplacement::parse(value)?,
            None => LateralDisplacement::any(),
        };
        Ok(Self::with_raw_distance(
            required_attribute(action, "entityRef")?,
            action.attribute("distance").map(str::to_owned),
            xml::bool_attr(action, "freespace")?,
            xml::bool_attr(action, "continuous")?,
            dynamics,
            coordinate_system,
            displacement,
        ))
    }
}
impl_action_api!(LateralDistanceAction);
