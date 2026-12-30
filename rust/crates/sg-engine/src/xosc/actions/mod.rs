//! OpenSCENARIO actions.

mod aggregate;
mod appearance;
mod common;
mod controller;
mod custom;
mod enums;
mod infrastructure;
mod lateral;
mod longitudinal;
mod routing;
mod traffic;
mod trailer;
mod variables;
mod visibility;
mod xml;

pub use aggregate::{Action, ActionBody, GlobalAction, PrivateAction};
pub use appearance::{AnimationAction, LightStateAction, LightType, SynchronizeAction};
pub use controller::{
    ActivateControllerAction, AssignControllerAction, AssignableController, BrakeOverride,
    ClutchOverride, ControllerAction, GearValue, ObjectController, ObjectControllerSource,
    OverrideControllerValueAction, SteeringOverride, ThrottleOverride,
};
pub use custom::{CustomCommandAction, SetMonitorAction, UserDefinedAction};
pub use enums::{
    AutomaticGearType, CoordinateSystem, LateralDisplacement, LightMode, LongitudinalDisplacement,
    PedestrianMotionType, SpeedTargetValueType, VehicleComponentType, VehicleLightType,
};
pub use infrastructure::{
    AddEntityAction, DeleteEntityAction, TrafficSignalControllerAction, TrafficSignalStateAction,
    TrafficStopAction,
};
pub use lateral::{
    AbsoluteLaneChangeAction, AbsoluteLaneOffsetAction, LateralDistanceAction,
    PreferredLaneLayerAction, RelativeLaneChangeAction, RelativeLaneOffsetAction,
};
pub use longitudinal::{
    AbsoluteSpeedAction, LongitudinalDistanceAction, RelativeSpeedAction, SpeedProfileAction,
};
pub use routing::{
    AcquirePositionAction, AssignRouteAction, FollowTrajectoryAction, RandomRouteAction,
    TeleportAction,
};
pub use traffic::{
    EnvironmentAction, EnvironmentSource, TrafficArea, TrafficAreaAction, TrafficProvider,
    TrafficSinkAction, TrafficSourceAction, TrafficSwarmAction, TrafficSwarmVelocity,
};
pub use trailer::{ConnectTrailerAction, DisconnectTrailerAction};
pub use variables::{
    ParameterAddAction, ParameterMultiplyAction, ParameterSetAction, VariableAddAction,
    VariableMultiplyAction, VariableSetAction,
};
pub use visibility::VisibilityAction;

// Compatibility names used by the combined XOSC facade while the public API
// settles on the canonical domain types.
pub type ControllerAssignment = AssignableController;
pub type GearValueInput = GearValue;
pub type EnvironmentProvider = EnvironmentSource;
pub use super::utilities::{
    DirectionOfTravelDistribution as TravelDirectionDistribution, FinalSpeed as SynchronizeSpeed,
};
