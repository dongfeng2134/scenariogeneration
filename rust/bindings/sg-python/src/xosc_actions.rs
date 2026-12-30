use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyDict, PyList};
use sg_engine::xosc::actions::{
    AbsoluteLaneChangeAction, AbsoluteLaneOffsetAction, AbsoluteSpeedAction, AcquirePositionAction,
    Action, ActionBody, ActivateControllerAction, AddEntityAction, AnimationAction,
    AssignControllerAction, AssignRouteAction, AssignableController, AutomaticGearType,
    ConnectTrailerAction, ControllerAction, CustomCommandAction, DeleteEntityAction,
    DisconnectTrailerAction, EnvironmentAction, EnvironmentSource, FollowTrajectoryAction,
    GearValue, GlobalAction, LateralDisplacement, LateralDistanceAction, LightMode,
    LightStateAction, LightType, LongitudinalDisplacement, LongitudinalDistanceAction,
    ObjectController, ObjectControllerSource, OverrideControllerValueAction, ParameterAddAction,
    ParameterMultiplyAction, ParameterSetAction, PedestrianMotionType, PreferredLaneLayerAction,
    PrivateAction, RandomRouteAction, RelativeLaneChangeAction, RelativeLaneOffsetAction,
    RelativeSpeedAction, SetMonitorAction, SpeedProfileAction, SpeedTargetValueType,
    SynchronizeAction, TeleportAction, TrafficArea, TrafficAreaAction, TrafficProvider,
    TrafficSignalControllerAction, TrafficSignalStateAction, TrafficSinkAction,
    TrafficSourceAction, TrafficStopAction, TrafficSwarmAction, TrafficSwarmVelocity,
    UserDefinedAction, VariableAddAction, VariableMultiplyAction, VariableSetAction,
    VehicleComponentType, VehicleLightType, VisibilityAction,
};
use sg_engine::xosc::{
    AnimationType, ComponentAnimation, CoordinateSystem, DynamicsConstraints, FinalSpeed,
    IntegerValue, LaneLayerType, NumericValue, OpenScenarioVersion, Position, ReferenceContext,
    RouteRef, TrajectoryRef, TransitionDynamics, VehicleComponent,
};

use crate::state;
use crate::xosc_distributions::PyRange;
use crate::xosc_entities::numeric_from_any;
use crate::xosc_entity_distributions::PyTrafficDistribution;
use crate::xosc_motion::{
    PyDynamicsShapes, PyFollowingMode, PyReferenceContext, PyTransitionDynamics,
    dynamics_shape_from_any, following_mode_from_any,
};
use crate::xosc_parameters::{
    attributes_to_dict, emit_warnings, enum_fallback_type_error, python_string,
};
use crate::xosc_positions::{
    PyLaneLayerType, PyPolygon, PyRoadRange, PyRoute, PyTrajectory, lane_layer_from_any,
    position_from_any, position_to_py,
};
use crate::xosc_traffic::{PyTimeReference, PyTrafficDefinition};
use crate::xosc_triggers::{PyCoordinateSystem, coordinate_system_from_any};
use crate::xosc_utilities::{
    PyAbsoluteSpeed, PyAnimationFile, PyComponentAnimation, PyDirectionOfTravelDistribution,
    PyEnvironment, PyLightState, PyPedestrianAnimation, PyRelativeSpeedToMaster,
    PyUserDefinedAnimation, PyUserDefinedComponent, PyUserDefinedLight, color_from_any,
};
use crate::xosc_vehicles::{PyCatalogReference, PyController, PyDynamicsConstraints};
use crate::{element_to_xml, map_engine_error, xml_to_element};

macro_rules! py_action_enum {
    ($field:ident, $core:ty, $name:literal, [$(($attr:ident, $pyname:literal, $ctor:ident)),+ $(,)?]) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $field {
            pub(crate) inner: $core,
        }

        #[pymethods]
        impl $field {
            $(
                #[classattr]
                #[pyo3(name = $pyname)]
                fn $attr() -> Self {
                    Self { inner: <$core>::$ctor() }
                }
            )+

            fn get_name(&self, py: Python<'_>) -> PyResult<String> {
                let (name, warnings) = self
                    .inner
                    .wire_name(state::current_version())
                    .map_err(map_engine_error)?;
                emit_warnings(py, &warnings)?;
                Ok(name.to_owned())
            }

            fn __str__(&self) -> String {
                self.inner.raw_name().to_owned()
            }

            fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
                other
                    .extract::<PyRef<'_, Self>>()
                    .map(|other| self.inner == other.inner)
                    .unwrap_or(false)
            }
        }
    };
}

py_action_enum!(
    PySpeedTargetValueType,
    SpeedTargetValueType,
    "SpeedTargetValueType",
    [(delta, "delta", delta), (factor, "factor", factor)]
);
py_action_enum!(
    PyLongitudinalDisplacement,
    LongitudinalDisplacement,
    "LongitudinalDisplacement",
    [
        (any, "any", any),
        (
            trailing_referenced_entity,
            "trailingReferencedEntity",
            trailing_referenced_entity
        ),
        (
            leading_referenced_entity,
            "leadingReferencedEntity",
            leading_referenced_entity
        ),
    ]
);
py_action_enum!(
    PyLateralDisplacement,
    LateralDisplacement,
    "LateralDisplacement",
    [
        (any, "any", any),
        (
            left_to_referenced_entity,
            "leftToReferencedEntity",
            left_to_referenced_entity
        ),
        (
            right_to_referenced_entity,
            "rightToReferencedEntity",
            right_to_referenced_entity
        ),
    ]
);
py_action_enum!(
    PyAutomaticGearType,
    AutomaticGearType,
    "AutomaticGearType",
    [
        (neutral, "n", neutral),
        (park, "p", park),
        (reverse, "r", reverse),
        (drive, "d", drive),
    ]
);
py_action_enum!(
    PyLightMode,
    LightMode,
    "LightMode",
    [
        (on, "on", on),
        (off, "off", off),
        (flashing, "flashing", flashing)
    ]
);
py_action_enum!(
    PyVehicleComponentType,
    VehicleComponentType,
    "VehicleComponentType",
    [
        (hood, "hood", hood),
        (trunk, "trunk", trunk),
        (door_front_right, "doorFrontRight", door_front_right),
        (door_front_left, "doorFrontLeft", door_front_left),
        (door_rear_right, "doorRearRight", door_rear_right),
        (door_rear_left, "doorRearLeft", door_rear_left),
        (window_front_right, "windowFrontRight", window_front_right),
        (window_front_left, "windowFrontLeft", window_front_left),
        (window_rear_right, "windowRearRight", window_rear_right),
        (window_rear_left, "windowRearLeft", window_rear_left),
        (side_mirrors, "sideMirrors", side_mirrors),
        (side_mirror_right, "sideMirrorRight", side_mirror_right),
        (side_mirror_left, "sideMirrorLeft", side_mirror_left),
    ]
);
py_action_enum!(
    PyVehicleLightType,
    VehicleLightType,
    "VehicleLightType",
    [
        (
            daytime_running_lights,
            "daytimeRunningLights",
            daytime_running_lights
        ),
        (low_beam, "lowBeam", low_beam),
        (high_beam, "highBeam", high_beam),
        (fog_lights, "fogLights", fog_lights),
        (fog_lights_front, "fogLightsFront", fog_lights_front),
        (fog_lights_rear, "fogLightsRear", fog_lights_rear),
        (brake_lights, "brakeLights", brake_lights),
        (warning_lights, "warningLights", warning_lights),
        (indicator_left, "indicatorLeft", indicator_left),
        (indicator_right, "indicatorRight", indicator_right),
        (reversing_lights, "reversingLights", reversing_lights),
        (
            license_plate_illumination,
            "licensePlateIllumination",
            license_plate_illumination
        ),
        (
            special_purpose_lights,
            "specialPurposeLights",
            special_purpose_lights
        ),
    ]
);
py_action_enum!(
    PyPedestrianMotionType,
    PedestrianMotionType,
    "PedestrianMotionType",
    [
        (standing, "standing", standing),
        (sitting, "sitting", sitting),
        (lying, "lying", lying),
        (squatting, "squatting", squatting),
        (walking, "walking", walking),
        (running, "running", running),
        (reeling, "reeling", reeling),
        (crawling, "crawling", crawling),
        (cycling, "cycling", cycling),
        (jumping, "jumping", jumping),
        (ducking, "ducking", ducking),
        (bending_down, "bendingDown", bending_down),
    ]
);

impl PySpeedTargetValueType {
    pub(crate) fn from_inner(inner: SpeedTargetValueType) -> Self {
        Self { inner }
    }
}

impl PyLongitudinalDisplacement {
    pub(crate) fn from_inner(inner: LongitudinalDisplacement) -> Self {
        Self { inner }
    }
}

impl PyLateralDisplacement {
    pub(crate) fn from_inner(inner: LateralDisplacement) -> Self {
        Self { inner }
    }
}

macro_rules! action_enum_from_any {
    ($fn_name:ident, $py:ident, $core:ty, $label:literal) => {
        fn $fn_name(value: &Bound<'_, PyAny>) -> PyResult<$core> {
            if let Ok(value) = value.extract::<PyRef<'_, $py>>() {
                return Ok(value.inner.clone());
            }
            if let Ok(value) = value.extract::<String>() {
                return <$core>::parse(&value).map_err(map_engine_error);
            }
            enum_fallback_type_error(value, $label)
        }
    };
}

action_enum_from_any!(
    speed_target_value_type_from_any,
    PySpeedTargetValueType,
    SpeedTargetValueType,
    "SpeedTargetValueType"
);
action_enum_from_any!(
    longitudinal_displacement_from_any,
    PyLongitudinalDisplacement,
    LongitudinalDisplacement,
    "LongitudinalDisplacement"
);
action_enum_from_any!(
    lateral_displacement_from_any,
    PyLateralDisplacement,
    LateralDisplacement,
    "LateralDisplacement"
);
action_enum_from_any!(light_mode_from_py, PyLightMode, LightMode, "LightMode");
action_enum_from_any!(
    vehicle_component_type_from_py,
    PyVehicleComponentType,
    VehicleComponentType,
    "VehicleComponentType"
);

fn numeric_to_py(py: Python<'_>, value: &NumericValue) -> PyResult<Py<PyAny>> {
    match value {
        NumericValue::Number(number) => number.into_py_any(py),
        NumericValue::Expression(expression) => expression.clone().into_py_any(py),
        NumericValue::Unset => Ok(py.None()),
    }
}

fn optional_numeric_to_py(py: Python<'_>, value: Option<&NumericValue>) -> PyResult<Py<PyAny>> {
    match value {
        Some(value) => numeric_to_py(py, value),
        None => Ok(py.None()),
    }
}

fn optional_numeric(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<NumericValue>> {
    match value {
        Some(value) if !value.is_none() => numeric_from_any(value).map(Some),
        _ => Ok(None),
    }
}

fn bool_from_any(value: &Bound<'_, PyAny>) -> PyResult<bool> {
    if let Ok(value) = value.extract::<bool>() {
        return Ok(value);
    }
    if let Ok(value) = value.extract::<i64>() {
        return Ok(value != 0);
    }
    if let Ok(value) = value.extract::<String>() {
        return match value.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(true),
            "false" | "0" => Ok(false),
            _ if value.starts_with('$') => Ok(false),
            _ => Err(PyValueError::new_err(format!(
                "{value} is not a valid type of boolean input to openscenario, \
                 if a string is used as a boolean value \
                 (parameter or expression), \
                 it should have a $ as the first char.."
            ))),
        };
    }
    if value.is_none() {
        return Ok(false);
    }
    value.is_truthy()
}

fn optional_bool(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<bool>> {
    match value {
        Some(value) if value.is_none() => Ok(None),
        Some(value) => bool_from_any(value).map(Some),
        None => Ok(None),
    }
}

fn integer_from_any(value: &Bound<'_, PyAny>) -> PyResult<IntegerValue> {
    if let Ok(value) = value.extract::<i64>() {
        return Ok(IntegerValue::number(value));
    }
    if let Ok(value) = value.extract::<f64>() {
        return Ok(IntegerValue::number(value.trunc() as i64));
    }
    if let Ok(value) = value.extract::<String>() {
        return IntegerValue::parse(&value).map_err(map_engine_error);
    }
    Err(PyValueError::new_err(format!(
        "{} is not a valid type of int input to openscenario",
        python_string(value)?
    )))
}

fn i64_from_any(value: &Bound<'_, PyAny>) -> PyResult<i64> {
    if let Ok(value) = value.extract::<i64>() {
        return Ok(value);
    }
    if let Ok(value) = value.extract::<f64>() {
        return Ok(value.trunc() as i64);
    }
    if let Ok(value) = value.extract::<String>() {
        return value.parse::<i64>().map_err(|_| {
            PyValueError::new_err(format!(
                "{value} is not a valid type of int input to openscenario, \
                 if a string is used as a int value \
                 (parameter or expression), \
                 it should have a $ as the first char."
            ))
        });
    }
    Err(PyValueError::new_err(format!(
        "{} is not a valid type of int input to openscenario",
        python_string(value)?
    )))
}

fn position(value: &Bound<'_, PyAny>) -> PyResult<Position> {
    position_from_any(value)
}

macro_rules! impl_action_class {
    ($py:ty, $core:ty) => {
        #[pymethods]
        impl $py {
            #[staticmethod]
            fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
                let xml = element_to_xml(element)?;
                <$core>::parse_xml(&xml, state::current_version())
                    .map(|inner| Self { inner })
                    .map_err(map_engine_error)
            }

            fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let (xml, warnings) = self
                    .inner
                    .to_xml_with_warnings(state::current_version())
                    .map_err(map_engine_error)?;
                emit_warnings(py, &warnings)?;
                xml_to_element(py, &xml)
            }

            fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
                other
                    .extract::<PyRef<'_, Self>>()
                    .map(|other| self.inner == other.inner)
                    .unwrap_or(false)
            }
        }
    };
}

macro_rules! action_attributes_dict {
    ($py:ty, $factory:expr) => {
        #[pymethods]
        impl $py {
            fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
                let attributes =
                    ($factory)(self, state::current_version()).map_err(map_engine_error)?;
                attributes_to_dict(py, &attributes)
            }
        }
    };
}

fn route_ref_from_any(value: &Bound<'_, PyAny>) -> PyResult<RouteRef> {
    if let Ok(route) = value.extract::<PyRef<'_, PyRoute>>() {
        return Ok(RouteRef::route(route.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(RouteRef::catalog_reference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "route input not of type Route or CatalogReference",
    ))
}

fn trajectory_ref_from_any(value: &Bound<'_, PyAny>) -> PyResult<TrajectoryRef> {
    if let Ok(trajectory) = value.extract::<PyRef<'_, PyTrajectory>>() {
        return Ok(TrajectoryRef::trajectory(trajectory.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(TrajectoryRef::catalog_reference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "trajectory input not of type Trajectory or CatalogReference",
    ))
}

fn route_ref_to_py(py: Python<'_>, value: &RouteRef) -> PyResult<Py<PyAny>> {
    match value {
        RouteRef::Route(route) => Ok(Py::new(
            py,
            PyRoute {
                inner: (**route).clone(),
            },
        )?
        .into_any()),
        RouteRef::CatalogReference(reference) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: reference.clone(),
            },
        )?
        .into_any()),
    }
}

fn trajectory_ref_to_py(py: Python<'_>, value: &TrajectoryRef) -> PyResult<Py<PyAny>> {
    match value {
        TrajectoryRef::Trajectory(trajectory) => Ok(Py::new(
            py,
            PyTrajectory {
                inner: (**trajectory).clone(),
            },
        )?
        .into_any()),
        TrajectoryRef::CatalogReference(reference) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: reference.clone(),
            },
        )?
        .into_any()),
    }
}

fn traffic_provider_from_any(value: &Bound<'_, PyAny>) -> PyResult<TrafficProvider> {
    if let Ok(definition) = value.extract::<PyRef<'_, PyTrafficDefinition>>() {
        return Ok(TrafficProvider::Definition(definition.inner.clone()));
    }
    if let Ok(distribution) = value.extract::<PyRef<'_, PyTrafficDistribution>>() {
        return Ok(TrafficProvider::Distribution(distribution.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "trafficdefinition input is not of type TrafficDefinitioon or \
         TrafficDistribution. Should be TrafficDefinition for  version <= v1.2, \
         TrafficDistribution otherwise",
    ))
}

fn traffic_provider_to_py(py: Python<'_>, value: &TrafficProvider) -> PyResult<Py<PyAny>> {
    match value {
        TrafficProvider::Definition(definition) => Ok(Py::new(
            py,
            PyTrafficDefinition {
                inner: definition.clone(),
            },
        )?
        .into_any()),
        TrafficProvider::Distribution(distribution) => Ok(Py::new(
            py,
            PyTrafficDistribution {
                inner: distribution.clone(),
            },
        )?
        .into_any()),
    }
}

fn environment_source_from_any(value: &Bound<'_, PyAny>) -> PyResult<EnvironmentSource> {
    if let Ok(environment) = value.extract::<PyRef<'_, PyEnvironment>>() {
        return Ok(EnvironmentSource::Environment(Box::new(
            environment.inner.clone(),
        )));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(EnvironmentSource::CatalogReference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "environment input is not of type Environment or CatalogReference",
    ))
}

fn assignable_controller_from_any(value: &Bound<'_, PyAny>) -> PyResult<AssignableController> {
    if let Ok(controller) = value.extract::<PyRef<'_, PyController>>() {
        return Ok(AssignableController::Controller(controller.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(AssignableController::CatalogReference(
            reference.inner.clone(),
        ));
    }
    if let Ok(controller) = value.extract::<PyRef<'_, PyObjectController>>() {
        return Ok(AssignableController::ObjectController(
            controller.inner.clone(),
        ));
    }
    Err(PyTypeError::new_err(
        "route input not of type Route or CatalogReference or ObjectController",
    ))
}

fn assignable_controller_to_py(
    py: Python<'_>,
    value: &AssignableController,
) -> PyResult<Py<PyAny>> {
    match value {
        AssignableController::Controller(controller) => Ok(Py::new(
            py,
            PyController {
                inner: controller.clone(),
            },
        )?
        .into_any()),
        AssignableController::CatalogReference(reference) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: reference.clone(),
            },
        )?
        .into_any()),
        AssignableController::ObjectController(controller) => Ok(Py::new(
            py,
            PyObjectController {
                inner: controller.clone(),
            },
        )?
        .into_any()),
    }
}

fn final_speed_from_any(value: &Bound<'_, PyAny>) -> PyResult<FinalSpeed> {
    if let Ok(speed) = value.extract::<PyRef<'_, PyAbsoluteSpeed>>() {
        return Ok(FinalSpeed::Absolute(speed.inner.clone()));
    }
    if let Ok(speed) = value.extract::<PyRef<'_, PyRelativeSpeedToMaster>>() {
        return Ok(FinalSpeed::Relative(speed.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "final_speed input is not AbsoluteSpeed or RelativeSpeedToMaster type",
    ))
}

fn final_speed_to_py(py: Python<'_>, value: Option<&FinalSpeed>) -> PyResult<Py<PyAny>> {
    match value {
        None => Ok(py.None()),
        Some(FinalSpeed::Absolute(speed)) => Ok(Py::new(
            py,
            PyAbsoluteSpeed {
                inner: speed.clone(),
            },
        )?
        .into_any()),
        Some(FinalSpeed::Relative(speed)) => Ok(Py::new(
            py,
            PyRelativeSpeedToMaster {
                inner: speed.clone(),
            },
        )?
        .into_any()),
    }
}

fn animation_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<AnimationType> {
    if let Ok(component) = value.extract::<PyRef<'_, PyComponentAnimation>>() {
        return Ok(AnimationType::ComponentAnimation(component.inner.clone()));
    }
    if let Ok(component) = value.extract::<PyRef<'_, PyUserDefinedComponent>>() {
        return Ok(AnimationType::ComponentAnimation(ComponentAnimation::new(
            component.inner.clone(),
        )));
    }
    if let Ok(animation) = value.extract::<PyRef<'_, PyPedestrianAnimation>>() {
        return Ok(AnimationType::PedestrianAnimation(animation.inner.clone()));
    }
    if let Ok(animation) = value.extract::<PyRef<'_, PyAnimationFile>>() {
        return Ok(AnimationType::AnimationFile(animation.inner.clone()));
    }
    if let Ok(animation) = value.extract::<PyRef<'_, PyUserDefinedAnimation>>() {
        return Ok(AnimationType::UserDefinedAnimation(animation.inner.clone()));
    }
    let component_type = vehicle_component_type_from_py(value)?;
    Ok(AnimationType::ComponentAnimation(ComponentAnimation::new(
        VehicleComponent::new(component_type),
    )))
}

fn animation_type_to_py(py: Python<'_>, value: &AnimationType) -> PyResult<Py<PyAny>> {
    match value {
        AnimationType::AnimationFile(inner) => Ok(Py::new(
            py,
            PyAnimationFile {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        AnimationType::UserDefinedAnimation(inner) => Ok(Py::new(
            py,
            PyUserDefinedAnimation {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        AnimationType::UserDefinedComponent(inner) => Ok(Py::new(
            py,
            PyUserDefinedComponent {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        AnimationType::PedestrianAnimation(inner) => Ok(Py::new(
            py,
            PyPedestrianAnimation {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        AnimationType::ComponentAnimation(inner) => Ok(Py::new(
            py,
            PyComponentAnimation {
                inner: inner.clone(),
            },
        )?
        .into_any()),
    }
}

fn light_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<LightType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyVehicleLightType>>() {
        return Ok(LightType::Vehicle(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyUserDefinedLight>>() {
        return Ok(LightType::UserDefined(value.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "light_type input is not of type VehicleLightType or UserDefinedLight",
    ))
}

fn light_type_to_py(py: Python<'_>, value: &LightType) -> PyResult<Py<PyAny>> {
    match value {
        LightType::Vehicle(value) => Ok(Py::new(
            py,
            PyVehicleLightType {
                inner: value.clone(),
            },
        )?
        .into_any()),
        LightType::UserDefined(value) => Ok(Py::new(
            py,
            PyUserDefinedLight {
                inner: value.clone(),
            },
        )?
        .into_any()),
    }
}

fn transition_dynamics_from_any(value: &Bound<'_, PyAny>) -> PyResult<TransitionDynamics> {
    value
        .extract::<PyRef<'_, PyTransitionDynamics>>()
        .map(|value| value.inner.clone())
        .map_err(|_| {
            PyTypeError::new_err("transition_dynamics input is not of type TransitionDynamics")
        })
}

fn dynamics_constraints_from_any(value: &Bound<'_, PyAny>) -> PyResult<DynamicsConstraints> {
    value
        .extract::<PyRef<'_, PyDynamicsConstraints>>()
        .map(|value| value.inner.clone())
        .map_err(|_| {
            PyTypeError::new_err("dynamics_constraint input not of type DynamicsConstraints")
        })
}

fn python_numeric_list(value: &Bound<'_, PyAny>) -> PyResult<Vec<NumericValue>> {
    let mut values = Vec::new();
    for value in value.try_iter()? {
        values.push(numeric_from_any(&value?)?);
    }
    Ok(values)
}

fn transition_dynamics_to_py(value: &TransitionDynamics) -> PyTransitionDynamics {
    PyTransitionDynamics {
        inner: value.clone(),
    }
}

fn dynamics_constraints_to_py(value: &DynamicsConstraints) -> PyDynamicsConstraints {
    PyDynamicsConstraints {
        inner: value.clone(),
    }
}

#[pyclass(name = "AbsoluteSpeedAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAbsoluteSpeedAction {
    pub(crate) inner: AbsoluteSpeedAction,
}

#[pymethods]
impl PyAbsoluteSpeedAction {
    #[new]
    fn new(speed: &Bound<'_, PyAny>, transition_dynamics: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AbsoluteSpeedAction::new(
                numeric_from_any(speed)?,
                transition_dynamics_from_any(transition_dynamics)?,
            ),
        })
    }

    #[getter]
    fn speed(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.speed())
    }

    #[getter]
    fn transition_dynamics(&self) -> PyTransitionDynamics {
        transition_dynamics_to_py(self.inner.transition_dynamics())
    }
}
impl_action_class!(PyAbsoluteSpeedAction, AbsoluteSpeedAction);
action_attributes_dict!(PyAbsoluteSpeedAction, |this: &PyAbsoluteSpeedAction, _| {
    Ok(this.inner.attributes())
});

#[pyclass(name = "RelativeSpeedAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeSpeedAction {
    pub(crate) inner: RelativeSpeedAction,
}

#[pymethods]
impl PyRelativeSpeedAction {
    #[new]
    #[pyo3(signature = (speed, entity, transition_dynamics, valuetype=None, continuous=None))]
    fn new(
        speed: &Bound<'_, PyAny>,
        entity: String,
        transition_dynamics: &Bound<'_, PyAny>,
        valuetype: Option<&Bound<'_, PyAny>>,
        continuous: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let value_type = match valuetype {
            Some(value) if !value.is_none() => speed_target_value_type_from_any(value)?,
            _ => SpeedTargetValueType::delta(),
        };
        Ok(Self {
            inner: RelativeSpeedAction::new(
                numeric_from_any(speed)?,
                entity,
                transition_dynamics_from_any(transition_dynamics)?,
            )
            .with_value_type(value_type)
            .with_continuous(match continuous {
                Some(value) => bool_from_any(value)?,
                None => true,
            }),
        })
    }

    #[getter]
    fn speed(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.speed())
    }

    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    fn transition_dynamics(&self) -> PyTransitionDynamics {
        transition_dynamics_to_py(self.inner.transition_dynamics())
    }

    #[getter]
    fn valuetype(&self) -> PySpeedTargetValueType {
        PySpeedTargetValueType::from_inner(self.inner.value_type().clone())
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }
}
impl_action_class!(PyRelativeSpeedAction, RelativeSpeedAction);
action_attributes_dict!(
    PyRelativeSpeedAction,
    |this: &PyRelativeSpeedAction, version| { this.inner.attributes(version) }
);

#[pyclass(
    name = "LongitudinalDistanceAction",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyLongitudinalDistanceAction {
    pub(crate) inner: LongitudinalDistanceAction,
}

#[pymethods]
impl PyLongitudinalDistanceAction {
    #[new]
    #[pyo3(signature = (entity, freespace=None, continuous=None, max_acceleration=None, max_deceleration=None, max_speed=None, distance=None, timeGap=None, coordinate_system=None, displacement=None, max_acceleration_rate=None, max_deceleration_rate=None))]
    #[expect(
        clippy::too_many_arguments,
        non_snake_case,
        reason = "preserve the public Python action constructor"
    )]
    fn new(
        entity: String,
        freespace: Option<&Bound<'_, PyAny>>,
        continuous: Option<&Bound<'_, PyAny>>,
        max_acceleration: Option<&Bound<'_, PyAny>>,
        max_deceleration: Option<&Bound<'_, PyAny>>,
        max_speed: Option<&Bound<'_, PyAny>>,
        distance: Option<&Bound<'_, PyAny>>,
        timeGap: Option<&Bound<'_, PyAny>>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        displacement: Option<&Bound<'_, PyAny>>,
        max_acceleration_rate: Option<&Bound<'_, PyAny>>,
        max_deceleration_rate: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let dynamics = DynamicsConstraints::new(
            optional_numeric(max_acceleration)?,
            optional_numeric(max_deceleration)?,
            optional_numeric(max_speed)?,
            optional_numeric(max_acceleration_rate)?,
            optional_numeric(max_deceleration_rate)?,
        );
        let coordinate_system = match coordinate_system {
            Some(value) if !value.is_none() => coordinate_system_from_any(value)?,
            _ => CoordinateSystem::entity(),
        };
        let displacement = match displacement {
            Some(value) if !value.is_none() => longitudinal_displacement_from_any(value)?,
            _ => LongitudinalDisplacement::any(),
        };
        Ok(Self {
            inner: LongitudinalDistanceAction::new(
                entity,
                match freespace {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
                match continuous {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
                dynamics,
                optional_numeric(distance)?,
                optional_numeric(timeGap)?,
                coordinate_system,
                displacement,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[getter]
    fn target(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    fn freespace(&self) -> bool {
        self.inner.freespace()
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }

    #[getter]
    fn dynamic_constraint(&self) -> PyDynamicsConstraints {
        dynamics_constraints_to_py(self.inner.dynamics())
    }

    #[getter]
    fn distance(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.distance())
    }

    #[getter]
    #[pyo3(name = "timeGap")]
    fn time_gap(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.time_gap())
    }

    #[getter]
    fn coordinate_system(&self) -> PyCoordinateSystem {
        PyCoordinateSystem {
            inner: self.inner.coordinate_system().clone(),
        }
    }

    #[getter]
    fn displacement(&self) -> PyLongitudinalDisplacement {
        PyLongitudinalDisplacement::from_inner(self.inner.displacement().clone())
    }
}
impl_action_class!(PyLongitudinalDistanceAction, LongitudinalDistanceAction);
action_attributes_dict!(
    PyLongitudinalDistanceAction,
    |this: &PyLongitudinalDistanceAction, version| this.inner.attributes(version)
);

#[pyclass(name = "SpeedProfileAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySpeedProfileAction {
    pub(crate) inner: SpeedProfileAction,
}

#[pymethods]
impl PySpeedProfileAction {
    #[new]
    #[pyo3(signature = (speeds, following_mode, times=None, dynamics_constraint=None, entity=None))]
    fn new(
        speeds: &Bound<'_, PyAny>,
        following_mode: &Bound<'_, PyAny>,
        times: Option<&Bound<'_, PyAny>>,
        dynamics_constraint: Option<&Bound<'_, PyAny>>,
        entity: Option<String>,
    ) -> PyResult<Self> {
        let speeds = python_numeric_list(speeds)?;
        let times = match times {
            Some(value) if !value.is_none() => Some(python_numeric_list(value)?),
            _ => None,
        };
        let dynamics = match dynamics_constraint {
            Some(value) if !value.is_none() => Some(dynamics_constraints_from_any(value)?),
            _ => None,
        };
        Ok(Self {
            inner: SpeedProfileAction::new(
                speeds,
                following_mode_from_any(following_mode)?,
                times,
                dynamics,
                entity,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[getter]
    fn speeds(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .speeds()
            .iter()
            .map(|value| numeric_to_py(py, value))
            .collect()
    }

    #[getter]
    fn following_mode(&self) -> PyFollowingMode {
        PyFollowingMode {
            inner: self.inner.following_mode().clone(),
        }
    }

    #[getter]
    fn times(&self, py: Python<'_>) -> PyResult<Option<Vec<Py<PyAny>>>> {
        self.inner
            .times()
            .map(|times| {
                times
                    .iter()
                    .map(|value| numeric_to_py(py, value))
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()
    }

    #[getter]
    fn dynamics_constraint(&self) -> Option<PyDynamicsConstraints> {
        self.inner
            .dynamics()
            .cloned()
            .map(PyDynamicsConstraints::from_inner)
    }

    #[getter]
    fn entity(&self) -> Option<&str> {
        self.inner.entity()
    }
}
impl_action_class!(PySpeedProfileAction, SpeedProfileAction);
action_attributes_dict!(
    PySpeedProfileAction,
    |this: &PySpeedProfileAction, version| { this.inner.attributes(version) }
);

#[pyclass(name = "PreferredLaneLayerAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPreferredLaneLayerAction {
    pub(crate) inner: PreferredLaneLayerAction,
}

#[pymethods]
impl PyPreferredLaneLayerAction {
    #[new]
    fn new(layer: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: PreferredLaneLayerAction::new(lane_layer_from_any(layer)?),
        })
    }

    #[getter]
    fn layer(&self) -> PyLaneLayerType {
        PyLaneLayerType {
            inner: self.inner.layer().clone(),
        }
    }
}
impl_action_class!(PyPreferredLaneLayerAction, PreferredLaneLayerAction);

#[pyclass(name = "AbsoluteLaneChangeAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAbsoluteLaneChangeAction {
    pub(crate) inner: AbsoluteLaneChangeAction,
}

#[pymethods]
impl PyAbsoluteLaneChangeAction {
    #[new]
    #[pyo3(signature = (lane, transition_dynamics, target_lane_offset=None, *, layer=None))]
    fn new(
        lane: &Bound<'_, PyAny>,
        transition_dynamics: &Bound<'_, PyAny>,
        target_lane_offset: Option<&Bound<'_, PyAny>>,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AbsoluteLaneChangeAction::new(
                integer_from_any(lane)?,
                transition_dynamics_from_any(transition_dynamics)?,
                optional_numeric(target_lane_offset)?,
                optional_lane_layer(layer)?,
            ),
        })
    }

    #[getter]
    fn lane(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.lane() {
            IntegerValue::Number(value) => value.into_py_any(py),
            IntegerValue::Expression(value) => value.clone().into_py_any(py),
            IntegerValue::Unset => Ok(py.None()),
        }
    }

    #[getter]
    fn transition_dynamics(&self) -> PyTransitionDynamics {
        transition_dynamics_to_py(self.inner.transition_dynamics())
    }

    #[getter]
    fn target_lane_offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.target_lane_offset())
    }

    #[getter]
    fn layer(&self) -> Option<PyLaneLayerType> {
        self.inner
            .layer()
            .cloned()
            .map(|inner| PyLaneLayerType { inner })
    }
}
impl_action_class!(PyAbsoluteLaneChangeAction, AbsoluteLaneChangeAction);
action_attributes_dict!(
    PyAbsoluteLaneChangeAction,
    |this: &PyAbsoluteLaneChangeAction, version| this.inner.attributes(version)
);

#[pyclass(name = "RelativeLaneChangeAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeLaneChangeAction {
    pub(crate) inner: RelativeLaneChangeAction,
}

#[pymethods]
impl PyRelativeLaneChangeAction {
    #[new]
    #[pyo3(signature = (lane, entity, transition_dynamics, target_lane_offset=None, *, layer=None))]
    fn new(
        lane: &Bound<'_, PyAny>,
        entity: String,
        transition_dynamics: &Bound<'_, PyAny>,
        target_lane_offset: Option<&Bound<'_, PyAny>>,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeLaneChangeAction::new(
                integer_from_any(lane)?,
                entity,
                transition_dynamics_from_any(transition_dynamics)?,
                optional_numeric(target_lane_offset)?,
                optional_lane_layer(layer)?,
            ),
        })
    }

    #[getter]
    fn lane(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.lane() {
            IntegerValue::Number(value) => value.into_py_any(py),
            IntegerValue::Expression(value) => value.clone().into_py_any(py),
            IntegerValue::Unset => Ok(py.None()),
        }
    }

    #[getter]
    fn target(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    fn transition_dynamics(&self) -> PyTransitionDynamics {
        transition_dynamics_to_py(self.inner.transition_dynamics())
    }

    #[getter]
    fn target_lane_offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.target_lane_offset())
    }

    #[getter]
    fn layer(&self) -> Option<PyLaneLayerType> {
        self.inner
            .layer()
            .cloned()
            .map(|inner| PyLaneLayerType { inner })
    }
}
impl_action_class!(PyRelativeLaneChangeAction, RelativeLaneChangeAction);
action_attributes_dict!(
    PyRelativeLaneChangeAction,
    |this: &PyRelativeLaneChangeAction, version| this.inner.attributes(version)
);

#[pyclass(name = "AbsoluteLaneOffsetAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAbsoluteLaneOffsetAction {
    pub(crate) inner: AbsoluteLaneOffsetAction,
}

#[pymethods]
impl PyAbsoluteLaneOffsetAction {
    #[new]
    #[pyo3(signature = (value, shape, maxlatacc=None, continuous=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        shape: &Bound<'_, PyAny>,
        maxlatacc: Option<&Bound<'_, PyAny>>,
        continuous: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AbsoluteLaneOffsetAction::new(
                numeric_from_any(value)?,
                dynamics_shape_from_any(shape)?,
                optional_numeric(maxlatacc)?,
                match continuous {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
            ),
        })
    }

    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.value())
    }

    #[getter]
    fn dynshape(&self) -> PyDynamicsShapes {
        PyDynamicsShapes {
            inner: self.inner.shape().clone(),
        }
    }

    #[getter]
    fn maxlatacc(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.max_lateral_acceleration())
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }
}
impl_action_class!(PyAbsoluteLaneOffsetAction, AbsoluteLaneOffsetAction);
action_attributes_dict!(
    PyAbsoluteLaneOffsetAction,
    |this: &PyAbsoluteLaneOffsetAction, _| {
        Ok(vec![(
            "value".to_owned(),
            this.inner.value().python_string(),
        )])
    }
);

#[pyclass(name = "RelativeLaneOffsetAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeLaneOffsetAction {
    pub(crate) inner: RelativeLaneOffsetAction,
}

#[pymethods]
impl PyRelativeLaneOffsetAction {
    #[new]
    #[pyo3(signature = (value, entity, shape, maxlatacc, continuous=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        entity: String,
        shape: &Bound<'_, PyAny>,
        maxlatacc: &Bound<'_, PyAny>,
        continuous: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeLaneOffsetAction::new(
                numeric_from_any(value)?,
                entity,
                dynamics_shape_from_any(shape)?,
                Some(numeric_from_any(maxlatacc)?),
                match continuous {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
            ),
        })
    }

    #[getter]
    fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.value())
    }

    #[getter]
    fn target(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    fn dynshape(&self) -> PyDynamicsShapes {
        PyDynamicsShapes {
            inner: self.inner.shape().clone(),
        }
    }

    #[getter]
    fn maxlatacc(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.max_lateral_acceleration())
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }
}
impl_action_class!(PyRelativeLaneOffsetAction, RelativeLaneOffsetAction);
action_attributes_dict!(
    PyRelativeLaneOffsetAction,
    |this: &PyRelativeLaneOffsetAction, _| {
        Ok(vec![
            ("value".to_owned(), this.inner.value().python_string()),
            ("entityRef".to_owned(), this.inner.entity().to_owned()),
        ])
    }
);

#[pyclass(name = "LateralDistanceAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLateralDistanceAction {
    pub(crate) inner: LateralDistanceAction,
}

#[pymethods]
impl PyLateralDistanceAction {
    #[new]
    #[pyo3(signature = (entity, distance=None, freespace=None, continuous=None, max_acceleration=None, max_deceleration=None, max_speed=None, coordinate_system=None, displacement=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "preserve the public Python action constructor"
    )]
    fn new(
        entity: String,
        distance: Option<&Bound<'_, PyAny>>,
        freespace: Option<&Bound<'_, PyAny>>,
        continuous: Option<&Bound<'_, PyAny>>,
        max_acceleration: Option<&Bound<'_, PyAny>>,
        max_deceleration: Option<&Bound<'_, PyAny>>,
        max_speed: Option<&Bound<'_, PyAny>>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        displacement: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let coordinate_system = match coordinate_system {
            Some(value) if !value.is_none() => coordinate_system_from_any(value)?,
            _ => CoordinateSystem::entity(),
        };
        let displacement = match displacement {
            Some(value) if !value.is_none() => lateral_displacement_from_any(value)?,
            _ => LateralDisplacement::any(),
        };
        let dynamics = DynamicsConstraints::new(
            optional_numeric(max_acceleration)?,
            optional_numeric(max_deceleration)?,
            optional_numeric(max_speed)?,
            None,
            None,
        );
        Ok(Self {
            inner: LateralDistanceAction::with_raw_distance(
                entity,
                distance
                    .filter(|value| !value.is_none())
                    .map(python_string)
                    .transpose()?,
                match freespace {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
                match continuous {
                    Some(value) => bool_from_any(value)?,
                    None => true,
                },
                dynamics,
                coordinate_system,
                displacement,
            ),
        })
    }

    #[getter]
    fn target(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    fn distance(&self) -> Option<&str> {
        self.inner.distance()
    }

    #[getter]
    fn freespace(&self) -> bool {
        self.inner.freespace()
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }

    #[getter]
    fn dynamic_constraint(&self) -> PyDynamicsConstraints {
        dynamics_constraints_to_py(self.inner.dynamics())
    }

    #[getter]
    fn coordinate_system(&self) -> PyCoordinateSystem {
        PyCoordinateSystem {
            inner: self.inner.coordinate_system().clone(),
        }
    }

    #[getter]
    fn displacement(&self) -> PyLateralDisplacement {
        PyLateralDisplacement::from_inner(self.inner.displacement().clone())
    }
}
impl_action_class!(PyLateralDistanceAction, LateralDistanceAction);
action_attributes_dict!(
    PyLateralDistanceAction,
    |this: &PyLateralDistanceAction, version| { this.inner.attributes(version) }
);

fn optional_lane_layer(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<LaneLayerType>> {
    match value {
        Some(value) if !value.is_none() => lane_layer_from_any(value).map(Some),
        _ => Ok(None),
    }
}

#[pyclass(name = "TeleportAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTeleportAction {
    pub(crate) inner: TeleportAction,
}

#[pymethods]
impl PyTeleportAction {
    #[new]
    fn new(position: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TeleportAction::new(position_value(position)?),
        })
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }
}
impl_action_class!(PyTeleportAction, TeleportAction);

fn position_value(value: &Bound<'_, PyAny>) -> PyResult<Position> {
    position(value).map_err(|_| PyTypeError::new_err("position input is not a valid Position"))
}

#[pyclass(name = "RandomRouteAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRandomRouteAction {
    pub(crate) inner: RandomRouteAction,
}

#[pymethods]
impl PyRandomRouteAction {
    #[new]
    fn new() -> Self {
        Self {
            inner: RandomRouteAction,
        }
    }
}
impl_action_class!(PyRandomRouteAction, RandomRouteAction);

#[pyclass(name = "AssignRouteAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAssignRouteAction {
    pub(crate) inner: AssignRouteAction,
}

#[pymethods]
impl PyAssignRouteAction {
    #[new]
    fn new(route: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AssignRouteAction::new(route_ref_from_any(route)?),
        })
    }

    #[getter]
    fn route(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        route_ref_to_py(py, self.inner.route_ref())
    }
}
impl_action_class!(PyAssignRouteAction, AssignRouteAction);

#[pyclass(name = "AcquirePositionAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAcquirePositionAction {
    pub(crate) inner: AcquirePositionAction,
}

#[pymethods]
impl PyAcquirePositionAction {
    #[new]
    fn new(position: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AcquirePositionAction::new(position_value(position)?),
        })
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }
}
impl_action_class!(PyAcquirePositionAction, AcquirePositionAction);

#[pyclass(name = "FollowTrajectoryAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyFollowTrajectoryAction {
    pub(crate) inner: FollowTrajectoryAction,
}

#[pymethods]
impl PyFollowTrajectoryAction {
    #[new]
    #[pyo3(signature = (trajectory, following_mode, reference_domain=None, scale=None, offset=None, initialDistanceOffset=None))]
    #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
    fn new(
        trajectory: &Bound<'_, PyAny>,
        following_mode: &Bound<'_, PyAny>,
        reference_domain: Option<&Bound<'_, PyAny>>,
        scale: Option<&Bound<'_, PyAny>>,
        offset: Option<&Bound<'_, PyAny>>,
        initialDistanceOffset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let reference = match reference_domain {
            Some(value) if !value.is_none() => Some(reference_context_from_py(value)?),
            _ => None,
        };
        Ok(Self {
            inner: FollowTrajectoryAction::with_timing(
                trajectory_ref_from_any(trajectory)?,
                following_mode_from_any(following_mode)?,
                reference,
                optional_numeric(scale)?,
                optional_numeric(offset)?,
                optional_numeric(initialDistanceOffset)?,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[getter]
    fn trajectory(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        trajectory_ref_to_py(py, self.inner.trajectory_ref())
    }

    #[getter]
    fn following_mode(&self) -> PyFollowingMode {
        PyFollowingMode {
            inner: self.inner.following_mode().clone(),
        }
    }

    #[getter]
    fn timeref(&self) -> PyTimeReference {
        PyTimeReference {
            inner: self.inner.time_reference().clone(),
        }
    }

    #[getter]
    #[pyo3(name = "initialDistanceOffset")]
    fn initial_distance_offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.initial_distance_offset())
    }
}

fn reference_context_from_py(value: &Bound<'_, PyAny>) -> PyResult<ReferenceContext> {
    if let Ok(value) = value.extract::<PyRef<'_, PyReferenceContext>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ReferenceContext::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ReferenceContext")
}

impl_action_class!(PyFollowTrajectoryAction, FollowTrajectoryAction);
action_attributes_dict!(
    PyFollowTrajectoryAction,
    |this: &PyFollowTrajectoryAction, _| {
        let attributes = this.inner.attributes();
        if attributes.is_empty()
            || attributes
                .iter()
                .all(|(_, value)| value == "0.0" || value == "None" || value.is_empty())
        {
            Ok(Vec::new())
        } else {
            Ok(attributes)
        }
    }
);

#[pyclass(name = "ObjectController", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyObjectController {
    pub(crate) inner: ObjectController,
}

#[pymethods]
impl PyObjectController {
    #[new]
    #[pyo3(signature = (name, catalog_ref=None, controller=None))]
    fn new(
        name: String,
        catalog_ref: Option<&Bound<'_, PyAny>>,
        controller: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let catalog_ref = catalog_ref.filter(|value| !value.is_none());
        let controller = controller.filter(|value| !value.is_none());
        if catalog_ref.is_some() == controller.is_some() {
            return Err(PyValueError::new_err(
                "Exactly one of catalog_ref or controller must be provided.",
            ));
        }
        let source = match (catalog_ref, controller) {
            (Some(value), None) => ObjectControllerSource::CatalogReference(
                value
                    .extract::<PyRef<'_, PyCatalogReference>>()
                    .map_err(|_| {
                        PyTypeError::new_err("catalog_ref input is not of type CatalogReference")
                    })?
                    .inner
                    .clone(),
            ),
            (None, Some(value)) => ObjectControllerSource::Controller(
                value
                    .extract::<PyRef<'_, PyController>>()
                    .map_err(|_| {
                        PyTypeError::new_err("controller input is not of type Controller")
                    })?
                    .inner
                    .clone(),
            ),
            _ => {
                return Err(PyValueError::new_err(
                    "Exactly one of catalog_ref or controller must be provided.",
                ));
            }
        };
        Ok(Self {
            inner: ObjectController::new(name, source),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        ObjectController::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn catalog_ref(&self) -> Option<Py<PyCatalogReference>> {
        match self.inner.controller() {
            ObjectControllerSource::CatalogReference(reference) => Python::attach(|py| {
                Py::new(
                    py,
                    PyCatalogReference {
                        inner: reference.clone(),
                    },
                )
                .ok()
            }),
            ObjectControllerSource::Controller(_) => None,
        }
    }

    #[getter]
    fn controller(&self) -> Option<Py<PyController>> {
        match self.inner.controller() {
            ObjectControllerSource::Controller(controller) => Python::attach(|py| {
                Py::new(
                    py,
                    PyController {
                        inner: controller.clone(),
                    },
                )
                .ok()
            }),
            ObjectControllerSource::CatalogReference(_) => None,
        }
    }
}

#[pyclass(name = "ActivateControllerAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyActivateControllerAction {
    pub(crate) inner: ActivateControllerAction,
}

#[pymethods]
impl PyActivateControllerAction {
    #[new]
    #[pyo3(signature = (lateral=None, longitudinal=None, animation=None, lighting=None, controllerRef=None))]
    #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
    fn new(
        lateral: Option<&Bound<'_, PyAny>>,
        longitudinal: Option<&Bound<'_, PyAny>>,
        animation: Option<&Bound<'_, PyAny>>,
        lighting: Option<&Bound<'_, PyAny>>,
        controllerRef: Option<String>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ActivateControllerAction::new(
                optional_bool(lateral)?,
                optional_bool(longitudinal)?,
                optional_bool(animation)?,
                optional_bool(lighting)?,
                controllerRef,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        ActivateControllerAction::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes(state::current_version()))
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.get_attribute_map() == other.get_attribute_map();
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyControllerAction>>() {
            let py = other.py();
            return other.activate_controller.as_ref().is_some_and(|value| {
                value
                    .bind(py)
                    .borrow()
                    .get_attribute_map()
                    .eq(&self.get_attribute_map())
            });
        }
        false
    }

    #[getter]
    fn lateral(&self) -> Option<bool> {
        self.inner.lateral()
    }

    #[getter]
    fn longitudinal(&self) -> Option<bool> {
        self.inner.longitudinal()
    }

    #[getter]
    fn animation(&self) -> Option<bool> {
        self.inner.animation()
    }

    #[getter]
    fn lighting(&self) -> Option<bool> {
        self.inner.lighting()
    }

    #[getter]
    #[pyo3(name = "controllerRef")]
    fn controller_ref(&self) -> Option<&str> {
        self.inner.controller_ref()
    }
}

impl PyActivateControllerAction {
    fn get_attribute_map(&self) -> Vec<(String, String)> {
        self.inner.attributes(state::current_version())
    }
}

#[pyclass(name = "AssignControllerAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAssignControllerAction {
    pub(crate) inner: AssignControllerAction,
}

#[pymethods]
impl PyAssignControllerAction {
    #[new]
    #[pyo3(signature = (controller, activateLateral=None, activateLongitudinal=None, activateLighting=None, activateAnimation=None))]
    #[expect(
        non_snake_case,
        reason = "preserve the public Python keyword arguments"
    )]
    fn new(
        controller: &Bound<'_, PyAny>,
        activateLateral: Option<&Bound<'_, PyAny>>,
        activateLongitudinal: Option<&Bound<'_, PyAny>>,
        activateLighting: Option<&Bound<'_, PyAny>>,
        activateAnimation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AssignControllerAction::new(assignable_controller_from_any(controller)?)
                .with_activation(
                    match activateLateral {
                        Some(value) => bool_from_any(value)?,
                        None => true,
                    },
                    match activateLongitudinal {
                        Some(value) => bool_from_any(value)?,
                        None => true,
                    },
                    match activateLighting {
                        Some(value) => bool_from_any(value)?,
                        None => false,
                    },
                    match activateAnimation {
                        Some(value) => bool_from_any(value)?,
                        None => false,
                    },
                ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        AssignControllerAction::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes(state::current_version()))
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.inner == other.inner;
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyControllerAction>>() {
            let py = other.py();
            return other
                .assign_controller
                .as_ref()
                .is_some_and(|value| value.bind(py).borrow().inner == self.inner);
        }
        false
    }

    #[getter]
    fn controller(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        assignable_controller_to_py(py, self.inner.controller())
    }

    #[setter]
    fn set_controller(&mut self, controller: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner = AssignControllerAction::new(assignable_controller_from_any(controller)?)
            .with_activation(
                self.inner.activate_lateral(),
                self.inner.activate_longitudinal(),
                self.inner.activate_lighting(),
                self.inner.activate_animation(),
            );
        Ok(())
    }

    #[getter]
    #[pyo3(name = "activateLateral")]
    fn activate_lateral(&self) -> bool {
        self.inner.activate_lateral()
    }

    #[getter]
    #[pyo3(name = "activateLongitudinal")]
    fn activate_longitudinal(&self) -> bool {
        self.inner.activate_longitudinal()
    }

    #[getter]
    #[pyo3(name = "activateLighting")]
    fn activate_lighting(&self) -> bool {
        self.inner.activate_lighting()
    }

    #[getter]
    #[pyo3(name = "activateAnimation")]
    fn activate_animation(&self) -> bool {
        self.inner.activate_animation()
    }
}

#[pyclass(
    name = "OverrideControllerValueAction",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyOverrideControllerValueAction {
    pub(crate) inner: OverrideControllerValueAction,
}

#[pymethods]
impl PyOverrideControllerValueAction {
    #[new]
    fn new() -> Self {
        Self {
            inner: OverrideControllerValueAction::new(),
        }
    }

    #[pyo3(signature = (active, value=None, rate=None))]
    fn set_clutch(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner.set_clutch(
            bool_from_any(active)?,
            value
                .map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0)),
            optional_numeric(rate)?,
        );
        Ok(())
    }

    #[pyo3(signature = (active, value=None, rate=None, interpret_as_force=None))]
    fn set_brake(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
        interpret_as_force: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner.set_brake(
            bool_from_any(active)?,
            value
                .map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0)),
            optional_numeric(rate)?,
            match interpret_as_force {
                Some(value) => bool_from_any(value)?,
                None => false,
            },
        );
        Ok(())
    }

    #[pyo3(signature = (active, value=None, rate=None))]
    fn set_throttle(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner.set_throttle(
            bool_from_any(active)?,
            value
                .map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0)),
            optional_numeric(rate)?,
        );
        Ok(())
    }

    #[pyo3(signature = (active, value=None, rate=None, torque=None))]
    fn set_steeringwheel(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
        torque: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner.set_steering_wheel(
            bool_from_any(active)?,
            value
                .map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0)),
            optional_numeric(rate)?,
            optional_numeric(torque)?,
        );
        Ok(())
    }

    #[pyo3(signature = (active, value=None, rate=None, interpret_as_force=None))]
    fn set_parkingbrake(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
        interpret_as_force: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner.set_parking_brake(
            bool_from_any(active)?,
            value
                .map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0)),
            optional_numeric(rate)?,
            match interpret_as_force {
                Some(value) => bool_from_any(value)?,
                None => false,
            },
        );
        Ok(())
    }

    #[pyo3(signature = (active, value=None))]
    fn set_gear(
        &mut self,
        active: &Bound<'_, PyAny>,
        value: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let gear = match value {
            None => GearValue::Manual(NumericValue::number(0.0)),
            Some(value) => match value.extract::<PyRef<'_, PyAutomaticGearType>>() {
                Ok(value) => GearValue::Automatic(value.inner.clone()),
                Err(_) => match value.extract::<String>() {
                    Ok(value) if AutomaticGearType::parse(&value).is_ok() => GearValue::Automatic(
                        AutomaticGearType::parse(&value).map_err(map_engine_error)?,
                    ),
                    _ => GearValue::Manual(numeric_from_any(value)?),
                },
            },
        };
        self.inner.set_gear(bool_from_any(active)?, gear);
        Ok(())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        OverrideControllerValueAction::parse_xml(
            &element_to_xml(element)?,
            state::current_version(),
        )
        .map(|inner| Self { inner })
        .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.inner == other.inner;
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyControllerAction>>() {
            let py = other.py();
            return other
                .override_controller
                .as_ref()
                .is_some_and(|value| value.bind(py).borrow().inner == self.inner);
        }
        false
    }
}

#[pyclass(name = "ControllerAction", module = "scenariogeneration.xosc")]
pub(crate) struct PyControllerAction {
    pub(crate) assign_controller: Option<Py<PyAssignControllerAction>>,
    pub(crate) override_controller: Option<Py<PyOverrideControllerValueAction>>,
    pub(crate) activate_controller: Option<Py<PyActivateControllerAction>>,
}

#[pymethods]
impl PyControllerAction {
    #[new]
    #[pyo3(signature = (assignControllerAction=None, overrideControllerValueAction=None, activateControllerAction=None))]
    #[expect(
        non_snake_case,
        reason = "preserve the public Python keyword arguments"
    )]
    fn new(
        assignControllerAction: Option<&Bound<'_, PyAny>>,
        overrideControllerValueAction: Option<&Bound<'_, PyAny>>,
        activateControllerAction: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let assign = match assignControllerAction {
            Some(value) if !value.is_none() => {
                Some(value.extract::<Py<PyAssignControllerAction>>()?)
            }
            _ => None,
        };
        let override_action = match overrideControllerValueAction {
            Some(value) if !value.is_none() => {
                Some(value.extract::<Py<PyOverrideControllerValueAction>>()?)
            }
            _ => None,
        };
        let activate = match activateControllerAction {
            Some(value) if !value.is_none() => {
                Some(value.extract::<Py<PyActivateControllerAction>>()?)
            }
            _ => None,
        };
        Ok(Self {
            assign_controller: assign,
            override_controller: override_action,
            activate_controller: activate,
        })
    }

    #[staticmethod]
    fn parse(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let parsed =
            ControllerAction::parse_xml(&element_to_xml(element)?, state::current_version())
                .map_err(map_engine_error)?;
        Ok(Self {
            assign_controller: parsed
                .assign_controller_action()
                .cloned()
                .map(|inner| Py::new(py, PyAssignControllerAction { inner }))
                .transpose()?,
            override_controller: parsed
                .override_controller_value_action()
                .cloned()
                .map(|inner| Py::new(py, PyOverrideControllerValueAction { inner }))
                .transpose()?,
            activate_controller: parsed
                .activate_controller_action()
                .cloned()
                .map(|inner| Py::new(py, PyActivateControllerAction { inner }))
                .transpose()?,
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .core(py)
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let py = other.py();
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.core(py) == other.core(py);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyAssignControllerAction>>() {
            return self
                .assign_controller
                .as_ref()
                .is_some_and(|value| value.bind(py).borrow().inner == other.inner);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyOverrideControllerValueAction>>() {
            return self
                .override_controller
                .as_ref()
                .is_some_and(|value| value.bind(py).borrow().inner == other.inner);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyActivateControllerAction>>() {
            return self.activate_controller.as_ref().is_some_and(|value| {
                value.bind(py).borrow().get_attribute_map() == other.get_attribute_map()
            });
        }
        false
    }

    #[getter]
    #[pyo3(name = "assignControllerAction")]
    fn assign_controller_action(&self, py: Python<'_>) -> Option<Py<PyAssignControllerAction>> {
        self.assign_controller
            .as_ref()
            .map(|value| value.clone_ref(py))
    }

    #[setter]
    #[pyo3(name = "assignControllerAction")]
    fn set_assign_controller_action(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.assign_controller = match value {
            Some(value) if !value.is_none() => {
                Some(value.extract::<Py<PyAssignControllerAction>>()?)
            }
            _ => None,
        };
        Ok(())
    }

    #[getter]
    #[pyo3(name = "overrideControllerValueAction")]
    fn override_controller_value_action(
        &self,
        py: Python<'_>,
    ) -> Option<Py<PyOverrideControllerValueAction>> {
        self.override_controller
            .as_ref()
            .map(|value| value.clone_ref(py))
    }

    #[getter]
    #[pyo3(name = "activateControllerAction")]
    fn activate_controller_action(&self, py: Python<'_>) -> Option<Py<PyActivateControllerAction>> {
        self.activate_controller
            .as_ref()
            .map(|value| value.clone_ref(py))
    }
}

impl PyControllerAction {
    fn core(&self, py: Python<'_>) -> ControllerAction {
        ControllerAction::new(
            self.assign_controller
                .as_ref()
                .map(|value| value.bind(py).borrow().inner.clone()),
            self.override_controller
                .as_ref()
                .map(|value| value.bind(py).borrow().inner.clone()),
            self.activate_controller
                .as_ref()
                .map(|value| value.bind(py).borrow().inner.clone()),
        )
    }
}

#[pyclass(name = "VisibilityAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVisibilityAction {
    pub(crate) inner: VisibilityAction,
}

#[pymethods]
impl PyVisibilityAction {
    #[new]
    fn new(
        graphics: &Bound<'_, PyAny>,
        traffic: &Bound<'_, PyAny>,
        sensors: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: VisibilityAction::new(
                bool_from_any(graphics)?,
                bool_from_any(traffic)?,
                bool_from_any(sensors)?,
            ),
        })
    }

    fn add_sensor_reference<'py>(
        slf: &Bound<'py, Self>,
        sensor_ref: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_sensor_reference(sensor_ref);
        Ok(slf.clone())
    }

    #[getter]
    fn graphics(&self) -> bool {
        self.inner.graphics()
    }

    #[getter]
    fn traffic(&self) -> bool {
        self.inner.traffic()
    }

    #[getter]
    fn sensors(&self) -> bool {
        self.inner.sensors()
    }

    #[getter]
    fn sensor_refs(&self) -> Vec<String> {
        self.inner.sensor_references().to_vec()
    }
}
impl_action_class!(PyVisibilityAction, VisibilityAction);
action_attributes_dict!(PyVisibilityAction, |this: &PyVisibilityAction, _| {
    Ok(this.inner.attributes())
});

#[pyclass(name = "SynchronizeAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySynchronizeAction {
    pub(crate) inner: SynchronizeAction,
}

#[pymethods]
impl PySynchronizeAction {
    #[new]
    #[pyo3(signature = (entity, entity_PositionType, target_PositionType, target_tolerance_master=None, target_tolerance=None, final_speed=None))]
    #[expect(
        non_snake_case,
        reason = "preserve the public Python keyword arguments"
    )]
    fn new(
        entity: String,
        entity_PositionType: &Bound<'_, PyAny>,
        target_PositionType: &Bound<'_, PyAny>,
        target_tolerance_master: Option<&Bound<'_, PyAny>>,
        target_tolerance: Option<&Bound<'_, PyAny>>,
        final_speed: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let entity_position = position_from_any(entity_PositionType).map_err(|_| {
            PyTypeError::new_err("entity_PositionType input is not a valid Position")
        })?;
        let target_position = position_from_any(target_PositionType).map_err(|_| {
            PyTypeError::new_err("target_PositionType input is not a valid Position")
        })?;
        let final_speed = match final_speed {
            Some(value) if !value.is_none() => Some(final_speed_from_any(value)?),
            _ => None,
        };
        Ok(Self {
            inner: SynchronizeAction::new(
                entity,
                entity_position,
                target_position,
                optional_numeric(target_tolerance_master)?,
                optional_numeric(target_tolerance)?,
                final_speed,
            ),
        })
    }

    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }

    #[getter]
    #[pyo3(name = "entity_PositionType")]
    fn entity_position_type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.entity_position().clone())
    }

    #[getter]
    #[pyo3(name = "target_PositionType")]
    fn target_position_type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.target_position().clone())
    }

    #[getter]
    fn target_tolerance_master(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.target_tolerance_master())
    }

    #[getter]
    fn target_tolerance(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.target_tolerance())
    }

    #[getter]
    fn final_speed(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        final_speed_to_py(py, self.inner.final_speed())
    }
}
impl_action_class!(PySynchronizeAction, SynchronizeAction);
action_attributes_dict!(
    PySynchronizeAction,
    |this: &PySynchronizeAction, version| { Ok(this.inner.attributes(version)) }
);

#[pyclass(name = "LightStateAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLightStateAction {
    pub(crate) inner: LightStateAction,
}

#[pymethods]
impl PyLightStateAction {
    #[new]
    #[pyo3(signature = (light_type, mode, transition_time=None, flashing_off_duration=None, flashing_on_duration=None, intensity=None, color=None))]
    fn new(
        light_type: &Bound<'_, PyAny>,
        mode: &Bound<'_, PyAny>,
        transition_time: Option<&Bound<'_, PyAny>>,
        flashing_off_duration: Option<&Bound<'_, PyAny>>,
        flashing_on_duration: Option<&Bound<'_, PyAny>>,
        intensity: Option<&Bound<'_, PyAny>>,
        color: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: LightStateAction::from_parts(
                light_type_from_any(light_type)?,
                light_mode_from_py(mode)?,
                transition_time
                    .map(numeric_from_any)
                    .transpose()?
                    .unwrap_or_else(|| NumericValue::number(0.0)),
                optional_numeric(flashing_off_duration)?,
                optional_numeric(flashing_on_duration)?,
                optional_numeric(intensity)?,
                color
                    .filter(|value| !value.is_none())
                    .map(color_from_any)
                    .transpose()?,
            ),
        })
    }

    #[getter]
    fn light_type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        light_type_to_py(py, self.inner.light_type())
    }

    #[getter]
    fn lightstate(&self) -> PyLightState {
        PyLightState {
            inner: self.inner.light_state().clone(),
        }
    }

    #[getter]
    fn transition_time(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.transition_time())
    }
}
impl_action_class!(PyLightStateAction, LightStateAction);
action_attributes_dict!(PyLightStateAction, |this: &PyLightStateAction, _| {
    Ok(vec![(
        "transitionTime".to_owned(),
        this.inner.transition_time().python_string(),
    )])
});

#[pyclass(name = "AnimationAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAnimationAction {
    pub(crate) inner: AnimationAction,
}

#[pymethods]
impl PyAnimationAction {
    #[new]
    #[pyo3(signature = (animation_type, duration=None, r#loop=None, state=None))]
    fn new(
        animation_type: &Bound<'_, PyAny>,
        duration: Option<&Bound<'_, PyAny>>,
        r#loop: Option<&Bound<'_, PyAny>>,
        state: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let looping = match r#loop {
            None => None,
            Some(value) if value.is_none() => None,
            Some(value) => {
                if !value.is_instance_of::<pyo3::types::PyBool>() {
                    return Err(PyTypeError::new_err("loop input is not of type bool"));
                }
                Some(value.extract::<bool>()?)
            }
        };
        Ok(Self {
            inner: AnimationAction::new(
                animation_type_from_any(animation_type)?,
                optional_numeric(duration)?,
                looping,
                optional_numeric(state)?,
            ),
        })
    }

    #[getter]
    fn animation_type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        animation_type_to_py(py, self.inner.animation_type())
    }

    #[getter]
    fn duration(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.duration())
    }

    #[getter]
    fn r#loop(&self) -> Option<bool> {
        self.inner.looping()
    }

    #[getter]
    fn state(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.state())
    }
}
impl_action_class!(PyAnimationAction, AnimationAction);
action_attributes_dict!(PyAnimationAction, |this: &PyAnimationAction, _| {
    let mut attributes = Vec::new();
    if let Some(duration) = this.inner.duration() {
        attributes.push(("animationDuration".to_owned(), duration.python_string()));
    }
    if let Some(looping) = this.inner.looping() {
        attributes.push((
            "loop".to_owned(),
            if looping { "true" } else { "false" }.to_owned(),
        ));
    }
    Ok(attributes)
});

#[pyclass(name = "ConnectTrailerAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyConnectTrailerAction {
    pub(crate) inner: ConnectTrailerAction,
}

#[pymethods]
impl PyConnectTrailerAction {
    #[new]
    fn new(trailer_ref: String) -> Self {
        Self {
            inner: ConnectTrailerAction::new(trailer_ref),
        }
    }

    #[getter]
    fn trailer_ref(&self) -> &str {
        self.inner.trailer_ref()
    }
}
impl_action_class!(PyConnectTrailerAction, ConnectTrailerAction);
action_attributes_dict!(
    PyConnectTrailerAction,
    |this: &PyConnectTrailerAction, _| {
        Ok(vec![(
            "trailerRef".to_owned(),
            this.inner.trailer_ref().to_owned(),
        )])
    }
);

#[pyclass(name = "DisconnectTrailerAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDisconnectTrailerAction {
    pub(crate) inner: DisconnectTrailerAction,
}

#[pymethods]
impl PyDisconnectTrailerAction {
    #[new]
    fn new() -> Self {
        Self {
            inner: DisconnectTrailerAction,
        }
    }
}
impl_action_class!(PyDisconnectTrailerAction, DisconnectTrailerAction);

macro_rules! numeric_ref_action_class {
    ($py:ident, $core:ty, $name:literal, $ref_getter:ident, $ptr_style:tt) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $py {
            pub(crate) inner: $core,
        }

        #[pymethods]
        impl $py {
            #[new]
            fn new(reference: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: <$core>::new(reference, numeric_from_any(value)?),
                })
            }

            #[getter]
            fn $ref_getter(&self) -> &str {
                self.inner.$ref_getter()
            }

            #[getter]
            fn value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
                numeric_to_py(py, self.inner.value())
            }
        }

        impl_action_class!($py, $core);
        action_attributes_dict!($py, |this: &$py, _| Ok(this.inner.attributes()));
    };
}

numeric_ref_action_class!(
    PyParameterAddAction,
    ParameterAddAction,
    "ParameterAddAction",
    parameter_ref,
    ()
);
numeric_ref_action_class!(
    PyParameterMultiplyAction,
    ParameterMultiplyAction,
    "ParameterMultiplyAction",
    parameter_ref,
    ()
);

#[pyclass(name = "ParameterSetAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameterSetAction {
    pub(crate) inner: ParameterSetAction,
}

#[pymethods]
impl PyParameterSetAction {
    #[new]
    fn new(parameter_ref: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: ParameterSetAction::new(parameter_ref, python_string(value)?),
        })
    }

    #[getter]
    fn parameter_ref(&self) -> &str {
        self.inner.parameter_ref()
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }
}
impl_action_class!(PyParameterSetAction, ParameterSetAction);
action_attributes_dict!(PyParameterSetAction, |this: &PyParameterSetAction, _| {
    Ok(this.inner.attributes())
});

macro_rules! string_ref_action_class {
    ($py:ident, $core:ty, $name:literal, $ref_getter:ident) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $py {
            pub(crate) inner: $core,
        }

        #[pymethods]
        impl $py {
            #[new]
            fn new(reference: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(Self {
                    inner: <$core>::new(reference, python_string(value)?),
                })
            }

            #[getter]
            fn $ref_getter(&self) -> &str {
                self.inner.$ref_getter()
            }

            #[getter]
            fn value(&self) -> &str {
                self.inner.value()
            }
        }

        impl_action_class!($py, $core);
        action_attributes_dict!($py, |this: &$py, _| Ok(this.inner.attributes()));
    };
}

string_ref_action_class!(
    PyVariableAddAction,
    VariableAddAction,
    "VariableAddAction",
    variable_ref
);
string_ref_action_class!(
    PyVariableMultiplyAction,
    VariableMultiplyAction,
    "VariableMultiplyAction",
    variable_ref
);
string_ref_action_class!(
    PyVariableSetAction,
    VariableSetAction,
    "VariableSetAction",
    variable_ref
);

#[pyclass(name = "TrafficSignalStateAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalStateAction {
    pub(crate) inner: TrafficSignalStateAction,
}

#[pymethods]
impl PyTrafficSignalStateAction {
    #[new]
    fn new(name: String, state: String) -> Self {
        Self {
            inner: TrafficSignalStateAction::new(name, state),
        }
    }

    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn state(&self) -> &str {
        self.inner.state()
    }
}
impl_action_class!(PyTrafficSignalStateAction, TrafficSignalStateAction);
action_attributes_dict!(
    PyTrafficSignalStateAction,
    |this: &PyTrafficSignalStateAction, _| Ok(this.inner.attributes())
);

#[pyclass(name = "AddEntityAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAddEntityAction {
    pub(crate) inner: AddEntityAction,
}

#[pymethods]
impl PyAddEntityAction {
    #[new]
    fn new(entityref: String, position: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: AddEntityAction::new(entityref, position_value(position)?),
        })
    }

    #[getter]
    fn entityref(&self) -> &str {
        self.inner.entity_ref()
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }
}
impl_action_class!(PyAddEntityAction, AddEntityAction);

#[pyclass(name = "DeleteEntityAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDeleteEntityAction {
    pub(crate) inner: DeleteEntityAction,
}

#[pymethods]
impl PyDeleteEntityAction {
    #[new]
    fn new(entityref: String) -> Self {
        Self {
            inner: DeleteEntityAction::new(entityref),
        }
    }

    #[getter]
    fn entityref(&self) -> &str {
        self.inner.entity_ref()
    }
}
impl_action_class!(PyDeleteEntityAction, DeleteEntityAction);

#[pyclass(
    name = "TrafficSignalControllerAction",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalControllerAction {
    pub(crate) inner: TrafficSignalControllerAction,
}

#[pymethods]
impl PyTrafficSignalControllerAction {
    #[new]
    fn new(phase: String, traffic_signalcontroller_ref: String) -> Self {
        Self {
            inner: TrafficSignalControllerAction::new(phase, traffic_signalcontroller_ref),
        }
    }

    #[getter]
    fn phase(&self) -> &str {
        self.inner.phase()
    }

    #[getter]
    fn traffic_signalcontroller_ref(&self) -> &str {
        self.inner.traffic_signal_controller_ref()
    }
}
impl_action_class!(
    PyTrafficSignalControllerAction,
    TrafficSignalControllerAction
);
action_attributes_dict!(
    PyTrafficSignalControllerAction,
    |this: &PyTrafficSignalControllerAction, _| Ok(this.inner.attributes())
);

#[pyclass(name = "TrafficSourceAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSourceAction {
    pub(crate) inner: TrafficSourceAction,
}

#[pymethods]
impl PyTrafficSourceAction {
    #[new]
    #[pyo3(signature = (rate, radius, position, trafficdefinition, velocity=None, name=None))]
    fn new(
        rate: &Bound<'_, PyAny>,
        radius: &Bound<'_, PyAny>,
        position: &Bound<'_, PyAny>,
        trafficdefinition: &Bound<'_, PyAny>,
        velocity: Option<&Bound<'_, PyAny>>,
        name: Option<String>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TrafficSourceAction::new(
                numeric_from_any(rate)?,
                numeric_from_any(radius)?,
                position_value(position)?,
                traffic_provider_from_any(trafficdefinition)?,
                optional_numeric(velocity)?,
                name,
            ),
        })
    }

    #[getter]
    fn rate(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.rate())
    }

    #[getter]
    fn radius(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.radius())
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }

    #[getter]
    fn trafficdefinition(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        traffic_provider_to_py(py, self.inner.traffic_definition())
    }

    #[getter]
    fn velocity(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.velocity())
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }
}
impl_action_class!(PyTrafficSourceAction, TrafficSourceAction);
action_attributes_dict!(
    PyTrafficSourceAction,
    |this: &PyTrafficSourceAction, version| Ok(this.inner.attributes(version))
);

#[pyclass(name = "TrafficSinkAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSinkAction {
    pub(crate) inner: TrafficSinkAction,
}

#[pymethods]
impl PyTrafficSinkAction {
    #[new]
    #[pyo3(signature = (radius, position, trafficdefinition=None, rate=None, name=None))]
    fn new(
        radius: &Bound<'_, PyAny>,
        position: &Bound<'_, PyAny>,
        trafficdefinition: Option<&Bound<'_, PyAny>>,
        rate: Option<&Bound<'_, PyAny>>,
        name: Option<String>,
    ) -> PyResult<Self> {
        let trafficdefinition = match trafficdefinition {
            Some(value) if !value.is_none() => Some(
                value
                    .extract::<PyRef<'_, PyTrafficDefinition>>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "trafficdefinition input is not of type TrafficDefinition",
                        )
                    })?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        Ok(Self {
            inner: TrafficSinkAction::new(
                numeric_from_any(radius)?,
                position_value(position)?,
                trafficdefinition,
                optional_numeric(rate)?,
                name,
            ),
        })
    }

    #[getter]
    fn radius(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.radius())
    }

    #[getter]
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }

    #[getter]
    fn trafficdefinition(&self) -> Option<PyTrafficDefinition> {
        self.inner
            .traffic_definition()
            .cloned()
            .map(|inner| PyTrafficDefinition { inner })
    }

    #[getter]
    fn rate(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.rate())
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }
}
impl_action_class!(PyTrafficSinkAction, TrafficSinkAction);
action_attributes_dict!(PyTrafficSinkAction, |this: &PyTrafficSinkAction, _| {
    Ok(this.inner.attributes())
});

fn traffic_swarm_velocity_from_any(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<TrafficSwarmVelocity>> {
    match value {
        None => Ok(None),
        Some(value) if value.is_none() => Ok(None),
        Some(value) => {
            if let Ok(range) = value.extract::<PyRef<'_, PyRange>>() {
                return Ok(Some(TrafficSwarmVelocity::Range(range.inner.clone())));
            }
            numeric_from_any(value).map(|value| Some(TrafficSwarmVelocity::Value(value)))
        }
    }
}

fn traffic_swarm_velocity_to_py(
    py: Python<'_>,
    value: Option<&TrafficSwarmVelocity>,
) -> PyResult<Py<PyAny>> {
    match value {
        None => Ok(py.None()),
        Some(TrafficSwarmVelocity::Value(value)) => numeric_to_py(py, value),
        Some(TrafficSwarmVelocity::Range(value)) => Ok(Py::new(
            py,
            PyRange {
                inner: value.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(name = "TrafficSwarmAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSwarmAction {
    pub(crate) inner: TrafficSwarmAction,
}

#[pymethods]
impl PyTrafficSwarmAction {
    #[new]
    #[pyo3(signature = (semimajoraxis, semiminoraxis, innerradius, offset, numberofvehicles, centralobject, trafficdefinition, velocity=None, name=None, direction_of_travel=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "preserve the public Python action constructor"
    )]
    fn new(
        semimajoraxis: &Bound<'_, PyAny>,
        semiminoraxis: &Bound<'_, PyAny>,
        innerradius: &Bound<'_, PyAny>,
        offset: &Bound<'_, PyAny>,
        numberofvehicles: &Bound<'_, PyAny>,
        centralobject: String,
        trafficdefinition: &Bound<'_, PyAny>,
        velocity: Option<&Bound<'_, PyAny>>,
        name: Option<String>,
        direction_of_travel: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let direction = match direction_of_travel {
            Some(value) if !value.is_none() => Some(
                value
                    .extract::<PyRef<'_, PyDirectionOfTravelDistribution>>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "direction_of_travel is not of type DirectionOfTravelDistribution",
                        )
                    })?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        Ok(Self {
            inner: TrafficSwarmAction::new(
                numeric_from_any(semimajoraxis)?,
                numeric_from_any(semiminoraxis)?,
                numeric_from_any(innerradius)?,
                numeric_from_any(offset)?,
                i64_from_any(numberofvehicles)?,
                centralobject,
                traffic_provider_from_any(trafficdefinition)?,
                traffic_swarm_velocity_from_any(velocity)?,
                name,
                direction,
            ),
        })
    }

    #[getter]
    fn semimajoraxis(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.semi_major_axis())
    }

    #[getter]
    fn semiminoraxis(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.semi_minor_axis())
    }

    #[getter]
    fn innerradius(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.inner_radius())
    }

    #[getter]
    fn offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.offset())
    }

    #[getter]
    fn numberofvehicles(&self) -> i64 {
        self.inner.number_of_vehicles()
    }

    #[getter]
    fn centralobject(&self) -> &str {
        self.inner.central_object()
    }

    #[getter]
    fn trafficdefinition(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        traffic_provider_to_py(py, self.inner.traffic_definition())
    }

    #[getter]
    fn velocity(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        traffic_swarm_velocity_to_py(py, self.inner.velocity())
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }

    #[getter]
    fn direction_of_travel(&self) -> Option<PyDirectionOfTravelDistribution> {
        self.inner
            .direction_of_travel()
            .cloned()
            .map(|inner| PyDirectionOfTravelDistribution { inner })
    }
}
impl_action_class!(PyTrafficSwarmAction, TrafficSwarmAction);
action_attributes_dict!(PyTrafficSwarmAction, |this: &PyTrafficSwarmAction, _| Ok(
    this.inner.attributes()
));

fn traffic_area_from_any(value: &Bound<'_, PyAny>) -> PyResult<TrafficArea> {
    if let Ok(polygon) = value.extract::<PyRef<'_, PyPolygon>>() {
        return Ok(TrafficArea::Polygon(polygon.inner.clone()));
    }
    if let Ok(range) = value.extract::<PyRef<'_, PyRoadRange>>() {
        return Ok(TrafficArea::RoadRange(range.inner.clone()));
    }
    if value.is_instance_of::<PyList>() {
        let mut ranges = Vec::new();
        for item in value.try_iter()? {
            let item = item?;
            let range = item.extract::<PyRef<'_, PyRoadRange>>().map_err(|_| {
                PyTypeError::new_err(
                    "trafficarea input is not of type Polygon, RoadRange or list[RoadRange]",
                )
            })?;
            ranges.push(range.inner.clone());
        }
        return Ok(TrafficArea::RoadRanges(ranges));
    }
    Err(PyTypeError::new_err(
        "trafficarea input is not of type Polygon, RoadRange or list[RoadRange]",
    ))
}

fn traffic_area_to_py(py: Python<'_>, value: &TrafficArea) -> PyResult<Py<PyAny>> {
    match value {
        TrafficArea::Polygon(polygon) => Ok(Py::new(
            py,
            PyPolygon {
                inner: polygon.clone(),
            },
        )?
        .into_any()),
        TrafficArea::RoadRange(range) => Ok(Py::new(
            py,
            PyRoadRange {
                inner: range.clone(),
            },
        )?
        .into_any()),
        TrafficArea::RoadRanges(ranges) => {
            let values = ranges
                .iter()
                .cloned()
                .map(|inner| Py::new(py, PyRoadRange { inner }))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(PyList::new(py, values)?.into_any().unbind())
        }
    }
}

#[pyclass(name = "TrafficAreaAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficAreaAction {
    pub(crate) inner: TrafficAreaAction,
}

#[pymethods]
impl PyTrafficAreaAction {
    #[new]
    #[pyo3(signature = (continuous, numberofentities, trafficdistribution, trafficarea, name=None))]
    fn new(
        continuous: &Bound<'_, PyAny>,
        numberofentities: &Bound<'_, PyAny>,
        trafficdistribution: &Bound<'_, PyAny>,
        trafficarea: &Bound<'_, PyAny>,
        name: Option<String>,
    ) -> PyResult<Self> {
        let distribution = trafficdistribution
            .extract::<PyRef<'_, PyTrafficDistribution>>()
            .map_err(|_| {
                PyTypeError::new_err("trafficdistribution input is not of type TrafficDistribution")
            })?
            .inner
            .clone();
        Ok(Self {
            inner: TrafficAreaAction::new(
                bool_from_any(continuous)?,
                i64_from_any(numberofentities)?,
                distribution,
                traffic_area_from_any(trafficarea)?,
                name,
            ),
        })
    }

    #[getter]
    fn continuous(&self) -> bool {
        self.inner.continuous()
    }

    #[getter]
    fn numberofentities(&self) -> i64 {
        self.inner.number_of_entities()
    }

    #[getter]
    fn trafficdistribution(&self) -> PyTrafficDistribution {
        PyTrafficDistribution {
            inner: self.inner.traffic_distribution().clone(),
        }
    }

    #[getter]
    fn trafficarea(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        traffic_area_to_py(py, self.inner.traffic_area())
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }
}
impl_action_class!(PyTrafficAreaAction, TrafficAreaAction);
action_attributes_dict!(PyTrafficAreaAction, |this: &PyTrafficAreaAction, _| {
    Ok(this.inner.attributes())
});

#[pyclass(name = "TrafficStopAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficStopAction {
    pub(crate) inner: TrafficStopAction,
}

#[pymethods]
impl PyTrafficStopAction {
    #[new]
    #[pyo3(signature = (name=None))]
    fn new(name: Option<String>) -> Self {
        Self {
            inner: TrafficStopAction::new(name),
        }
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name()
    }
}
impl_action_class!(PyTrafficStopAction, TrafficStopAction);
action_attributes_dict!(
    PyTrafficStopAction,
    |this: &PyTrafficStopAction, version| { this.inner.attributes(version) }
);

#[pyclass(name = "EnvironmentAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEnvironmentAction {
    pub(crate) inner: EnvironmentAction,
}

#[pymethods]
impl PyEnvironmentAction {
    #[new]
    fn new(environment: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: EnvironmentAction::new(environment_source_from_any(environment)?),
        })
    }

    #[getter]
    fn environment(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.environment() {
            EnvironmentSource::CatalogReference(reference) => Ok(Py::new(
                py,
                PyCatalogReference {
                    inner: reference.clone(),
                },
            )?
            .into_any()),
            EnvironmentSource::Environment(environment) => Ok(Py::new(
                py,
                PyEnvironment {
                    inner: (**environment).clone(),
                },
            )?
            .into_any()),
        }
    }
}
impl_action_class!(PyEnvironmentAction, EnvironmentAction);

#[pyclass(name = "CustomCommandAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCustomCommandAction {
    pub(crate) inner: CustomCommandAction,
}

#[pymethods]
impl PyCustomCommandAction {
    #[new]
    #[pyo3(signature = (r#type, content))]
    fn new(r#type: String, content: String) -> Self {
        Self {
            inner: CustomCommandAction::new(r#type, content),
        }
    }

    #[getter]
    fn r#type(&self) -> &str {
        self.inner.command_type()
    }

    #[getter]
    fn content(&self) -> &str {
        self.inner.content()
    }
}
impl_action_class!(PyCustomCommandAction, CustomCommandAction);

#[pyclass(name = "UserDefinedAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUserDefinedAction {
    pub(crate) inner: UserDefinedAction,
}

#[pymethods]
impl PyUserDefinedAction {
    #[new]
    fn new(custom_command_action: &Bound<'_, PyAny>) -> PyResult<Self> {
        let action = custom_command_action
            .extract::<PyRef<'_, PyCustomCommandAction>>()
            .map_err(|_| {
                PyTypeError::new_err(
                    "custom_command_action input is not of type CustomCommandAction",
                )
            })?;
        Ok(Self {
            inner: UserDefinedAction::new(action.inner.clone()),
        })
    }

    #[getter]
    fn custom_command_action(&self) -> PyCustomCommandAction {
        PyCustomCommandAction {
            inner: self.inner.custom_command().clone(),
        }
    }
}
impl_action_class!(PyUserDefinedAction, UserDefinedAction);

#[pyclass(name = "SetMonitorAction", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySetMonitorAction {
    pub(crate) inner: SetMonitorAction,
}

#[pymethods]
impl PySetMonitorAction {
    #[new]
    fn new(monitor_ref: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let valid_value = value.is_instance_of::<pyo3::types::PyBool>()
            || value.extract::<i64>().is_ok()
            || value.extract::<String>().is_ok();
        if !valid_value {
            return Err(PyTypeError::new_err(
                "monitor_ref must be a string (name of the referenced Monitor) \
                 and value must be a bool/str/int",
            ));
        }
        Ok(Self {
            inner: SetMonitorAction::new(monitor_ref, bool_from_any(value)?),
        })
    }

    #[getter]
    fn monitor_ref(&self) -> &str {
        self.inner.monitor_ref()
    }

    #[getter]
    fn value(&self) -> bool {
        self.inner.value()
    }
}
impl_action_class!(PySetMonitorAction, SetMonitorAction);
action_attributes_dict!(PySetMonitorAction, |this: &PySetMonitorAction, _| {
    Ok(this.inner.attributes())
});

pub(crate) fn private_action_to_py(py: Python<'_>, value: PrivateAction) -> PyResult<Py<PyAny>> {
    let action: Py<PyAny> = match value {
        PrivateAction::AbsoluteSpeed(inner) => {
            Py::new(py, PyAbsoluteSpeedAction { inner })?.into_any()
        }
        PrivateAction::RelativeSpeed(inner) => {
            Py::new(py, PyRelativeSpeedAction { inner })?.into_any()
        }
        PrivateAction::LongitudinalDistance(inner) => {
            Py::new(py, PyLongitudinalDistanceAction { inner })?.into_any()
        }
        PrivateAction::SpeedProfile(inner) => {
            Py::new(py, PySpeedProfileAction { inner })?.into_any()
        }
        PrivateAction::PreferredLaneLayer(inner) => {
            Py::new(py, PyPreferredLaneLayerAction { inner })?.into_any()
        }
        PrivateAction::AbsoluteLaneChange(inner) => {
            Py::new(py, PyAbsoluteLaneChangeAction { inner })?.into_any()
        }
        PrivateAction::RelativeLaneChange(inner) => {
            Py::new(py, PyRelativeLaneChangeAction { inner })?.into_any()
        }
        PrivateAction::AbsoluteLaneOffset(inner) => {
            Py::new(py, PyAbsoluteLaneOffsetAction { inner })?.into_any()
        }
        PrivateAction::RelativeLaneOffset(inner) => {
            Py::new(py, PyRelativeLaneOffsetAction { inner })?.into_any()
        }
        PrivateAction::LateralDistance(inner) => {
            Py::new(py, PyLateralDistanceAction { inner })?.into_any()
        }
        PrivateAction::Teleport(inner) => Py::new(py, PyTeleportAction { inner })?.into_any(),
        PrivateAction::RandomRoute(inner) => Py::new(py, PyRandomRouteAction { inner })?.into_any(),
        PrivateAction::AssignRoute(inner) => Py::new(py, PyAssignRouteAction { inner })?.into_any(),
        PrivateAction::AcquirePosition(inner) => {
            Py::new(py, PyAcquirePositionAction { inner })?.into_any()
        }
        PrivateAction::FollowTrajectory(inner) => {
            Py::new(py, PyFollowTrajectoryAction { inner })?.into_any()
        }
        PrivateAction::Controller(inner) => {
            let action = PyControllerAction {
                assign_controller: inner
                    .assign_controller_action()
                    .cloned()
                    .map(|inner| Py::new(py, PyAssignControllerAction { inner }))
                    .transpose()?,
                override_controller: inner
                    .override_controller_value_action()
                    .cloned()
                    .map(|inner| Py::new(py, PyOverrideControllerValueAction { inner }))
                    .transpose()?,
                activate_controller: inner
                    .activate_controller_action()
                    .cloned()
                    .map(|inner| Py::new(py, PyActivateControllerAction { inner }))
                    .transpose()?,
            };
            Py::new(py, action)?.into_any()
        }
        PrivateAction::ActivateController(inner) => {
            Py::new(py, PyActivateControllerAction { inner })?.into_any()
        }
        PrivateAction::AssignController(inner) => {
            Py::new(py, PyAssignControllerAction { inner })?.into_any()
        }
        PrivateAction::OverrideControllerValue(inner) => {
            Py::new(py, PyOverrideControllerValueAction { inner })?.into_any()
        }
        PrivateAction::Visibility(inner) => Py::new(py, PyVisibilityAction { inner })?.into_any(),
        PrivateAction::Synchronize(inner) => Py::new(py, PySynchronizeAction { inner })?.into_any(),
        PrivateAction::LightState(inner) => Py::new(py, PyLightStateAction { inner })?.into_any(),
        PrivateAction::Animation(inner) => Py::new(py, PyAnimationAction { inner })?.into_any(),
        PrivateAction::ConnectTrailer(inner) => {
            Py::new(py, PyConnectTrailerAction { inner })?.into_any()
        }
        PrivateAction::DisconnectTrailer(inner) => {
            Py::new(py, PyDisconnectTrailerAction { inner })?.into_any()
        }
    };
    Ok(action)
}

pub(crate) fn global_action_to_py(py: Python<'_>, value: GlobalAction) -> PyResult<Py<PyAny>> {
    let action: Py<PyAny> = match value {
        GlobalAction::Environment(inner) => Py::new(py, PyEnvironmentAction { inner })?.into_any(),
        GlobalAction::AddEntity(inner) => Py::new(py, PyAddEntityAction { inner })?.into_any(),
        GlobalAction::DeleteEntity(inner) => {
            Py::new(py, PyDeleteEntityAction { inner })?.into_any()
        }
        GlobalAction::ParameterAdd(inner) => {
            Py::new(py, PyParameterAddAction { inner })?.into_any()
        }
        GlobalAction::ParameterMultiply(inner) => {
            Py::new(py, PyParameterMultiplyAction { inner })?.into_any()
        }
        GlobalAction::ParameterSet(inner) => {
            Py::new(py, PyParameterSetAction { inner })?.into_any()
        }
        GlobalAction::VariableAdd(inner) => Py::new(py, PyVariableAddAction { inner })?.into_any(),
        GlobalAction::VariableMultiply(inner) => {
            Py::new(py, PyVariableMultiplyAction { inner })?.into_any()
        }
        GlobalAction::VariableSet(inner) => Py::new(py, PyVariableSetAction { inner })?.into_any(),
        GlobalAction::TrafficSignalState(inner) => {
            Py::new(py, PyTrafficSignalStateAction { inner })?.into_any()
        }
        GlobalAction::TrafficSignalController(inner) => {
            Py::new(py, PyTrafficSignalControllerAction { inner })?.into_any()
        }
        GlobalAction::TrafficSource(inner) => {
            Py::new(py, PyTrafficSourceAction { inner })?.into_any()
        }
        GlobalAction::TrafficSink(inner) => Py::new(py, PyTrafficSinkAction { inner })?.into_any(),
        GlobalAction::TrafficSwarm(inner) => {
            Py::new(py, PyTrafficSwarmAction { inner })?.into_any()
        }
        GlobalAction::TrafficArea(inner) => Py::new(py, PyTrafficAreaAction { inner })?.into_any(),
        GlobalAction::TrafficStop(inner) => Py::new(py, PyTrafficStopAction { inner })?.into_any(),
        GlobalAction::SetMonitor(inner) => Py::new(py, PySetMonitorAction { inner })?.into_any(),
    };
    Ok(action)
}

pub(crate) fn user_defined_action_to_py(
    py: Python<'_>,
    value: UserDefinedAction,
) -> PyResult<Py<PyAny>> {
    Ok(Py::new(py, PyUserDefinedAction { inner: value })?.into_any())
}

pub(crate) fn action_body_to_py(py: Python<'_>, value: ActionBody) -> PyResult<Py<PyAny>> {
    match value {
        ActionBody::Private(value) => private_action_to_py(py, *value),
        ActionBody::Global(value) => global_action_to_py(py, *value),
        ActionBody::UserDefined(value) => user_defined_action_to_py(py, *value),
    }
}

fn action_xml_from_any(value: &Bound<'_, PyAny>) -> PyResult<(String, OpenScenarioVersion)> {
    let version = state::current_version();
    let first = value
        .call_method0("get_element")
        .and_then(|element| element_to_xml(&element));
    if let Ok(xml) = first {
        return Ok((xml, version));
    }
    let latest = OpenScenarioVersion::new(1, 4);
    state::set_version(latest.major(), latest.minor());
    let result = value
        .call_method0("get_element")
        .and_then(|element| element_to_xml(&element));
    state::set_version(version.major(), version.minor());
    result.map(|xml| (xml, latest))
}

pub(crate) fn action_body_from_any(value: &Bound<'_, PyAny>) -> PyResult<ActionBody> {
    let (xml, version) = action_xml_from_any(value)?;
    if let Ok(action) = PrivateAction::parse_xml(&xml, version) {
        return Ok(action.into());
    }
    if let Ok(action) = GlobalAction::parse_xml(&xml, version) {
        return Ok(action.into());
    }
    UserDefinedAction::parse_xml(&xml, version)
        .map(Into::into)
        .map_err(map_engine_error)
}

pub(crate) fn private_action_from_any(value: &Bound<'_, PyAny>) -> PyResult<PrivateAction> {
    let (xml, version) = action_xml_from_any(value)?;
    PrivateAction::parse_xml(&xml, version).map_err(map_engine_error)
}

pub(crate) fn global_action_from_any(value: &Bound<'_, PyAny>) -> PyResult<GlobalAction> {
    let (xml, version) = action_xml_from_any(value)?;
    GlobalAction::parse_xml(&xml, version).map_err(map_engine_error)
}

pub(crate) fn user_defined_action_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<UserDefinedAction> {
    let (xml, version) = action_xml_from_any(value)?;
    UserDefinedAction::parse_xml(&xml, version).map_err(map_engine_error)
}

#[pyclass(name = "_Action", module = "scenariogeneration.xosc")]
pub(crate) struct PyAction {
    pub(crate) name: String,
    pub(crate) action: Py<PyAny>,
}

#[pymethods]
impl PyAction {
    #[new]
    fn new(name: String, action: &Bound<'_, PyAny>) -> Self {
        Self {
            name,
            action: action.clone().unbind(),
        }
    }

    #[staticmethod]
    fn parse(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let parsed = Action::parse_xml(&element_to_xml(element)?, state::current_version())
            .map_err(map_engine_error)?;
        Ok(Self {
            name: parsed.name().to_owned(),
            action: action_body_to_py(py, parsed.action().clone())?,
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = PyDict::new(py);
        attributes.set_item("name", &self.name)?;
        Ok(attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let et = py.import("xml.etree.ElementTree")?;
        let attributes = PyDict::new(py);
        attributes.set_item("name", &self.name)?;
        let element = et.call_method1("Element", ("Action", attributes))?;
        let child = self.action.bind(py).call_method0("get_element")?;
        element.call_method1("append", (child,))?;
        Ok(element)
    }

    fn __eq__<'py>(&self, py: Python<'py>, other: &Bound<'py, PyAny>) -> PyResult<bool> {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>()
            && self.name == other.name
        {
            return self.action.bind(py).eq(other.action.bind(py));
        }
        Ok(false)
    }

    #[getter]
    fn name(&self) -> &str {
        &self.name
    }

    #[getter]
    fn action(&self, py: Python<'_>) -> Py<PyAny> {
        self.action.clone_ref(py)
    }
}

#[pyclass(
    name = "_GlobalActionFactory",
    module = "scenariogeneration.xosc.actions"
)]
pub(crate) struct PyGlobalActionFactory;

#[pymethods]
impl PyGlobalActionFactory {
    #[staticmethod]
    fn parse_globalaction(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let action = GlobalAction::parse_xml(&element_to_xml(element)?, state::current_version())
            .map_err(map_engine_error)?;
        global_action_to_py(py, action)
    }
}

#[pyclass(
    name = "_PrivateActionFactory",
    module = "scenariogeneration.xosc.actions"
)]
pub(crate) struct PyPrivateActionFactory;

#[pymethods]
impl PyPrivateActionFactory {
    #[staticmethod]
    fn parse_privateaction(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let action = PrivateAction::parse_xml(&element_to_xml(element)?, state::current_version())
            .map_err(map_engine_error)?;
        private_action_to_py(py, action)
    }
}

#[pyclass(name = "_ActionType", module = "scenariogeneration.xosc.actions")]
pub(crate) struct PyActionType;

#[pymethods]
impl PyActionType {
    #[new]
    fn new() -> Self {
        Self
    }
}

#[pyclass(
    name = "_PrivateActionType",
    module = "scenariogeneration.xosc.actions"
)]
pub(crate) struct PyPrivateActionType;

#[pymethods]
impl PyPrivateActionType {
    #[new]
    fn new() -> Self {
        Self
    }
}

fn add_action_enums(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PySpeedTargetValueType>()?;
    module.add_class::<PyLongitudinalDisplacement>()?;
    module.add_class::<PyLateralDisplacement>()?;
    module.add_class::<PyAutomaticGearType>()?;
    module.add_class::<PyLightMode>()?;
    module.add_class::<PyVehicleComponentType>()?;
    module.add_class::<PyVehicleLightType>()?;
    module.add_class::<PyPedestrianMotionType>()?;
    Ok(())
}

fn add_action_classes(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyAction>()?;
    module.add_class::<PyActionType>()?;
    module.add_class::<PyPrivateActionType>()?;
    module.add_class::<PyPrivateActionFactory>()?;
    module.add_class::<PyGlobalActionFactory>()?;
    module.add_class::<PyAbsoluteSpeedAction>()?;
    module.add_class::<PyRelativeSpeedAction>()?;
    module.add_class::<PyLongitudinalDistanceAction>()?;
    module.add_class::<PySpeedProfileAction>()?;
    module.add_class::<PyPreferredLaneLayerAction>()?;
    module.add_class::<PyAbsoluteLaneChangeAction>()?;
    module.add_class::<PyRelativeLaneChangeAction>()?;
    module.add_class::<PyAbsoluteLaneOffsetAction>()?;
    module.add_class::<PyRelativeLaneOffsetAction>()?;
    module.add_class::<PyLateralDistanceAction>()?;
    module.add_class::<PyTeleportAction>()?;
    module.add_class::<PyRandomRouteAction>()?;
    module.add_class::<PyAssignRouteAction>()?;
    module.add_class::<PyAcquirePositionAction>()?;
    module.add_class::<PyFollowTrajectoryAction>()?;
    module.add_class::<PyObjectController>()?;
    module.add_class::<PyActivateControllerAction>()?;
    module.add_class::<PyAssignControllerAction>()?;
    module.add_class::<PyOverrideControllerValueAction>()?;
    module.add_class::<PyControllerAction>()?;
    module.add_class::<PyVisibilityAction>()?;
    module.add_class::<PySynchronizeAction>()?;
    module.add_class::<PyLightStateAction>()?;
    module.add_class::<PyAnimationAction>()?;
    module.add_class::<PyConnectTrailerAction>()?;
    module.add_class::<PyDisconnectTrailerAction>()?;
    module.add_class::<PyParameterAddAction>()?;
    module.add_class::<PyParameterMultiplyAction>()?;
    module.add_class::<PyParameterSetAction>()?;
    module.add_class::<PyVariableAddAction>()?;
    module.add_class::<PyVariableMultiplyAction>()?;
    module.add_class::<PyVariableSetAction>()?;
    module.add_class::<PyTrafficSignalStateAction>()?;
    module.add_class::<PyAddEntityAction>()?;
    module.add_class::<PyDeleteEntityAction>()?;
    module.add_class::<PyTrafficSignalControllerAction>()?;
    module.add_class::<PyTrafficSourceAction>()?;
    module.add_class::<PyTrafficSinkAction>()?;
    module.add_class::<PyTrafficSwarmAction>()?;
    module.add_class::<PyTrafficAreaAction>()?;
    module.add_class::<PyTrafficStopAction>()?;
    module.add_class::<PyEnvironmentAction>()?;
    module.add_class::<PyCustomCommandAction>()?;
    module.add_class::<PyUserDefinedAction>()?;
    module.add_class::<PySetMonitorAction>()?;
    Ok(())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_action_enums(module)?;
    add_action_classes(module)?;

    let actions = crate::new_submodule(module, "actions")?;
    add_action_enums(&actions)?;
    add_action_classes(&actions)?;
    actions.add("_MINOR_VERSION", 4i32)?;
    actions.add("XMLNS", "http://www.w3.org/2001/XMLSchema-instance")?;
    actions.add("XSI", "OpenScenario.xsd")?;
    actions.add(
        "VersionBase",
        module
            .py()
            .get_type::<crate::xosc_parameters::PyVersionBase>(),
    )?;
    crate::attach_submodule(module, "actions", &actions)?;
    Ok(())
}

pub(crate) fn register_enumerations(module: &Bound<'_, PyModule>) -> PyResult<()> {
    add_action_enums(module)
}

impl_sg_version_methods!(
    PySpeedTargetValueType,
    PyLongitudinalDisplacement,
    PyLateralDisplacement,
    PyAutomaticGearType,
    PyLightMode,
    PyVehicleComponentType,
    PyVehicleLightType,
    PyPedestrianMotionType,
    PyAbsoluteSpeedAction,
    PyRelativeSpeedAction,
    PyLongitudinalDistanceAction,
    PySpeedProfileAction,
    PyPreferredLaneLayerAction,
    PyAbsoluteLaneChangeAction,
    PyRelativeLaneChangeAction,
    PyAbsoluteLaneOffsetAction,
    PyRelativeLaneOffsetAction,
    PyLateralDistanceAction,
    PyTeleportAction,
    PyRandomRouteAction,
    PyAssignRouteAction,
    PyAcquirePositionAction,
    PyFollowTrajectoryAction,
    PyObjectController,
    PyActivateControllerAction,
    PyAssignControllerAction,
    PyOverrideControllerValueAction,
    PyControllerAction,
    PyVisibilityAction,
    PySynchronizeAction,
    PyLightStateAction,
    PyAnimationAction,
    PyConnectTrailerAction,
    PyDisconnectTrailerAction,
    PyParameterAddAction,
    PyParameterMultiplyAction,
    PyParameterSetAction,
    PyVariableAddAction,
    PyVariableMultiplyAction,
    PyVariableSetAction,
    PyTrafficSignalStateAction,
    PyAddEntityAction,
    PyDeleteEntityAction,
    PyTrafficSignalControllerAction,
    PyTrafficSourceAction,
    PyTrafficSinkAction,
    PyTrafficSwarmAction,
    PyTrafficAreaAction,
    PyTrafficStopAction,
    PyEnvironmentAction,
    PyCustomCommandAction,
    PyUserDefinedAction,
    PySetMonitorAction,
    PyAction,
);
