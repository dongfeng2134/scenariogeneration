use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;
use super::appearance::{AnimationAction, LightStateAction, SynchronizeAction};
use super::common::ActionCodec;
use super::controller::{
    ActivateControllerAction, AssignControllerAction, ControllerAction,
    OverrideControllerValueAction,
};
use super::custom::{SetMonitorAction, UserDefinedAction};
use super::infrastructure::{
    AddEntityAction, DeleteEntityAction, TrafficSignalControllerAction, TrafficSignalStateAction,
    TrafficStopAction,
};
use super::lateral::{
    AbsoluteLaneChangeAction, AbsoluteLaneOffsetAction, LateralDistanceAction,
    PreferredLaneLayerAction, RelativeLaneChangeAction, RelativeLaneOffsetAction,
};
use super::longitudinal::{
    AbsoluteSpeedAction, LongitudinalDistanceAction, RelativeSpeedAction, SpeedProfileAction,
};
use super::routing::{
    AcquirePositionAction, AssignRouteAction, FollowTrajectoryAction, RandomRouteAction,
    TeleportAction,
};
use super::traffic::{
    EnvironmentAction, TrafficAreaAction, TrafficSinkAction, TrafficSourceAction,
    TrafficSwarmAction,
};
use super::trailer::{ConnectTrailerAction, DisconnectTrailerAction};
use super::variables::{
    ParameterAddAction, ParameterMultiplyAction, ParameterSetAction, VariableAddAction,
    VariableMultiplyAction, VariableSetAction,
};
use super::visibility::VisibilityAction;
use super::xml;

fn has_path(node: roxmltree::Node<'_, '_>, path: &[&str]) -> bool {
    let mut current = node;
    for tag in path {
        let Some(next) = xml::optional_child(current, tag) else {
            return false;
        };
        current = next;
    }
    true
}

/// Any OpenSCENARIO private action.
#[derive(Debug, Clone)]
pub enum PrivateAction {
    AbsoluteSpeed(AbsoluteSpeedAction),
    RelativeSpeed(RelativeSpeedAction),
    LongitudinalDistance(LongitudinalDistanceAction),
    SpeedProfile(SpeedProfileAction),
    PreferredLaneLayer(PreferredLaneLayerAction),
    AbsoluteLaneChange(AbsoluteLaneChangeAction),
    RelativeLaneChange(RelativeLaneChangeAction),
    AbsoluteLaneOffset(AbsoluteLaneOffsetAction),
    RelativeLaneOffset(RelativeLaneOffsetAction),
    LateralDistance(LateralDistanceAction),
    Teleport(TeleportAction),
    RandomRoute(RandomRouteAction),
    AssignRoute(AssignRouteAction),
    AcquirePosition(AcquirePositionAction),
    FollowTrajectory(FollowTrajectoryAction),
    Controller(ControllerAction),
    ActivateController(ActivateControllerAction),
    AssignController(AssignControllerAction),
    OverrideControllerValue(OverrideControllerValueAction),
    Visibility(VisibilityAction),
    Synchronize(SynchronizeAction),
    LightState(LightStateAction),
    Animation(AnimationAction),
    ConnectTrailer(ConnectTrailerAction),
    DisconnectTrailer(DisconnectTrailerAction),
}

impl PartialEq for PrivateAction {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::AbsoluteSpeed(left), Self::AbsoluteSpeed(right)) => left == right,
            (Self::RelativeSpeed(left), Self::RelativeSpeed(right)) => left == right,
            (Self::LongitudinalDistance(left), Self::LongitudinalDistance(right)) => left == right,
            (Self::SpeedProfile(left), Self::SpeedProfile(right)) => left == right,
            (Self::PreferredLaneLayer(left), Self::PreferredLaneLayer(right)) => left == right,
            (Self::AbsoluteLaneChange(left), Self::AbsoluteLaneChange(right)) => left == right,
            (Self::RelativeLaneChange(left), Self::RelativeLaneChange(right)) => left == right,
            (Self::AbsoluteLaneOffset(left), Self::AbsoluteLaneOffset(right)) => left == right,
            (Self::RelativeLaneOffset(left), Self::RelativeLaneOffset(right)) => left == right,
            (Self::LateralDistance(left), Self::LateralDistance(right)) => left == right,
            (Self::Teleport(left), Self::Teleport(right)) => left == right,
            (Self::RandomRoute(left), Self::RandomRoute(right)) => left == right,
            (Self::AssignRoute(left), Self::AssignRoute(right)) => left == right,
            (Self::AcquirePosition(left), Self::AcquirePosition(right)) => left == right,
            (Self::FollowTrajectory(left), Self::FollowTrajectory(right)) => left == right,
            (Self::Controller(left), Self::Controller(right)) => left == right,
            (Self::ActivateController(left), Self::ActivateController(right)) => left == right,
            (Self::AssignController(left), Self::AssignController(right)) => left == right,
            (Self::OverrideControllerValue(left), Self::OverrideControllerValue(right)) => {
                left == right
            }
            (Self::Visibility(left), Self::Visibility(right)) => left == right,
            (Self::Synchronize(left), Self::Synchronize(right)) => left == right,
            (Self::LightState(left), Self::LightState(right)) => left == right,
            (Self::Animation(left), Self::Animation(right)) => left == right,
            (Self::ConnectTrailer(left), Self::ConnectTrailer(right)) => left == right,
            (Self::DisconnectTrailer(left), Self::DisconnectTrailer(right)) => left == right,
            (Self::Controller(controller), Self::ActivateController(action))
            | (Self::ActivateController(action), Self::Controller(controller)) => {
                controller.activate_controller_action() == Some(action)
            }
            (Self::Controller(controller), Self::AssignController(action))
            | (Self::AssignController(action), Self::Controller(controller)) => controller
                .assign_controller_action()
                .is_some_and(|assigned| assigned.controller() == action.controller()),
            (Self::Controller(controller), Self::OverrideControllerValue(action))
            | (Self::OverrideControllerValue(action), Self::Controller(controller)) => {
                controller.override_controller_value_action() == Some(action)
            }
            _ => false,
        }
    }
}

impl PrivateAction {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        ActionCodec::to_xml(self, version)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        ActionCodec::to_xml_with_warnings(self, version)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        Self::parse_action_node(document.root_element(), version)
    }

    pub(crate) fn parse_action_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if has_path(
            node,
            &[
                "LongitudinalAction",
                "SpeedAction",
                "SpeedActionTarget",
                "AbsoluteTargetSpeed",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::AbsoluteSpeed);
        }
        if has_path(
            node,
            &[
                "LongitudinalAction",
                "SpeedAction",
                "SpeedActionTarget",
                "RelativeTargetSpeed",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::RelativeSpeed);
        }
        if has_path(node, &["LongitudinalAction", "LongitudinalDistanceAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::LongitudinalDistance);
        }
        if has_path(
            node,
            &[
                "LateralAction",
                "LaneChangeAction",
                "LaneChangeTarget",
                "AbsoluteTargetLane",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::AbsoluteLaneChange);
        }
        if has_path(
            node,
            &[
                "LateralAction",
                "LaneChangeAction",
                "LaneChangeTarget",
                "RelativeTargetLane",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::RelativeLaneChange);
        }
        if has_path(
            node,
            &[
                "LateralAction",
                "LaneOffsetAction",
                "LaneOffsetTarget",
                "AbsoluteTargetLaneOffset",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::AbsoluteLaneOffset);
        }
        if has_path(
            node,
            &[
                "LateralAction",
                "LaneOffsetAction",
                "LaneOffsetTarget",
                "RelativeTargetLaneOffset",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::RelativeLaneOffset);
        }
        if has_path(node, &["LateralAction", "LateralDistanceAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::LateralDistance);
        }
        if has_path(node, &["VisibilityAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Visibility);
        }
        if has_path(node, &["SynchronizeAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Synchronize);
        }
        if has_path(node, &["ActivateControllerAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::ActivateController);
        }
        if has_path(node, &["ControllerAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Controller);
        }
        if has_path(node, &["TeleportAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Teleport);
        }
        if has_path(node, &["RoutingAction", "RandomRouteAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::RandomRoute);
        }
        if has_path(node, &["RoutingAction", "PreferredLaneLayerAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::PreferredLaneLayer);
        }
        if has_path(node, &["RoutingAction", "AssignRouteAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::AssignRoute);
        }
        if has_path(node, &["RoutingAction", "FollowTrajectoryAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::FollowTrajectory);
        }
        if has_path(node, &["RoutingAction", "AcquirePositionAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::AcquirePosition);
        }
        if has_path(node, &["AppearanceAction", "AnimationAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Animation);
        }
        if has_path(node, &["LongitudinalAction", "SpeedProfileAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::SpeedProfile);
        }
        if has_path(node, &["AppearanceAction", "LightStateAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::LightState);
        }
        if has_path(node, &["TrailerAction", "ConnectTrailerAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::ConnectTrailer);
        }
        if has_path(node, &["TrailerAction", "DisconnectTrailerAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::DisconnectTrailer);
        }
        Err(Error::named_exception(
            "NotAValidElement",
            format!(
                "element {} is not a valid PrivateAction",
                node.tag_name().name()
            ),
        ))
    }
}

impl ActionCodec for PrivateAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::AbsoluteSpeed(value) => value.write_xml(writer, version, warnings),
            Self::RelativeSpeed(value) => value.write_xml(writer, version, warnings),
            Self::LongitudinalDistance(value) => value.write_xml(writer, version, warnings),
            Self::SpeedProfile(value) => value.write_xml(writer, version, warnings),
            Self::PreferredLaneLayer(value) => value.write_xml(writer, version, warnings),
            Self::AbsoluteLaneChange(value) => value.write_xml(writer, version, warnings),
            Self::RelativeLaneChange(value) => value.write_xml(writer, version, warnings),
            Self::AbsoluteLaneOffset(value) => value.write_xml(writer, version, warnings),
            Self::RelativeLaneOffset(value) => value.write_xml(writer, version, warnings),
            Self::LateralDistance(value) => value.write_xml(writer, version, warnings),
            Self::Teleport(value) => value.write_xml(writer, version, warnings),
            Self::RandomRoute(value) => value.write_xml(writer, version, warnings),
            Self::AssignRoute(value) => value.write_xml(writer, version, warnings),
            Self::AcquirePosition(value) => value.write_xml(writer, version, warnings),
            Self::FollowTrajectory(value) => value.write_xml(writer, version, warnings),
            Self::Controller(value) => value.write_xml(writer, version, warnings),
            Self::ActivateController(value) => value.write_xml(writer, version, warnings),
            Self::AssignController(value) => value.write_xml(writer, version, warnings),
            Self::OverrideControllerValue(value) => value.write_xml(writer, version, warnings),
            Self::Visibility(value) => value.write_xml(writer, version, warnings),
            Self::Synchronize(value) => value.write_xml(writer, version, warnings),
            Self::LightState(value) => value.write_xml(writer, version, warnings),
            Self::Animation(value) => value.write_xml(writer, version, warnings),
            Self::ConnectTrailer(value) => value.write_xml(writer, version, warnings),
            Self::DisconnectTrailer(value) => value.write_xml(writer, version, warnings),
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Self::parse_action_node(node, version)
    }
}

/// Any OpenSCENARIO global action.
#[derive(Debug, Clone, PartialEq)]
pub enum GlobalAction {
    Environment(EnvironmentAction),
    AddEntity(AddEntityAction),
    DeleteEntity(DeleteEntityAction),
    ParameterAdd(ParameterAddAction),
    ParameterMultiply(ParameterMultiplyAction),
    ParameterSet(ParameterSetAction),
    VariableAdd(VariableAddAction),
    VariableMultiply(VariableMultiplyAction),
    VariableSet(VariableSetAction),
    TrafficSignalState(TrafficSignalStateAction),
    TrafficSignalController(TrafficSignalControllerAction),
    TrafficSource(TrafficSourceAction),
    TrafficSink(TrafficSinkAction),
    TrafficSwarm(TrafficSwarmAction),
    TrafficArea(TrafficAreaAction),
    TrafficStop(TrafficStopAction),
    SetMonitor(SetMonitorAction),
}

impl GlobalAction {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        ActionCodec::to_xml(self, version)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        ActionCodec::to_xml_with_warnings(self, version)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        Self::parse_action_node(document.root_element(), version)
    }

    pub(crate) fn parse_action_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if has_path(node, &["EnvironmentAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::Environment);
        }
        if has_path(node, &["EntityAction", "AddEntityAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::AddEntity);
        }
        if has_path(node, &["EntityAction", "DeleteEntityAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::DeleteEntity);
        }
        if has_path(
            node,
            &["ParameterAction", "ModifyAction", "Rule", "AddValue"],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::ParameterAdd);
        }
        if has_path(
            node,
            &["ParameterAction", "ModifyAction", "Rule", "MultiplyByValue"],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::ParameterMultiply);
        }
        if has_path(node, &["ParameterAction", "SetAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::ParameterSet);
        }
        if has_path(
            node,
            &["VariableAction", "ModifyAction", "Rule", "AddValue"],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::VariableAdd);
        }
        if has_path(
            node,
            &["VariableAction", "ModifyAction", "Rule", "MultiplyByValue"],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::VariableMultiply);
        }
        if has_path(node, &["VariableAction", "SetAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::VariableSet);
        }
        if has_path(
            node,
            &[
                "InfrastructureAction",
                "TrafficSignalAction",
                "TrafficSignalStateAction",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficSignalState);
        }
        if has_path(
            node,
            &[
                "InfrastructureAction",
                "TrafficSignalAction",
                "TrafficSignalControllerAction",
            ],
        ) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficSignalController);
        }
        if has_path(node, &["TrafficAction", "TrafficSourceAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficSource);
        }
        if has_path(node, &["TrafficAction", "TrafficSinkAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficSink);
        }
        if has_path(node, &["TrafficAction", "TrafficSwarmAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficSwarm);
        }
        if has_path(node, &["TrafficAction", "TrafficAreaAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficArea);
        }
        if has_path(node, &["TrafficAction", "TrafficStopAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::TrafficStop);
        }
        if has_path(node, &["SetMonitorAction"]) {
            return ActionCodec::parse_node(node, version).map(Self::SetMonitor);
        }
        Err(Error::named_exception(
            "NotAValidElement",
            format!(
                "element {} is not a valid GlobalAction",
                node.tag_name().name()
            ),
        ))
    }
}

impl ActionCodec for GlobalAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::Environment(value) => value.write_xml(writer, version, warnings),
            Self::AddEntity(value) => value.write_xml(writer, version, warnings),
            Self::DeleteEntity(value) => value.write_xml(writer, version, warnings),
            Self::ParameterAdd(value) => value.write_xml(writer, version, warnings),
            Self::ParameterMultiply(value) => value.write_xml(writer, version, warnings),
            Self::ParameterSet(value) => value.write_xml(writer, version, warnings),
            Self::VariableAdd(value) => value.write_xml(writer, version, warnings),
            Self::VariableMultiply(value) => value.write_xml(writer, version, warnings),
            Self::VariableSet(value) => value.write_xml(writer, version, warnings),
            Self::TrafficSignalState(value) => value.write_xml(writer, version, warnings),
            Self::TrafficSignalController(value) => value.write_xml(writer, version, warnings),
            Self::TrafficSource(value) => value.write_xml(writer, version, warnings),
            Self::TrafficSink(value) => value.write_xml(writer, version, warnings),
            Self::TrafficSwarm(value) => value.write_xml(writer, version, warnings),
            Self::TrafficArea(value) => value.write_xml(writer, version, warnings),
            Self::TrafficStop(value) => value.write_xml(writer, version, warnings),
            Self::SetMonitor(value) => value.write_xml(writer, version, warnings),
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Self::parse_action_node(node, version)
    }
}

/// Body of a named storyboard action.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionBody {
    Private(Box<PrivateAction>),
    Global(Box<GlobalAction>),
    UserDefined(Box<UserDefinedAction>),
}

impl From<PrivateAction> for ActionBody {
    fn from(value: PrivateAction) -> Self {
        Self::Private(Box::new(value))
    }
}

impl From<GlobalAction> for ActionBody {
    fn from(value: GlobalAction) -> Self {
        Self::Global(Box::new(value))
    }
}

impl From<UserDefinedAction> for ActionBody {
    fn from(value: UserDefinedAction) -> Self {
        Self::UserDefined(Box::new(value))
    }
}

/// Named action wrapper used by stories, maneuvers and events.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    name: String,
    action: ActionBody,
}

impl Action {
    pub fn new(name: impl Into<String>, action: impl Into<ActionBody>) -> Self {
        Self {
            name: name.into(),
            action: action.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn action(&self) -> &ActionBody {
        &self.action
    }

    pub fn get_attributes(&self) -> Vec<(String, String)> {
        vec![("name".to_owned(), self.name.clone())]
    }
}

impl ActionCodec for Action {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "Action", &self.get_attributes())?;
        match &self.action {
            ActionBody::Private(action) => {
                action.write_xml(writer, version, warnings)?;
            }
            ActionBody::Global(action) => {
                action.write_xml(writer, version, warnings)?;
            }
            ActionBody::UserDefined(action) => {
                action.write_xml(writer, version, warnings)?;
            }
        }
        xml::write_end(writer, "Action")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let name = required_attribute(node, "name")?;
        let action = if let Some(private) = xml::optional_child(node, "PrivateAction") {
            ActionBody::Private(Box::new(PrivateAction::parse_action_node(
                private, version,
            )?))
        } else if let Some(global) = xml::optional_child(node, "GlobalAction") {
            ActionBody::Global(Box::new(GlobalAction::parse_action_node(global, version)?))
        } else if let Some(user_defined) = xml::optional_child(node, "UserDefinedAction") {
            ActionBody::UserDefined(Box::new(ActionCodec::parse_node(user_defined, version)?))
        } else {
            return Err(Error::named_exception(
                "NotAValidElement",
                format!("element {} is not a valid Action", node.tag_name().name()),
            ));
        };
        Ok(Self {
            name: name.to_owned(),
            action,
        })
    }
}

impl Action {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        ActionCodec::to_xml(self, version)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        ActionCodec::to_xml_with_warnings(self, version)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        ActionCodec::parse_xml(xml, version)
    }
}
