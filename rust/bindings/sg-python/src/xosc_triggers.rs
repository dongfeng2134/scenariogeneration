use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::{
    AccelerationCondition, AngleCondition, AngleType, CollisionCondition, ConditionEdge,
    ConditionGroup, CoordinateSystem, DirectionalDimension, DistanceCondition, EndOfRoadCondition,
    EntityCondition, EntityTrigger, OffroadCondition, ParameterCondition, Priority,
    ReachPositionCondition, RelativeAngleCondition, RelativeClearanceCondition,
    RelativeDistanceCondition, RelativeDistanceType, RelativeSpeedCondition, RoutingAlgorithm,
    SimulationTimeCondition, SpeedCondition, StandStillCondition, StoryboardElementState,
    StoryboardElementStateCondition, StoryboardElementType, TimeHeadwayCondition,
    TimeOfDayCondition, TimeToCollisionCondition, TimeToCollisionTarget, TrafficSignalCondition,
    TrafficSignalControllerCondition, TraveledDistanceCondition, Trigger, TriggerCondition,
    TriggeringEntities, TriggeringEntitiesRule, TriggeringPoint, UserDefinedValueCondition,
    ValueCondition, ValueTrigger, VariableCondition,
};

use crate::state;
use crate::xosc_entities::{numeric_from_any, object_type_from_any};
use crate::xosc_parameters::{
    attributes_to_dict, emit_warnings, enum_fallback_type_error, python_string, rule_from_any,
};
use crate::xosc_positions::position_from_any;
use crate::{element_to_xml, map_engine_error, xml_to_element};

macro_rules! py_trigger_enum {
    ($field:ident, $name:literal, $core:ty, [$(($method:ident, $pyname:literal, $ctor:ident)),+ $(,)?]) => {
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
                fn $method() -> Self {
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

py_trigger_enum!(
    PyConditionEdge,
    "ConditionEdge",
    ConditionEdge,
    [
        (rising, "rising", rising),
        (falling, "falling", falling),
        (rising_or_falling, "risingOrFalling", rising_or_falling),
        (none, "none", none),
    ]
);
py_trigger_enum!(
    PyTriggeringEntitiesRule,
    "TriggeringEntitiesRule",
    TriggeringEntitiesRule,
    [(any, "any", any), (all, "all", all)]
);
py_trigger_enum!(
    PyRelativeDistanceType,
    "RelativeDistanceType",
    RelativeDistanceType,
    [
        (longitudinal, "longitudinal", longitudinal),
        (lateral, "lateral", lateral),
        (cartesian_distance, "cartesianDistance", cartesian_distance),
        (euclidian_distance, "euclidianDistance", euclidian_distance),
    ]
);
py_trigger_enum!(
    PyRoutingAlgorithm,
    "RoutingAlgorithm",
    RoutingAlgorithm,
    [
        (assigned_route, "assignedRoute", assigned_route),
        (fastest, "fastest", fastest),
        (
            least_intersections,
            "leastIntersections",
            least_intersections
        ),
        (shortest, "shortest", shortest),
        (undefined, "undefined", undefined),
    ]
);
py_trigger_enum!(
    PyDirectionalDimension,
    "DirectionalDimension",
    DirectionalDimension,
    [
        (longitudinal, "longitudinal", longitudinal),
        (lateral, "lateral", lateral),
        (vertical, "vertical", vertical),
    ]
);
py_trigger_enum!(
    PyAngleType,
    "AngleType",
    AngleType,
    [
        (heading, "heading", heading),
        (pitch, "pitch", pitch),
        (roll, "roll", roll),
    ]
);
py_trigger_enum!(
    PyStoryboardElementType,
    "StoryboardElementType",
    StoryboardElementType,
    [
        (story, "story", story),
        (act, "act", act),
        (maneuver, "maneuver", maneuver),
        (event, "event", event),
        (action, "action", action),
        (maneuver_group, "maneuverGroup", maneuver_group),
    ]
);
py_trigger_enum!(
    PyStoryboardElementState,
    "StoryboardElementState",
    StoryboardElementState,
    [
        (start_transition, "startTransition", start_transition),
        (end_transition, "endTransition", end_transition),
        (stop_transition, "stopTransition", stop_transition),
        (skip_transition, "skipTransition", skip_transition),
        (complete_state, "completeState", complete_state),
        (running_state, "runningState", running_state),
        (standby_state, "standbyState", standby_state),
    ]
);
py_trigger_enum!(
    PyPriority,
    "Priority",
    Priority,
    [
        (overwrite, "overwrite", overwrite),
        (override_priority, "override", override_priority),
        (skip, "skip", skip),
        (parallel, "parallel", parallel),
    ]
);
py_trigger_enum!(
    PyCoordinateSystem,
    "CoordinateSystem",
    CoordinateSystem,
    [
        (entity, "entity", entity),
        (lane, "lane", lane),
        (road, "road", road),
        (trajectory, "trajectory", trajectory),
        (world, "world", world),
    ]
);

macro_rules! enum_from_any {
    ($fn_name:ident, $py:ident, $core:ty, $label:literal) => {
        pub(crate) fn $fn_name(value: &Bound<'_, PyAny>) -> PyResult<$core> {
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

enum_from_any!(
    condition_edge_from_any,
    PyConditionEdge,
    ConditionEdge,
    "ConditionEdge"
);
enum_from_any!(
    triggering_entities_rule_from_any,
    PyTriggeringEntitiesRule,
    TriggeringEntitiesRule,
    "TriggeringEntitiesRule"
);
enum_from_any!(
    relative_distance_type_from_any,
    PyRelativeDistanceType,
    RelativeDistanceType,
    "RelativeDistanceType"
);
enum_from_any!(
    routing_algorithm_from_any,
    PyRoutingAlgorithm,
    RoutingAlgorithm,
    "RoutingAlgorithm"
);
enum_from_any!(
    directional_dimension_from_any,
    PyDirectionalDimension,
    DirectionalDimension,
    "DirectionalDimension"
);
enum_from_any!(angle_type_from_any, PyAngleType, AngleType, "AngleType");
enum_from_any!(
    storyboard_element_type_from_any,
    PyStoryboardElementType,
    StoryboardElementType,
    "StoryboardElementType"
);
enum_from_any!(
    storyboard_element_state_from_any,
    PyStoryboardElementState,
    StoryboardElementState,
    "StoryboardElementState"
);
enum_from_any!(
    coordinate_system_from_any,
    PyCoordinateSystem,
    CoordinateSystem,
    "CoordinateSystem"
);
enum_from_any!(priority_from_any, PyPriority, Priority, "Priority");

fn optional_enum<T>(
    value: Option<&Bound<'_, PyAny>>,
    parse: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    match value {
        Some(value) if !value.is_none() => parse(value).map(Some),
        _ => Ok(None),
    }
}

fn numeric_to_py(py: Python<'_>, value: &sg_engine::xosc::NumericValue) -> PyResult<Py<PyAny>> {
    use pyo3::IntoPyObjectExt;

    match value {
        sg_engine::xosc::NumericValue::Number(number) => number.into_py_any(py),
        sg_engine::xosc::NumericValue::Expression(expression) => expression.clone().into_py_any(py),
        sg_engine::xosc::NumericValue::Unset => Ok(py.None()),
    }
}

fn trigger_point_from_str(value: &str) -> PyResult<TriggeringPoint> {
    TriggeringPoint::parse(value).map_err(map_engine_error)
}

macro_rules! entity_condition_class {
    ($py:ident, $core:ty) => {
        #[pymethods]
        impl $py {
            fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let xml = self
                    .inner
                    .to_xml(state::current_version())
                    .map_err(map_engine_error)?;
                xml_to_element(py, &xml)
            }

            #[staticmethod]
            fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
                let xml = element_to_xml(element)?;
                <$core>::parse_xml(&xml, state::current_version())
                    .map(|inner| Self { inner })
                    .map_err(map_engine_error)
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

macro_rules! value_condition_class {
    ($py:ident, $core:ty) => {
        #[pymethods]
        impl $py {
            fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let xml = self
                    .inner
                    .to_xml(state::current_version())
                    .map_err(map_engine_error)?;
                xml_to_element(py, &xml)
            }

            #[staticmethod]
            fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
                let xml = element_to_xml(element)?;
                <$core>::parse_xml(&xml)
                    .map(|inner| Self { inner })
                    .map_err(map_engine_error)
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

#[pyclass(name = "EndOfRoadCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEndOfRoadCondition {
    inner: EndOfRoadCondition,
}

#[pymethods]
impl PyEndOfRoadCondition {
    #[new]
    fn new(duration: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: EndOfRoadCondition::new(numeric_from_any(duration)?),
        })
    }
}
entity_condition_class!(PyEndOfRoadCondition, EndOfRoadCondition);

#[pyclass(name = "CollisionCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCollisionCondition {
    inner: CollisionCondition,
}

#[pymethods]
impl PyCollisionCondition {
    #[new]
    fn new(entity: &Bound<'_, PyAny>) -> PyResult<Self> {
        let inner = if let Ok(entity) = entity.extract::<String>() {
            CollisionCondition::entity_ref(entity)
        } else {
            CollisionCondition::object_type(object_type_from_any(entity)?)
        };
        Ok(Self { inner })
    }
}
entity_condition_class!(PyCollisionCondition, CollisionCondition);

#[pyclass(name = "OffroadCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyOffroadCondition {
    inner: OffroadCondition,
}

#[pymethods]
impl PyOffroadCondition {
    #[new]
    fn new(duration: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: OffroadCondition::new(numeric_from_any(duration)?),
        })
    }
}
entity_condition_class!(PyOffroadCondition, OffroadCondition);

#[pyclass(name = "TimeHeadwayCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTimeHeadwayCondition {
    inner: TimeHeadwayCondition,
}

#[pymethods]
impl PyTimeHeadwayCondition {
    #[new]
    #[pyo3(signature = (entity, value, rule, alongroute=true, freespace=true, distance_type=None, coordinate_system=None, routing_algorithm=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        entity: String,
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        alongroute: bool,
        freespace: bool,
        distance_type: Option<&Bound<'_, PyAny>>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        routing_algorithm: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TimeHeadwayCondition::new(
                entity,
                numeric_from_any(value)?,
                rule_from_any(rule)?,
                alongroute,
                freespace,
                match optional_enum(distance_type, relative_distance_type_from_any)? {
                    Some(value) => value,
                    None => RelativeDistanceType::longitudinal(),
                },
                match optional_enum(coordinate_system, coordinate_system_from_any)? {
                    Some(value) => value,
                    None => CoordinateSystem::road(),
                },
                optional_enum(routing_algorithm, routing_algorithm_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyTimeHeadwayCondition, TimeHeadwayCondition);

#[pyclass(name = "TimeToCollisionCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTimeToCollisionCondition {
    inner: TimeToCollisionCondition,
}

#[pymethods]
impl PyTimeToCollisionCondition {
    #[new]
    #[pyo3(signature = (value, rule, alongroute=true, freespace=true, entity=None, position=None, distance_type=None, coordinate_system=None, routing_algorithm=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        alongroute: bool,
        freespace: bool,
        entity: Option<&Bound<'_, PyAny>>,
        position: Option<&Bound<'_, PyAny>>,
        distance_type: Option<&Bound<'_, PyAny>>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        routing_algorithm: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let entity = entity.filter(|value| !value.is_none());
        let position = position.filter(|value| !value.is_none());
        if entity.is_some() && position.is_some() {
            return Err(crate::ToManyOptionalArguments::new_err(
                "Can only have either entity of position, not both",
            ));
        }
        let target = if let Some(entity) = entity {
            TimeToCollisionTarget::EntityRef(python_string(entity)?)
        } else if let Some(position) = position {
            TimeToCollisionTarget::Position(Box::new(
                position_from_any(position)
                    .map_err(|_| PyTypeError::new_err("input position is not a valid Position"))?,
            ))
        } else {
            return Err(PyValueError::new_err("neither position or entity was set."));
        };
        Ok(Self {
            inner: TimeToCollisionCondition::new(
                numeric_from_any(value)?,
                rule_from_any(rule)?,
                target,
                alongroute,
                freespace,
                match optional_enum(distance_type, relative_distance_type_from_any)? {
                    Some(value) => value,
                    None => RelativeDistanceType::longitudinal(),
                },
                match optional_enum(coordinate_system, coordinate_system_from_any)? {
                    Some(value) => value,
                    None => CoordinateSystem::road(),
                },
                optional_enum(routing_algorithm, routing_algorithm_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyTimeToCollisionCondition, TimeToCollisionCondition);

#[pyclass(name = "AccelerationCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAccelerationCondition {
    inner: AccelerationCondition,
}

#[pymethods]
impl PyAccelerationCondition {
    #[new]
    #[pyo3(signature = (value, rule, direction=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        direction: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AccelerationCondition::new(
                numeric_from_any(value)?,
                rule_from_any(rule)?,
                optional_enum(direction, directional_dimension_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyAccelerationCondition, AccelerationCondition);

#[pyclass(name = "StandStillCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyStandStillCondition {
    inner: StandStillCondition,
}

#[pymethods]
impl PyStandStillCondition {
    #[new]
    fn new(duration: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: StandStillCondition::new(numeric_from_any(duration)?),
        })
    }
}
entity_condition_class!(PyStandStillCondition, StandStillCondition);

#[pyclass(name = "SpeedCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySpeedCondition {
    inner: SpeedCondition,
}

#[pymethods]
impl PySpeedCondition {
    #[new]
    #[pyo3(signature = (value, rule, directional_dimension=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        directional_dimension: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: SpeedCondition::new(
                numeric_from_any(value)?,
                rule_from_any(rule)?,
                optional_enum(directional_dimension, directional_dimension_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PySpeedCondition, SpeedCondition);

#[pyclass(name = "RelativeSpeedCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeSpeedCondition {
    inner: RelativeSpeedCondition,
}

#[pymethods]
impl PyRelativeSpeedCondition {
    #[new]
    #[pyo3(signature = (value, rule, entity, directional_dimension=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        entity: String,
        directional_dimension: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeSpeedCondition::new(
                numeric_from_any(value)?,
                rule_from_any(rule)?,
                entity,
                optional_enum(directional_dimension, directional_dimension_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyRelativeSpeedCondition, RelativeSpeedCondition);

#[pyclass(name = "TraveledDistanceCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTraveledDistanceCondition {
    inner: TraveledDistanceCondition,
}

#[pymethods]
impl PyTraveledDistanceCondition {
    #[new]
    fn new(value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TraveledDistanceCondition::new(numeric_from_any(value)?),
        })
    }
}
entity_condition_class!(PyTraveledDistanceCondition, TraveledDistanceCondition);

#[pyclass(name = "ReachPositionCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyReachPositionCondition {
    inner: ReachPositionCondition,
}

#[pymethods]
impl PyReachPositionCondition {
    #[new]
    fn new(position: &Bound<'_, PyAny>, tolerance: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: ReachPositionCondition::new(
                position_from_any(position)
                    .map_err(|_| PyTypeError::new_err("input position is not a valid Position"))?,
                numeric_from_any(tolerance)?,
            ),
        })
    }
}
entity_condition_class!(PyReachPositionCondition, ReachPositionCondition);

#[pyclass(name = "DistanceCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDistanceCondition {
    inner: DistanceCondition,
}

#[pymethods]
impl PyDistanceCondition {
    #[new]
    #[pyo3(signature = (value, rule, position, alongroute=true, freespace=true, distance_type=None, coordinate_system=None, routing_algorithm=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        position: &Bound<'_, PyAny>,
        alongroute: bool,
        freespace: bool,
        distance_type: Option<&Bound<'_, PyAny>>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        routing_algorithm: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: DistanceCondition::new(
                python_string(value)?,
                rule_from_any(rule)?,
                position_from_any(position)
                    .map_err(|_| PyTypeError::new_err("input position is not a valid Position"))?,
                alongroute,
                freespace,
                match optional_enum(distance_type, relative_distance_type_from_any)? {
                    Some(value) => value,
                    None => RelativeDistanceType::longitudinal(),
                },
                match optional_enum(coordinate_system, coordinate_system_from_any)? {
                    Some(value) => value,
                    None => CoordinateSystem::road(),
                },
                optional_enum(routing_algorithm, routing_algorithm_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyDistanceCondition, DistanceCondition);

#[pyclass(name = "RelativeDistanceCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeDistanceCondition {
    inner: RelativeDistanceCondition,
}

#[pymethods]
impl PyRelativeDistanceCondition {
    #[new]
    #[pyo3(signature = (value, rule, dist_type, entity, alongroute=true, freespace=true, coordinate_system=None, routing_algorithm=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        value: &Bound<'_, PyAny>,
        rule: &Bound<'_, PyAny>,
        dist_type: &Bound<'_, PyAny>,
        entity: String,
        alongroute: bool,
        freespace: bool,
        coordinate_system: Option<&Bound<'_, PyAny>>,
        routing_algorithm: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeDistanceCondition::new(
                python_string(value)?,
                rule_from_any(rule)?,
                relative_distance_type_from_any(dist_type)?,
                entity,
                alongroute,
                freespace,
                match optional_enum(coordinate_system, coordinate_system_from_any)? {
                    Some(value) => value,
                    None => CoordinateSystem::entity(),
                },
                optional_enum(routing_algorithm, routing_algorithm_from_any)?,
            ),
        })
    }
}
entity_condition_class!(PyRelativeDistanceCondition, RelativeDistanceCondition);

#[pyclass(
    name = "RelativeClearanceCondition",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyRelativeClearanceCondition {
    inner: RelativeClearanceCondition,
}

#[pymethods]
impl PyRelativeClearanceCondition {
    #[new]
    #[pyo3(signature = (opposite_lanes, distance_backward=None, distance_forward=None, freespace=true))]
    fn new(
        opposite_lanes: bool,
        distance_backward: Option<&Bound<'_, PyAny>>,
        distance_forward: Option<&Bound<'_, PyAny>>,
        freespace: bool,
    ) -> PyResult<Self> {
        let backward = match distance_backward {
            Some(value) if !value.is_none() => Some(numeric_from_any(value)?),
            _ => Some(sg_engine::xosc::NumericValue::number(0.0)),
        };
        let forward = match distance_forward {
            Some(value) if !value.is_none() => Some(numeric_from_any(value)?),
            _ => Some(sg_engine::xosc::NumericValue::number(0.0)),
        };
        Ok(Self {
            inner: RelativeClearanceCondition::new(opposite_lanes, backward, forward, freespace),
        })
    }

    fn add_entity(&mut self, entity: String) {
        self.inner.add_entity(entity);
    }

    fn add_relative_lane_range(&mut self, from_lane: i32, to_lane: i32) {
        self.inner.add_relative_lane_range(from_lane, to_lane);
    }
}
entity_condition_class!(PyRelativeClearanceCondition, RelativeClearanceCondition);

#[pyclass(name = "AngleCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAngleCondition {
    inner: AngleCondition,
}

#[pymethods]
impl PyAngleCondition {
    #[new]
    #[pyo3(signature = (angle, angle_tolerance, angle_type, coordinate_system=None))]
    fn new(
        angle: &Bound<'_, PyAny>,
        angle_tolerance: &Bound<'_, PyAny>,
        angle_type: &Bound<'_, PyAny>,
        coordinate_system: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AngleCondition::new(
                numeric_from_any(angle)?,
                numeric_from_any(angle_tolerance)?,
                angle_type_from_any(angle_type)?,
                optional_enum(coordinate_system, coordinate_system_from_any)?,
            ),
        })
    }

    #[getter]
    fn angle(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.angle())
    }

    #[setter]
    fn set_angle(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_angle(numeric_from_any(value)?);
        Ok(())
    }

    #[getter]
    fn angle_type(&self) -> PyAngleType {
        PyAngleType {
            inner: self.inner.angle_type().clone(),
        }
    }

    #[setter]
    fn set_angle_type(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_angle_type(angle_type_from_any(value)?);
        Ok(())
    }

    #[getter]
    fn coordinate_system(&self) -> Option<PyCoordinateSystem> {
        self.inner
            .coordinate_system()
            .cloned()
            .map(|inner| PyCoordinateSystem { inner })
    }

    #[setter]
    fn set_coordinate_system(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.inner
            .set_coordinate_system(optional_enum(value, coordinate_system_from_any)?);
        Ok(())
    }
}
entity_condition_class!(PyAngleCondition, AngleCondition);

#[pyclass(name = "RelativeAngleCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeAngleCondition {
    inner: RelativeAngleCondition,
}

#[pymethods]
impl PyRelativeAngleCondition {
    #[new]
    #[pyo3(signature = (angle, angle_tolerance, angle_type, entity_ref, coordinate_system=None))]
    fn new(
        angle: &Bound<'_, PyAny>,
        angle_tolerance: &Bound<'_, PyAny>,
        angle_type: &Bound<'_, PyAny>,
        entity_ref: String,
        coordinate_system: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeAngleCondition::new(
                numeric_from_any(angle)?,
                numeric_from_any(angle_tolerance)?,
                angle_type_from_any(angle_type)?,
                entity_ref,
                optional_enum(coordinate_system, coordinate_system_from_any)?,
            ),
        })
    }

    #[getter]
    fn angle(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.angle())
    }
    #[setter]
    fn set_angle(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_angle(numeric_from_any(value)?);
        Ok(())
    }
    #[getter]
    fn angle_type(&self) -> PyAngleType {
        PyAngleType {
            inner: self.inner.angle_type().clone(),
        }
    }
    #[setter]
    fn set_angle_type(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_angle_type(angle_type_from_any(value)?);
        Ok(())
    }
    #[getter]
    fn coordinate_system(&self) -> Option<PyCoordinateSystem> {
        self.inner
            .coordinate_system()
            .cloned()
            .map(|inner| PyCoordinateSystem { inner })
    }
    #[setter]
    fn set_coordinate_system(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        self.inner
            .set_coordinate_system(optional_enum(value, coordinate_system_from_any)?);
        Ok(())
    }
    #[getter]
    fn entity_ref(&self) -> &str {
        self.inner.entity_ref()
    }
}
entity_condition_class!(PyRelativeAngleCondition, RelativeAngleCondition);

#[pyclass(name = "ParameterCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameterCondition {
    inner: ParameterCondition,
}

#[pymethods]
impl PyParameterCondition {
    #[new]
    fn new(parameter: String, value: &Bound<'_, PyAny>, rule: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: ParameterCondition::new(parameter, python_string(value)?, rule_from_any(rule)?),
        })
    }
}
value_condition_class!(PyParameterCondition, ParameterCondition);

#[pyclass(name = "VariableCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVariableCondition {
    inner: VariableCondition,
}

#[pymethods]
impl PyVariableCondition {
    #[new]
    fn new(variable: String, value: &Bound<'_, PyAny>, rule: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: VariableCondition::new(variable, python_string(value)?, rule_from_any(rule)?),
        })
    }
}
value_condition_class!(PyVariableCondition, VariableCondition);

#[pyclass(name = "TimeOfDayCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTimeOfDayCondition {
    inner: TimeOfDayCondition,
}

#[pymethods]
impl PyTimeOfDayCondition {
    #[new]
    fn new(
        rule: &Bound<'_, PyAny>,
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TimeOfDayCondition::new(
                rule_from_any(rule)?,
                year,
                month,
                day,
                hour,
                minute,
                second,
            ),
        })
    }
}
value_condition_class!(PyTimeOfDayCondition, TimeOfDayCondition);

#[pyclass(name = "SimulationTimeCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySimulationTimeCondition {
    inner: SimulationTimeCondition,
}

#[pymethods]
impl PySimulationTimeCondition {
    #[new]
    fn new(value: &Bound<'_, PyAny>, rule: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: SimulationTimeCondition::new(numeric_from_any(value)?, rule_from_any(rule)?),
        })
    }
}
value_condition_class!(PySimulationTimeCondition, SimulationTimeCondition);

#[pyclass(
    name = "StoryboardElementStateCondition",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyStoryboardElementStateCondition {
    inner: StoryboardElementStateCondition,
}

#[pymethods]
impl PyStoryboardElementStateCondition {
    #[new]
    fn new(
        element: &Bound<'_, PyAny>,
        reference: String,
        state: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: StoryboardElementStateCondition::new(
                storyboard_element_type_from_any(element)?,
                reference,
                storyboard_element_state_from_any(state)?,
            ),
        })
    }
}
value_condition_class!(
    PyStoryboardElementStateCondition,
    StoryboardElementStateCondition
);

#[pyclass(name = "UserDefinedValueCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUserDefinedValueCondition {
    inner: UserDefinedValueCondition,
}

#[pymethods]
impl PyUserDefinedValueCondition {
    #[new]
    fn new(name: String, value: &Bound<'_, PyAny>, rule: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: UserDefinedValueCondition::new(
                name,
                python_string(value)?,
                rule_from_any(rule)?,
            ),
        })
    }
}
value_condition_class!(PyUserDefinedValueCondition, UserDefinedValueCondition);

#[pyclass(name = "TrafficSignalCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalCondition {
    inner: TrafficSignalCondition,
}

#[pymethods]
impl PyTrafficSignalCondition {
    #[new]
    fn new(name: String, state: String) -> Self {
        Self {
            inner: TrafficSignalCondition::new(name, state),
        }
    }
}
value_condition_class!(PyTrafficSignalCondition, TrafficSignalCondition);

#[pyclass(
    name = "TrafficSignalControllerCondition",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalControllerCondition {
    inner: TrafficSignalControllerCondition,
}

#[pymethods]
impl PyTrafficSignalControllerCondition {
    #[new]
    fn new(trafficsignalref: String, phase: String) -> Self {
        Self {
            inner: TrafficSignalControllerCondition::new(trafficsignalref, phase),
        }
    }
}
value_condition_class!(
    PyTrafficSignalControllerCondition,
    TrafficSignalControllerCondition
);

pub(crate) fn entity_condition_from_any(value: &Bound<'_, PyAny>) -> PyResult<EntityCondition> {
    macro_rules! extract {
        ($py:ty, $variant:ident) => {
            if let Ok(value) = value.extract::<PyRef<'_, $py>>() {
                return Ok(EntityCondition::$variant(value.inner.clone()));
            }
        };
    }
    extract!(PyEndOfRoadCondition, EndOfRoad);
    extract!(PyCollisionCondition, Collision);
    extract!(PyOffroadCondition, Offroad);
    extract!(PyTimeHeadwayCondition, TimeHeadway);
    extract!(PyTimeToCollisionCondition, TimeToCollision);
    extract!(PyAccelerationCondition, Acceleration);
    extract!(PyStandStillCondition, StandStill);
    extract!(PySpeedCondition, Speed);
    extract!(PyRelativeSpeedCondition, RelativeSpeed);
    extract!(PyTraveledDistanceCondition, TraveledDistance);
    extract!(PyReachPositionCondition, ReachPosition);
    extract!(PyDistanceCondition, Distance);
    extract!(PyRelativeDistanceCondition, RelativeDistance);
    extract!(PyRelativeClearanceCondition, RelativeClearance);
    extract!(PyAngleCondition, Angle);
    extract!(PyRelativeAngleCondition, RelativeAngle);
    Err(PyTypeError::new_err(
        "entitycondition is not a valid EntityCondition",
    ))
}

pub(crate) fn entity_condition_to_py(
    py: Python<'_>,
    condition: EntityCondition,
) -> PyResult<Py<PyAny>> {
    match condition {
        EntityCondition::EndOfRoad(inner) => {
            Ok(Py::new(py, PyEndOfRoadCondition { inner })?.into_any())
        }
        EntityCondition::Collision(inner) => {
            Ok(Py::new(py, PyCollisionCondition { inner })?.into_any())
        }
        EntityCondition::Offroad(inner) => {
            Ok(Py::new(py, PyOffroadCondition { inner })?.into_any())
        }
        EntityCondition::TimeHeadway(inner) => {
            Ok(Py::new(py, PyTimeHeadwayCondition { inner })?.into_any())
        }
        EntityCondition::TimeToCollision(inner) => {
            Ok(Py::new(py, PyTimeToCollisionCondition { inner })?.into_any())
        }
        EntityCondition::Acceleration(inner) => {
            Ok(Py::new(py, PyAccelerationCondition { inner })?.into_any())
        }
        EntityCondition::StandStill(inner) => {
            Ok(Py::new(py, PyStandStillCondition { inner })?.into_any())
        }
        EntityCondition::Speed(inner) => Ok(Py::new(py, PySpeedCondition { inner })?.into_any()),
        EntityCondition::RelativeSpeed(inner) => {
            Ok(Py::new(py, PyRelativeSpeedCondition { inner })?.into_any())
        }
        EntityCondition::TraveledDistance(inner) => {
            Ok(Py::new(py, PyTraveledDistanceCondition { inner })?.into_any())
        }
        EntityCondition::ReachPosition(inner) => {
            Ok(Py::new(py, PyReachPositionCondition { inner })?.into_any())
        }
        EntityCondition::Distance(inner) => {
            Ok(Py::new(py, PyDistanceCondition { inner })?.into_any())
        }
        EntityCondition::RelativeDistance(inner) => {
            Ok(Py::new(py, PyRelativeDistanceCondition { inner })?.into_any())
        }
        EntityCondition::RelativeClearance(inner) => {
            Ok(Py::new(py, PyRelativeClearanceCondition { inner })?.into_any())
        }
        EntityCondition::Angle(inner) => Ok(Py::new(py, PyAngleCondition { inner })?.into_any()),
        EntityCondition::RelativeAngle(inner) => {
            Ok(Py::new(py, PyRelativeAngleCondition { inner })?.into_any())
        }
    }
}

pub(crate) fn value_condition_from_any(value: &Bound<'_, PyAny>) -> PyResult<ValueCondition> {
    macro_rules! extract {
        ($py:ty, $variant:ident) => {
            if let Ok(value) = value.extract::<PyRef<'_, $py>>() {
                return Ok(ValueCondition::$variant(value.inner.clone()));
            }
        };
    }
    extract!(PyParameterCondition, Parameter);
    extract!(PyVariableCondition, Variable);
    extract!(PyTimeOfDayCondition, TimeOfDay);
    extract!(PySimulationTimeCondition, SimulationTime);
    extract!(PyStoryboardElementStateCondition, StoryboardElementState);
    extract!(PyUserDefinedValueCondition, UserDefinedValue);
    extract!(PyTrafficSignalCondition, TrafficSignal);
    extract!(PyTrafficSignalControllerCondition, TrafficSignalController);
    Err(PyTypeError::new_err(
        "valuecondition is not a valid ValueCondition",
    ))
}

fn value_condition_to_py(py: Python<'_>, condition: ValueCondition) -> PyResult<Py<PyAny>> {
    match condition {
        ValueCondition::Parameter(inner) => {
            Ok(Py::new(py, PyParameterCondition { inner })?.into_any())
        }
        ValueCondition::Variable(inner) => {
            Ok(Py::new(py, PyVariableCondition { inner })?.into_any())
        }
        ValueCondition::TimeOfDay(inner) => {
            Ok(Py::new(py, PyTimeOfDayCondition { inner })?.into_any())
        }
        ValueCondition::SimulationTime(inner) => {
            Ok(Py::new(py, PySimulationTimeCondition { inner })?.into_any())
        }
        ValueCondition::StoryboardElementState(inner) => {
            Ok(Py::new(py, PyStoryboardElementStateCondition { inner })?.into_any())
        }
        ValueCondition::UserDefinedValue(inner) => {
            Ok(Py::new(py, PyUserDefinedValueCondition { inner })?.into_any())
        }
        ValueCondition::TrafficSignal(inner) => {
            Ok(Py::new(py, PyTrafficSignalCondition { inner })?.into_any())
        }
        ValueCondition::TrafficSignalController(inner) => {
            Ok(Py::new(py, PyTrafficSignalControllerCondition { inner })?.into_any())
        }
    }
}

#[pyclass(name = "TriggeringEntities", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTriggeringEntities {
    inner: TriggeringEntities,
}

#[pymethods]
impl PyTriggeringEntities {
    #[new]
    fn new(triggeringrule: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TriggeringEntities::new(triggering_entities_rule_from_any(triggeringrule)?),
        })
    }

    fn add_entity<'py>(slf: &Bound<'py, Self>, entity: String) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_entity(entity);
        Ok(slf.clone())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let (attributes, warnings) = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TriggeringEntities::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "EntityTrigger", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEntityTrigger {
    pub(crate) inner: EntityTrigger,
    used_by_parent: bool,
}

#[pymethods]
impl PyEntityTrigger {
    #[new]
    #[pyo3(signature = (name, delay, conditionedge, entitycondition, triggerentity, triggeringrule=None, triggeringpoint="start"))]
    fn new(
        name: String,
        delay: &Bound<'_, PyAny>,
        conditionedge: &Bound<'_, PyAny>,
        entitycondition: &Bound<'_, PyAny>,
        triggerentity: String,
        triggeringrule: Option<&Bound<'_, PyAny>>,
        triggeringpoint: &str,
    ) -> PyResult<Self> {
        let rule = match triggeringrule.filter(|value| !value.is_none()) {
            Some(value) => triggering_entities_rule_from_any(value)?,
            None => TriggeringEntitiesRule::any(),
        };
        Ok(Self {
            inner: EntityTrigger::with_entity(
                name,
                numeric_from_any(delay)?,
                condition_edge_from_any(conditionedge)?,
                entity_condition_from_any(entitycondition)?,
                rule,
                triggerentity,
                trigger_point_from_str(triggeringpoint)?,
            ),
            used_by_parent: false,
        })
    }

    fn add_triggering_entity<'py>(
        slf: &Bound<'py, Self>,
        triggerentity: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_triggering_entity(triggerentity);
        Ok(slf.clone())
    }

    #[pyo3(name = "_set_used_by_parent")]
    fn set_used_by_parent(&mut self) {
        self.used_by_parent = true;
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = if self.used_by_parent {
            self.inner
                .to_condition_xml_with_warnings(state::current_version())
        } else {
            self.inner.to_xml_with_warnings(state::current_version())
        }
        .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        EntityTrigger::parse_xml(&xml, state::current_version())
            .map(|inner| Self {
                inner,
                used_by_parent: false,
            })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.inner == other.inner;
        }
        let py = other.py();
        if let Ok(group) = other.extract::<PyRef<'_, PyConditionGroup>>() {
            return entity_matches_condition_group(py, &self.inner, &group);
        }
        if let Ok(trigger) = other.extract::<PyRef<'_, PyTrigger>>() {
            return entity_matches_trigger(py, &self.inner, &trigger);
        }
        false
    }
}

#[pyclass(name = "ValueTrigger", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyValueTrigger {
    pub(crate) inner: ValueTrigger,
    used_by_parent: bool,
}

#[pymethods]
impl PyValueTrigger {
    #[new]
    #[pyo3(signature = (name, delay, conditionedge, valuecondition, triggeringpoint="start"))]
    fn new(
        name: String,
        delay: &Bound<'_, PyAny>,
        conditionedge: &Bound<'_, PyAny>,
        valuecondition: &Bound<'_, PyAny>,
        triggeringpoint: &str,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ValueTrigger::new(
                name,
                numeric_from_any(delay)?,
                condition_edge_from_any(conditionedge)?,
                value_condition_from_any(valuecondition).map_err(|_| {
                    PyTypeError::new_err("entitycondition is not a valid EntityCondition")
                })?,
                trigger_point_from_str(triggeringpoint)?,
            ),
            used_by_parent: false,
        })
    }

    #[pyo3(name = "_set_used_by_parent")]
    fn set_used_by_parent(&mut self) {
        self.used_by_parent = true;
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = if self.used_by_parent {
            self.inner
                .to_condition_xml_with_warnings(state::current_version())
        } else {
            self.inner.to_xml_with_warnings(state::current_version())
        }
        .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ValueTrigger::parse_xml(&xml, state::current_version())
            .map(|inner| Self {
                inner,
                used_by_parent: false,
            })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return self.inner == other.inner;
        }
        let py = other.py();
        if let Ok(group) = other.extract::<PyRef<'_, PyConditionGroup>>() {
            return value_matches_condition_group(py, &self.inner, &group);
        }
        if let Ok(trigger) = other.extract::<PyRef<'_, PyTrigger>>() {
            return value_matches_trigger(py, &self.inner, &trigger);
        }
        false
    }
}

fn core_condition_from_py(py: Python<'_>, condition: &Py<PyAny>) -> PyResult<TriggerCondition> {
    let condition = condition.bind(py);
    if let Ok(trigger) = condition.extract::<PyRef<'_, PyEntityTrigger>>() {
        return Ok(TriggerCondition::Entity(trigger.inner.clone()));
    }
    if let Ok(trigger) = condition.extract::<PyRef<'_, PyValueTrigger>>() {
        return Ok(TriggerCondition::Value(trigger.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "condition input not of type EntityTrigger or ValueTrigger",
    ))
}

fn core_group_from_py(
    py: Python<'_>,
    group: &Bound<'_, PyConditionGroup>,
) -> PyResult<ConditionGroup> {
    core_group_from_ref(py, &group.borrow())
}

fn core_group_from_ref(py: Python<'_>, group: &PyConditionGroup) -> PyResult<ConditionGroup> {
    let mut core = ConditionGroup::new(group.triggering_point);
    for condition in &group.conditions {
        core.add_condition(core_condition_from_py(py, condition)?);
    }
    Ok(core)
}

fn condition_to_py(py: Python<'_>, condition: TriggerCondition) -> PyResult<Py<PyAny>> {
    match condition {
        TriggerCondition::Entity(inner) => Ok(Py::new(
            py,
            PyEntityTrigger {
                inner,
                used_by_parent: true,
            },
        )?
        .into_any()),
        TriggerCondition::Value(inner) => Ok(Py::new(
            py,
            PyValueTrigger {
                inner,
                used_by_parent: true,
            },
        )?
        .into_any()),
    }
}

fn condition_group_to_py(
    py: Python<'_>,
    group: ConditionGroup,
    used_by_parent: bool,
) -> PyResult<Py<PyConditionGroup>> {
    let point = group.triggering_point();
    let conditions = group
        .conditions()
        .iter()
        .cloned()
        .map(|condition| condition_to_py(py, condition))
        .collect::<PyResult<Vec<_>>>()?;
    Py::new(
        py,
        PyConditionGroup {
            triggering_point: point,
            conditions,
            used_by_parent,
        },
    )
}

fn core_trigger_from_py(py: Python<'_>, trigger: &Bound<'_, PyTrigger>) -> PyResult<Trigger> {
    core_trigger_from_ref(py, &trigger.borrow())
}

fn core_trigger_from_ref(py: Python<'_>, trigger: &PyTrigger) -> PyResult<Trigger> {
    let mut core = Trigger::new(trigger.triggering_point);
    for group in &trigger.condition_groups {
        let group = group.bind(py);
        core.add_conditiongroup(core_group_from_py(py, group)?);
    }
    Ok(core)
}

pub(crate) fn trigger_from_any(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Trigger> {
    if let Ok(trigger) = value.extract::<PyRef<'_, PyTrigger>>() {
        return core_trigger_from_ref(py, &trigger);
    }
    if let Ok(group) = value.extract::<PyRef<'_, PyConditionGroup>>() {
        let mut trigger = Trigger::new(group.triggering_point);
        trigger.add_conditiongroup(core_group_from_ref(py, &group)?);
        return Ok(trigger);
    }
    if let Ok(condition) = value.extract::<PyRef<'_, PyEntityTrigger>>() {
        let mut trigger = Trigger::new(condition.inner.triggering_point());
        let mut group = ConditionGroup::new(condition.inner.triggering_point());
        group.add_condition(TriggerCondition::Entity(condition.inner.clone()));
        trigger.add_conditiongroup(group);
        return Ok(trigger);
    }
    if let Ok(condition) = value.extract::<PyRef<'_, PyValueTrigger>>() {
        let mut trigger = Trigger::new(condition.inner.triggering_point());
        let mut group = ConditionGroup::new(condition.inner.triggering_point());
        group.add_condition(TriggerCondition::Value(condition.inner.clone()));
        trigger.add_conditiongroup(group);
        return Ok(trigger);
    }
    Err(PyTypeError::new_err("trigger input is not a valid trigger"))
}

fn trigger_to_py(py: Python<'_>, trigger: Trigger) -> PyResult<PyTrigger> {
    let point = trigger.triggering_point();
    let groups = trigger
        .condition_groups()
        .iter()
        .cloned()
        .map(|group| condition_group_to_py(py, group, true))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyTrigger {
        triggering_point: point,
        condition_groups: groups,
    })
}

pub(crate) fn trigger_to_py_any(py: Python<'_>, trigger: Trigger) -> PyResult<Py<PyAny>> {
    Ok(Py::new(py, trigger_to_py(py, trigger)?)?.into_any())
}

#[pyclass(name = "ConditionGroup", module = "scenariogeneration.xosc")]
pub(crate) struct PyConditionGroup {
    triggering_point: TriggeringPoint,
    conditions: Vec<Py<PyAny>>,
    used_by_parent: bool,
}

#[pymethods]
impl PyConditionGroup {
    #[new]
    #[pyo3(signature = (triggeringpoint="start"))]
    fn new(triggeringpoint: &str) -> PyResult<Self> {
        Ok(Self {
            triggering_point: trigger_point_from_str(triggeringpoint)?,
            conditions: Vec::new(),
            used_by_parent: false,
        })
    }

    fn add_condition<'py>(
        slf: &Bound<'py, Self>,
        condition: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        if let Ok(mut trigger) = condition.extract::<PyRefMut<'_, PyEntityTrigger>>() {
            trigger.used_by_parent = true;
        } else if let Ok(mut trigger) = condition.extract::<PyRefMut<'_, PyValueTrigger>>() {
            trigger.used_by_parent = true;
        } else {
            return Err(PyTypeError::new_err(
                "condition input not of type EntityTrigger or ValueTrigger",
            ));
        }
        slf.borrow_mut().conditions.push(condition.clone().unbind());
        Ok(slf.clone())
    }

    #[pyo3(name = "_set_used_by_parent")]
    fn set_used_by_parent(&mut self) {
        self.used_by_parent = true;
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let bound = Py::new(
            py,
            PyConditionGroup {
                triggering_point: self.triggering_point,
                conditions: self
                    .conditions
                    .iter()
                    .map(|condition| condition.clone_ref(py))
                    .collect(),
                used_by_parent: self.used_by_parent,
            },
        )?;
        let core = core_group_from_py(py, bound.bind(py))?;
        let (xml, warnings) = if self.used_by_parent {
            core.to_group_xml_with_warnings(state::current_version())
        } else {
            core.to_xml_with_warnings(state::current_version())
        }
        .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyConditionGroup>> {
        let xml = element_to_xml(element)?;
        let core =
            ConditionGroup::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?;
        condition_group_to_py(py, core, false)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let py = other.py();
        let Ok(bound) = Py::new(
            py,
            PyConditionGroup {
                triggering_point: self.triggering_point,
                conditions: self
                    .conditions
                    .iter()
                    .map(|condition| condition.clone_ref(py))
                    .collect(),
                used_by_parent: self.used_by_parent,
            },
        ) else {
            return false;
        };
        let Ok(core) = core_group_from_py(py, bound.bind(py)) else {
            return false;
        };
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            let mut other_core = ConditionGroup::new(other.triggering_point);
            for condition in &other.conditions {
                if let Ok(condition) = core_condition_from_py(py, condition) {
                    other_core.add_condition(condition);
                } else {
                    return false;
                }
            }
            return core == other_core;
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyEntityTrigger>>() {
            return entity_matches_condition_group_from_core(&other.inner, &core);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyValueTrigger>>() {
            return value_matches_condition_group_from_core(&other.inner, &core);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyTrigger>>() {
            let Ok(other_core) = core_trigger_from_ref(py, &other) else {
                return false;
            };
            return other_core.condition_groups().len() == 1
                && core == other_core.condition_groups()[0];
        }
        false
    }

    #[getter]
    fn conditions(&self, py: Python<'_>) -> Vec<Py<PyAny>> {
        self.conditions
            .iter()
            .map(|condition| condition.clone_ref(py))
            .collect()
    }

    fn __deepcopy__(&self, py: Python<'_>, _memo: &Bound<'_, PyAny>) -> PyResult<Py<Self>> {
        let core = core_group_from_ref(py, self)?;
        condition_group_to_py(py, core, self.used_by_parent)
    }
}

#[pyclass(name = "Trigger", module = "scenariogeneration.xosc")]
pub(crate) struct PyTrigger {
    triggering_point: TriggeringPoint,
    condition_groups: Vec<Py<PyConditionGroup>>,
}

#[pymethods]
impl PyTrigger {
    #[new]
    #[pyo3(signature = (triggeringpoint="start"))]
    fn new(triggeringpoint: &str) -> PyResult<Self> {
        Ok(Self {
            triggering_point: trigger_point_from_str(triggeringpoint)?,
            condition_groups: Vec::new(),
        })
    }

    fn add_conditiongroup<'py>(
        slf: &Bound<'py, Self>,
        conditiongroup: &Bound<'py, PyConditionGroup>,
    ) -> PyResult<Bound<'py, Self>> {
        let point = slf.borrow().triggering_point;
        conditiongroup.borrow_mut().triggering_point = point;
        conditiongroup.borrow_mut().used_by_parent = true;
        slf.borrow_mut()
            .condition_groups
            .push(conditiongroup.clone().unbind());
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let bound = Py::new(
            py,
            PyTrigger {
                triggering_point: self.triggering_point,
                condition_groups: self
                    .condition_groups
                    .iter()
                    .map(|group| group.clone_ref(py))
                    .collect(),
            },
        )?;
        let core = core_trigger_from_py(py, bound.bind(py))?;
        let (xml, warnings) = core
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyTrigger>> {
        let xml = element_to_xml(element)?;
        let core = Trigger::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?;
        Py::new(py, trigger_to_py(py, core)?)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let py = other.py();
        let Ok(bound) = Py::new(
            py,
            PyTrigger {
                triggering_point: self.triggering_point,
                condition_groups: self
                    .condition_groups
                    .iter()
                    .map(|group| group.clone_ref(py))
                    .collect(),
            },
        ) else {
            return false;
        };
        let Ok(core) = core_trigger_from_py(py, bound.bind(py)) else {
            return false;
        };
        if let Ok(other) = other.extract::<PyRef<'_, Self>>() {
            return core_trigger_from_ref(py, &other)
                .map(|other| core == other)
                .unwrap_or(false);
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyConditionGroup>>() {
            let Ok(other_core) = core_group_from_ref(py, &other) else {
                return false;
            };
            return core.condition_groups().len() == 1 && core.condition_groups()[0] == other_core;
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyEntityTrigger>>() {
            return core.triggering_point() == other.inner.triggering_point()
                && core.condition_groups().len() == 1
                && core.condition_groups()[0].conditions().len() == 1
                && core.condition_groups()[0].conditions()[0]
                    == TriggerCondition::Entity(other.inner.clone());
        }
        if let Ok(other) = other.extract::<PyRef<'_, PyValueTrigger>>() {
            return core.triggering_point() == other.inner.triggering_point()
                && core.condition_groups().len() == 1
                && core.condition_groups()[0].conditions().len() == 1
                && core.condition_groups()[0].conditions()[0]
                    == TriggerCondition::Value(other.inner.clone());
        }
        false
    }

    #[getter]
    fn conditiongroups(&self, py: Python<'_>) -> Vec<Py<PyConditionGroup>> {
        self.condition_groups
            .iter()
            .map(|group| group.clone_ref(py))
            .collect()
    }
}

#[pyclass(name = "EmptyTrigger", module = "scenariogeneration.xosc")]
pub(crate) struct PyEmptyTrigger {
    trigger: PyTrigger,
}

#[pymethods]
impl PyEmptyTrigger {
    #[new]
    #[pyo3(signature = (triggeringpoint="start"))]
    fn new(triggeringpoint: &str) -> PyResult<Self> {
        Ok(Self {
            trigger: PyTrigger::new(triggeringpoint)?,
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        py.import("warnings")?.call_method1(
            "warn",
            ("The EmptyTrigger class will be deprecated soon, please use Trigger instead",),
        )?;
        let core = Trigger::new(self.trigger.triggering_point);
        let xml = core
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }
}

fn group_condition(group: &ConditionGroup) -> Option<&TriggerCondition> {
    if group.conditions().len() == 1 {
        group.conditions().first()
    } else {
        None
    }
}

fn entity_matches_condition_group_from_core(
    entity: &EntityTrigger,
    group: &ConditionGroup,
) -> bool {
    entity.triggering_point() == group.triggering_point()
        && matches!(
            group_condition(group),
            Some(TriggerCondition::Entity(condition)) if condition == entity
        )
}

fn value_matches_condition_group_from_core(value: &ValueTrigger, group: &ConditionGroup) -> bool {
    value.triggering_point() == group.triggering_point()
        && matches!(
            group_condition(group),
            Some(TriggerCondition::Value(condition)) if condition == value
        )
}

fn entity_matches_condition_group(
    py: Python<'_>,
    entity: &EntityTrigger,
    group: &PyConditionGroup,
) -> bool {
    let bound = Py::new(
        py,
        PyConditionGroup {
            triggering_point: group.triggering_point,
            conditions: group
                .conditions
                .iter()
                .map(|condition| condition.clone_ref(py))
                .collect(),
            used_by_parent: group.used_by_parent,
        },
    )
    .ok();
    bound
        .and_then(|bound| core_group_from_py(py, bound.bind(py)).ok())
        .map(|group| entity_matches_condition_group_from_core(entity, &group))
        .unwrap_or(false)
}

fn value_matches_condition_group(
    py: Python<'_>,
    value: &ValueTrigger,
    group: &PyConditionGroup,
) -> bool {
    let bound = Py::new(
        py,
        PyConditionGroup {
            triggering_point: group.triggering_point,
            conditions: group
                .conditions
                .iter()
                .map(|condition| condition.clone_ref(py))
                .collect(),
            used_by_parent: group.used_by_parent,
        },
    )
    .ok();
    bound
        .and_then(|bound| core_group_from_py(py, bound.bind(py)).ok())
        .map(|group| value_matches_condition_group_from_core(value, &group))
        .unwrap_or(false)
}

fn entity_matches_trigger(py: Python<'_>, entity: &EntityTrigger, trigger: &PyTrigger) -> bool {
    let bound = Py::new(
        py,
        PyTrigger {
            triggering_point: trigger.triggering_point,
            condition_groups: trigger
                .condition_groups
                .iter()
                .map(|group| group.clone_ref(py))
                .collect(),
        },
    )
    .ok();
    bound
        .and_then(|bound| core_trigger_from_py(py, bound.bind(py)).ok())
        .map(|trigger| {
            entity.triggering_point() == trigger.triggering_point()
                && trigger.condition_groups().len() == 1
                && matches!(
                    group_condition(&trigger.condition_groups()[0]),
                    Some(TriggerCondition::Entity(condition)) if condition == entity
                )
        })
        .unwrap_or(false)
}

fn value_matches_trigger(py: Python<'_>, value: &ValueTrigger, trigger: &PyTrigger) -> bool {
    let bound = Py::new(
        py,
        PyTrigger {
            triggering_point: trigger.triggering_point,
            condition_groups: trigger
                .condition_groups
                .iter()
                .map(|group| group.clone_ref(py))
                .collect(),
        },
    )
    .ok();
    bound
        .and_then(|bound| core_trigger_from_py(py, bound.bind(py)).ok())
        .map(|trigger| {
            value.triggering_point() == trigger.triggering_point()
                && trigger.condition_groups().len() == 1
                && matches!(
                    group_condition(&trigger.condition_groups()[0]),
                    Some(TriggerCondition::Value(condition)) if condition == value
                )
        })
        .unwrap_or(false)
}

#[pyclass(
    name = "_EntityConditionFactory",
    module = "scenariogeneration.xosc.triggers"
)]
struct PyEntityConditionFactory;

#[pymethods]
impl PyEntityConditionFactory {
    #[staticmethod]
    fn parse_entity_condition(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        entity_condition_to_py(
            py,
            EntityCondition::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?,
        )
    }
}

#[pyclass(
    name = "_ValueConditionFactory",
    module = "scenariogeneration.xosc.triggers"
)]
struct PyValueConditionFactory;

#[pymethods]
impl PyValueConditionFactory {
    #[staticmethod]
    fn parse_value_condition(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        value_condition_to_py(
            py,
            ValueCondition::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?,
        )
    }
}

#[pyclass(
    name = "_ConditionFactory",
    module = "scenariogeneration.xosc.triggers"
)]
struct PyConditionFactory;

#[pymethods]
impl PyConditionFactory {
    #[staticmethod]
    fn parse_condition(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        let is_entity = xml.contains("ByEntityCondition");
        if is_entity {
            let inner = EntityTrigger::parse_xml(&xml, state::current_version())
                .map_err(map_engine_error)?;
            Ok(Py::new(
                py,
                PyEntityTrigger {
                    inner,
                    used_by_parent: false,
                },
            )?
            .into_any())
        } else {
            let inner = ValueTrigger::parse_xml(&xml, state::current_version())
                .map_err(map_engine_error)?;
            Ok(Py::new(
                py,
                PyValueTrigger {
                    inner,
                    used_by_parent: false,
                },
            )?
            .into_any())
        }
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyConditionEdge>()?;
    module.add_class::<PyTriggeringEntitiesRule>()?;
    module.add_class::<PyRelativeDistanceType>()?;
    module.add_class::<PyRoutingAlgorithm>()?;
    module.add_class::<PyDirectionalDimension>()?;
    module.add_class::<PyAngleType>()?;
    module.add_class::<PyStoryboardElementType>()?;
    module.add_class::<PyStoryboardElementState>()?;
    module.add_class::<PyPriority>()?;
    module.add_class::<PyCoordinateSystem>()?;
    module.add_class::<PyTriggeringEntities>()?;
    module.add_class::<PyEntityTrigger>()?;
    module.add_class::<PyValueTrigger>()?;
    module.add_class::<PyConditionGroup>()?;
    module.add_class::<PyTrigger>()?;
    module.add_class::<PyEmptyTrigger>()?;
    module.add_class::<PyEndOfRoadCondition>()?;
    module.add_class::<PyCollisionCondition>()?;
    module.add_class::<PyOffroadCondition>()?;
    module.add_class::<PyTimeHeadwayCondition>()?;
    module.add_class::<PyTimeToCollisionCondition>()?;
    module.add_class::<PyAccelerationCondition>()?;
    module.add_class::<PyStandStillCondition>()?;
    module.add_class::<PySpeedCondition>()?;
    module.add_class::<PyRelativeSpeedCondition>()?;
    module.add_class::<PyTraveledDistanceCondition>()?;
    module.add_class::<PyReachPositionCondition>()?;
    module.add_class::<PyDistanceCondition>()?;
    module.add_class::<PyRelativeDistanceCondition>()?;
    module.add_class::<PyRelativeClearanceCondition>()?;
    module.add_class::<PyParameterCondition>()?;
    module.add_class::<PyVariableCondition>()?;
    module.add_class::<PyTimeOfDayCondition>()?;
    module.add_class::<PySimulationTimeCondition>()?;
    module.add_class::<PyStoryboardElementStateCondition>()?;
    module.add_class::<PyUserDefinedValueCondition>()?;
    module.add_class::<PyTrafficSignalCondition>()?;
    module.add_class::<PyTrafficSignalControllerCondition>()?;
    module.add_class::<PyAngleCondition>()?;
    module.add_class::<PyRelativeAngleCondition>()?;
    Ok(())
}

pub(crate) fn register_triggers(module: &Bound<'_, PyModule>) -> PyResult<()> {
    register(module)?;
    module.add_class::<PyEntityConditionFactory>()?;
    module.add_class::<PyValueConditionFactory>()?;
    module.add_class::<PyConditionFactory>()?;
    Ok(())
}

macro_rules! py_version_methods {
    ($($py:ty),+ $(,)?) => {
        $(
            #[pymethods]
            impl $py {
                #[pyo3(name = "setVersion", signature = (major=1, minor=4))]
                fn set_version(&self, major: i32, minor: i32) {
                    state::set_version(major, minor);
                }

                #[pyo3(name = "isVersion", signature = (major=1, minor=4))]
                fn is_version(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    version.major() == major && version.minor() == minor
                }

                #[pyo3(name = "isVersionEqLess", signature = (major=1, minor=4))]
                fn is_version_eq_less(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    major >= version.major() && minor >= version.minor()
                }

                #[pyo3(name = "isVersionEqLarger", signature = (major=1, minor=4))]
                fn is_version_eq_larger(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    major <= version.major() && minor <= version.minor()
                }
            }
        )+
    };
}

py_version_methods!(
    PyConditionEdge,
    PyTriggeringEntitiesRule,
    PyRelativeDistanceType,
    PyRoutingAlgorithm,
    PyDirectionalDimension,
    PyAngleType,
    PyStoryboardElementType,
    PyStoryboardElementState,
    PyPriority,
    PyCoordinateSystem,
    PyTriggeringEntities,
    PyEntityTrigger,
    PyValueTrigger,
    PyConditionGroup,
    PyTrigger,
    PyEmptyTrigger,
    PyEndOfRoadCondition,
    PyCollisionCondition,
    PyOffroadCondition,
    PyTimeHeadwayCondition,
    PyTimeToCollisionCondition,
    PyAccelerationCondition,
    PyStandStillCondition,
    PySpeedCondition,
    PyRelativeSpeedCondition,
    PyTraveledDistanceCondition,
    PyReachPositionCondition,
    PyDistanceCondition,
    PyRelativeDistanceCondition,
    PyRelativeClearanceCondition,
    PyParameterCondition,
    PyVariableCondition,
    PyTimeOfDayCondition,
    PySimulationTimeCondition,
    PyStoryboardElementStateCondition,
    PyUserDefinedValueCondition,
    PyTrafficSignalCondition,
    PyTrafficSignalControllerCondition,
    PyAngleCondition,
    PyRelativeAngleCondition,
);
