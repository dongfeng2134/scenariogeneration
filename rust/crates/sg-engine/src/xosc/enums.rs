use std::fmt;

use crate::error::Error;

use super::diagnostics::Warning;
use super::version::OpenScenarioVersion;
use super::versioned_enum::VersionedEnum;

const PARAMETER_TYPE_NAMES: &[&str] = &[
    "integer",
    "int",
    "double",
    "string",
    "unsignedInt",
    "unsignedShort",
    "boolean",
    "dateTime",
];

/// Version-aware OpenSCENARIO `ParameterType`.
#[derive(Debug, Clone)]
pub struct ParameterType(VersionedEnum);

impl ParameterType {
    pub fn integer() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "integer",
            0,
            1,
            Some("int"),
        ))
    }

    pub fn int() -> Self {
        Self(VersionedEnum::defined("ParameterType", "int", 2, 4, None))
    }

    pub fn double() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "double",
            0,
            4,
            None,
        ))
    }

    pub fn string() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "string",
            0,
            4,
            None,
        ))
    }

    pub fn unsigned_int() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "unsignedInt",
            0,
            4,
            None,
        ))
    }

    pub fn unsigned_short() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "unsignedShort",
            0,
            4,
            None,
        ))
    }

    pub fn boolean() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "boolean",
            0,
            4,
            None,
        ))
    }

    pub fn date_time() -> Self {
        Self(VersionedEnum::defined(
            "ParameterType",
            "dateTime",
            0,
            4,
            None,
        ))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("ParameterType", value, PARAMETER_TYPE_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "integer" => Ok(Self::integer()),
            "int" => Ok(Self::int()),
            "double" => Ok(Self::double()),
            "string" => Ok(Self::string()),
            "unsignedInt" => Ok(Self::unsigned_int()),
            "unsignedShort" => Ok(Self::unsigned_short()),
            "boolean" => Ok(Self::boolean()),
            "dateTime" => Ok(Self::date_time()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("ParameterType", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for ParameterType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ParameterType {}

impl fmt::Display for ParameterType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const RULE_NAMES: &[&str] = &[
    "greaterThan",
    "lessThan",
    "equalTo",
    "greaterOrEqual",
    "lessOrEqual",
    "notEqualTo",
];

/// Version-aware OpenSCENARIO constraint rule.
#[derive(Debug, Clone)]
pub struct Rule(VersionedEnum);

impl Rule {
    pub fn greater_than() -> Self {
        Self(VersionedEnum::defined("Rule", "greaterThan", 0, 4, None))
    }

    pub fn less_than() -> Self {
        Self(VersionedEnum::defined("Rule", "lessThan", 0, 4, None))
    }

    pub fn equal_to() -> Self {
        Self(VersionedEnum::defined("Rule", "equalTo", 0, 4, None))
    }

    pub fn greater_or_equal() -> Self {
        Self(VersionedEnum::defined("Rule", "greaterOrEqual", 1, 4, None))
    }

    pub fn less_or_equal() -> Self {
        Self(VersionedEnum::defined("Rule", "lessOrEqual", 1, 4, None))
    }

    pub fn not_equal_to() -> Self {
        Self(VersionedEnum::defined("Rule", "notEqualTo", 1, 4, None))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("Rule", value, RULE_NAMES).map(Self)
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for Rule {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Rule {}

impl fmt::Display for Rule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const OBJECT_TYPE_NAMES: &[&str] = &["pedestrian", "vehicle", "miscellaneous", "external"];

/// Version-aware selection of entity types.
#[derive(Debug, Clone)]
pub struct ObjectType(VersionedEnum);

impl ObjectType {
    pub fn pedestrian() -> Self {
        Self(VersionedEnum::defined(
            "ObjectType",
            "pedestrian",
            0,
            4,
            None,
        ))
    }

    pub fn vehicle() -> Self {
        Self(VersionedEnum::defined("ObjectType", "vehicle", 0, 4, None))
    }

    pub fn miscellaneous() -> Self {
        Self(VersionedEnum::defined(
            "ObjectType",
            "miscellaneous",
            0,
            4,
            None,
        ))
    }

    pub fn external() -> Self {
        Self(VersionedEnum::defined("ObjectType", "external", 1, 4, None))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("ObjectType", value, OBJECT_TYPE_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "pedestrian" => Ok(Self::pedestrian()),
            "vehicle" => Ok(Self::vehicle()),
            "miscellaneous" => Ok(Self::miscellaneous()),
            "external" => Ok(Self::external()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("ObjectType", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for ObjectType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ObjectType {}

impl fmt::Display for ObjectType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const PEDESTRIAN_CATEGORY_NAMES: &[&str] = &["pedestrian", "wheelchair", "animal"];

/// Version-aware OpenSCENARIO pedestrian category.
#[derive(Debug, Clone)]
pub struct PedestrianCategory(VersionedEnum);

impl PedestrianCategory {
    pub fn pedestrian() -> Self {
        Self(VersionedEnum::defined(
            "PedestrianCategory",
            "pedestrian",
            0,
            4,
            None,
        ))
    }

    pub fn wheelchair() -> Self {
        Self(VersionedEnum::defined(
            "PedestrianCategory",
            "wheelchair",
            0,
            4,
            None,
        ))
    }

    pub fn animal() -> Self {
        Self(VersionedEnum::defined(
            "PedestrianCategory",
            "animal",
            0,
            4,
            None,
        ))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("PedestrianCategory", value, PEDESTRIAN_CATEGORY_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "pedestrian" => Ok(Self::pedestrian()),
            "wheelchair" => Ok(Self::wheelchair()),
            "animal" => Ok(Self::animal()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("PedestrianCategory", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for PedestrianCategory {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for PedestrianCategory {}

impl fmt::Display for PedestrianCategory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const VEHICLE_CATEGORY_NAMES: &[&str] = &[
    "car",
    "van",
    "truck",
    "trailer",
    "semitrailer",
    "bus",
    "motorbike",
    "bicycle",
    "train",
    "tram",
];

/// Version-aware OpenSCENARIO vehicle category.
#[derive(Debug, Clone)]
pub struct VehicleCategory(VersionedEnum);

impl VehicleCategory {
    fn defined(name: &'static str) -> Self {
        Self(VersionedEnum::defined("VehicleCategory", name, 0, 4, None))
    }

    pub fn car() -> Self {
        Self::defined("car")
    }
    pub fn van() -> Self {
        Self::defined("van")
    }
    pub fn truck() -> Self {
        Self::defined("truck")
    }
    pub fn trailer() -> Self {
        Self::defined("trailer")
    }
    pub fn semitrailer() -> Self {
        Self::defined("semitrailer")
    }
    pub fn bus() -> Self {
        Self::defined("bus")
    }
    pub fn motorbike() -> Self {
        Self::defined("motorbike")
    }
    pub fn bicycle() -> Self {
        Self::defined("bicycle")
    }
    pub fn train() -> Self {
        Self::defined("train")
    }
    pub fn tram() -> Self {
        Self::defined("tram")
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("VehicleCategory", value, VEHICLE_CATEGORY_NAMES).map(Self)
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for VehicleCategory {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for VehicleCategory {}

impl fmt::Display for VehicleCategory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const MISC_OBJECT_CATEGORY_NAMES: &[&str] = &[
    "none",
    "obstacle",
    "pole",
    "tree",
    "vegetation",
    "barrier",
    "building",
    "parkingSpace",
    "patch",
    "railing",
    "grafficIsland",
    "crosswalk",
    "streetLamp",
    "gantry",
    "soundBarrier",
    "wind",
    "roadMark",
];

/// Version-aware OpenSCENARIO miscellaneous-object category.
#[derive(Debug, Clone)]
pub struct MiscObjectCategory(VersionedEnum);

impl MiscObjectCategory {
    fn defined(name: &'static str) -> Self {
        Self(VersionedEnum::defined(
            "MiscObjectCategory",
            name,
            0,
            4,
            None,
        ))
    }

    pub fn none() -> Self {
        Self::defined("none")
    }
    pub fn obstacle() -> Self {
        Self::defined("obstacle")
    }
    pub fn pole() -> Self {
        Self::defined("pole")
    }
    pub fn tree() -> Self {
        Self::defined("tree")
    }
    pub fn vegetation() -> Self {
        Self::defined("vegetation")
    }
    pub fn barrier() -> Self {
        Self::defined("barrier")
    }
    pub fn building() -> Self {
        Self::defined("building")
    }
    pub fn parking_space() -> Self {
        Self::defined("parkingSpace")
    }
    pub fn patch() -> Self {
        Self::defined("patch")
    }
    pub fn railing() -> Self {
        Self::defined("railing")
    }
    pub fn graffic_island() -> Self {
        Self::defined("grafficIsland")
    }
    pub fn crosswalk() -> Self {
        Self::defined("crosswalk")
    }
    pub fn street_lamp() -> Self {
        Self::defined("streetLamp")
    }
    pub fn gantry() -> Self {
        Self::defined("gantry")
    }
    pub fn sound_barrier() -> Self {
        Self::defined("soundBarrier")
    }
    pub fn wind() -> Self {
        Self(VersionedEnum::defined(
            "MiscObjectCategory",
            "wind",
            0,
            0,
            None,
        ))
    }
    pub fn road_mark() -> Self {
        Self::defined("roadMark")
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("MiscObjectCategory", value, MISC_OBJECT_CATEGORY_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "none" => Ok(Self::none()),
            "obstacle" => Ok(Self::obstacle()),
            "pole" => Ok(Self::pole()),
            "tree" => Ok(Self::tree()),
            "vegetation" => Ok(Self::vegetation()),
            "barrier" => Ok(Self::barrier()),
            "building" => Ok(Self::building()),
            "parkingSpace" => Ok(Self::parking_space()),
            "patch" => Ok(Self::patch()),
            "railing" => Ok(Self::railing()),
            "grafficIsland" => Ok(Self::graffic_island()),
            "crosswalk" => Ok(Self::crosswalk()),
            "streetLamp" => Ok(Self::street_lamp()),
            "gantry" => Ok(Self::gantry()),
            "soundBarrier" => Ok(Self::sound_barrier()),
            "wind" => Ok(Self::wind()),
            "roadMark" => Ok(Self::road_mark()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("MiscObjectCategory", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for MiscObjectCategory {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for MiscObjectCategory {}

impl fmt::Display for MiscObjectCategory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const ROLE_NAMES: &[&str] = &[
    "none",
    "ambulance",
    "civil",
    "fire",
    "military",
    "police",
    "publicTransport",
    "roadAssistance",
];

/// Entity role introduced in OpenSCENARIO 1.2.
#[derive(Debug, Clone)]
pub struct Role(VersionedEnum);

impl Role {
    fn defined(name: &'static str) -> Self {
        Self(VersionedEnum::defined("Role", name, 2, 4, None))
    }

    pub fn none() -> Self {
        Self::defined("none")
    }
    pub fn ambulance() -> Self {
        Self::defined("ambulance")
    }
    pub fn civil() -> Self {
        Self::defined("civil")
    }
    pub fn fire() -> Self {
        Self::defined("fire")
    }
    pub fn military() -> Self {
        Self::defined("military")
    }
    pub fn police() -> Self {
        Self::defined("police")
    }
    pub fn public_transport() -> Self {
        Self::defined("publicTransport")
    }
    pub fn road_assistance() -> Self {
        Self::defined("roadAssistance")
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("Role", value, ROLE_NAMES).map(Self)
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for Role {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Role {}

impl fmt::Display for Role {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

const CONTROLLER_TYPE_NAMES: &[&str] = &[
    "lateral",
    "longitudinal",
    "lighting",
    "animation",
    "movement",
    "appearance",
    "all",
];

/// Controller assignment type introduced in OpenSCENARIO 1.2.
#[derive(Debug, Clone)]
pub struct ControllerType(VersionedEnum);

impl ControllerType {
    fn defined(name: &'static str) -> Self {
        Self(VersionedEnum::defined("ControllerType", name, 2, 4, None))
    }

    pub fn lateral() -> Self {
        Self::defined("lateral")
    }
    pub fn longitudinal() -> Self {
        Self::defined("longitudinal")
    }
    pub fn lighting() -> Self {
        Self::defined("lighting")
    }
    pub fn animation() -> Self {
        Self::defined("animation")
    }
    pub fn movement() -> Self {
        Self::defined("movement")
    }
    pub fn appearance() -> Self {
        Self::defined("appearance")
    }
    pub fn all() -> Self {
        Self::defined("all")
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("ControllerType", value, CONTROLLER_TYPE_NAMES).map(Self)
    }

    pub fn from_semantic_name(value: &str) -> Result<Self, Error> {
        match value {
            "lateral" => Ok(Self::lateral()),
            "longitudinal" => Ok(Self::longitudinal()),
            "lighting" => Ok(Self::lighting()),
            "animation" => Ok(Self::animation()),
            "movement" => Ok(Self::movement()),
            "appearance" => Ok(Self::appearance()),
            "all" => Ok(Self::all()),
            value if value.starts_with('$') => Self::parse(value),
            value => Err(Error::invalid_enum("ControllerType", value)),
        }
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for ControllerType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ControllerType {}

impl fmt::Display for ControllerType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

macro_rules! simple_versioned_enum {
    ($type_name:ident, $wire_type:literal, [$(($ctor:ident, $wire:literal)),+ $(,)?]) => {
        #[derive(Debug, Clone)]
        pub struct $type_name(VersionedEnum);

        impl $type_name {
            $(
                pub fn $ctor() -> Self {
                    Self(VersionedEnum::defined(
                        $wire_type,
                        $wire,
                        0,
                        4,
                        None,
                    ))
                }
            )+

            pub fn parse(value: &str) -> Result<Self, Error> {
                VersionedEnum::parsed(
                    $wire_type,
                    value,
                    &[$($wire),+],
                )
                .map(Self)
            }

            pub fn wire_name(
                &self,
                version: OpenScenarioVersion,
            ) -> Result<(&str, Vec<Warning>), Error> {
                self.0.wire_name(version)
            }

            pub fn raw_name(&self) -> &str {
                self.0.raw_name()
            }
        }

        impl PartialEq for $type_name {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl Eq for $type_name {}

        impl fmt::Display for $type_name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.raw_name())
            }
        }
    };
}

simple_versioned_enum!(
    DynamicsDimension,
    "DynamicsDimension",
    [(rate, "rate"), (time, "time"), (distance, "distance")]
);

simple_versioned_enum!(
    DynamicsShapes,
    "DynamicsShapes",
    [
        (linear, "linear"),
        (cubic, "cubic"),
        (sinusoidal, "sinusoidal"),
        (step, "step"),
    ]
);

simple_versioned_enum!(
    FollowingMode,
    "FollowingMode",
    [(position, "position"), (follow, "follow")]
);

simple_versioned_enum!(
    ReferenceContext,
    "ReferenceContext",
    [(relative, "relative"), (absolute, "absolute")]
);

simple_versioned_enum!(
    RouteStrategy,
    "RouteStrategy",
    [
        (fastest, "fastest"),
        (shortest, "shortest"),
        (least_intersections, "leastIntersections"),
        (random, "random"),
    ]
);

const LANE_LAYER_TYPE_NAMES: &[&str] = &["permanent", "temporary"];

/// Lane layer type introduced in OpenSCENARIO 1.4.
#[derive(Debug, Clone)]
pub struct LaneLayerType(VersionedEnum);

impl LaneLayerType {
    pub fn permanent() -> Self {
        Self(VersionedEnum::defined(
            "LaneLayerType",
            "permanent",
            4,
            4,
            None,
        ))
    }

    pub fn temporary() -> Self {
        Self(VersionedEnum::defined(
            "LaneLayerType",
            "temporary",
            4,
            4,
            None,
        ))
    }

    pub fn parse(value: &str) -> Result<Self, Error> {
        VersionedEnum::parsed("LaneLayerType", value, LANE_LAYER_TYPE_NAMES).map(Self)
    }

    pub fn wire_name(&self, version: OpenScenarioVersion) -> Result<(&str, Vec<Warning>), Error> {
        self.0.wire_name(version)
    }

    pub fn raw_name(&self) -> &str {
        self.0.raw_name()
    }
}

impl PartialEq for LaneLayerType {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for LaneLayerType {}

impl fmt::Display for LaneLayerType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.raw_name())
    }
}

macro_rules! bounded_versioned_enum {
    (
        $type_name:ident,
        $wire_type:literal,
        [$(
            ($ctor:ident, $wire:literal, $min:literal, $max:literal, $replacement:expr)
        ),+ $(,)?]
    ) => {
        #[derive(Debug, Clone)]
        pub struct $type_name(VersionedEnum);

        impl $type_name {
            $(
                pub fn $ctor() -> Self {
                    Self(VersionedEnum::defined(
                        $wire_type,
                        $wire,
                        $min,
                        $max,
                        $replacement,
                    ))
                }
            )+

            pub fn parse(value: &str) -> Result<Self, Error> {
                match value {
                    $($wire => Ok(Self::$ctor()),)+
                    value if value.starts_with('$') => Ok(Self(VersionedEnum::parsed(
                        $wire_type,
                        value,
                        &[$($wire),+],
                    )?)),
                    value => Err(Error::invalid_enum($wire_type, value)),
                }
            }

            pub fn wire_name(
                &self,
                version: OpenScenarioVersion,
            ) -> Result<(&str, Vec<Warning>), Error> {
                self.0.wire_name(version)
            }

            pub fn raw_name(&self) -> &str {
                self.0.raw_name()
            }
        }

        impl PartialEq for $type_name {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl Eq for $type_name {}

        impl fmt::Display for $type_name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.raw_name())
            }
        }
    };
}

bounded_versioned_enum!(
    ConditionEdge,
    "ConditionEdge",
    [
        (rising, "rising", 0, 4, None),
        (falling, "falling", 0, 4, None),
        (rising_or_falling, "risingOrFalling", 0, 4, None),
        (none, "none", 0, 4, None),
    ]
);

bounded_versioned_enum!(
    TriggeringEntitiesRule,
    "TriggeringEntitiesRule",
    [(any, "any", 0, 4, None), (all, "all", 0, 4, None),]
);

bounded_versioned_enum!(
    RelativeDistanceType,
    "RelativeDistanceType",
    [
        (longitudinal, "longitudinal", 0, 4, None),
        (lateral, "lateral", 0, 4, None),
        (cartesian_distance, "cartesianDistance", 0, 0, None),
        (euclidian_distance, "euclidianDistance", 1, 4, None),
    ]
);

bounded_versioned_enum!(
    RoutingAlgorithm,
    "RoutingAlgorithm",
    [
        (assigned_route, "assignedRoute", 2, 4, None),
        (fastest, "fastest", 2, 4, None),
        (least_intersections, "leastIntersections", 2, 4, None),
        (shortest, "shortest", 2, 4, None),
        (undefined, "undefined", 2, 4, None),
    ]
);

bounded_versioned_enum!(
    DirectionalDimension,
    "DirectionalDimension",
    [
        (longitudinal, "longitudinal", 2, 4, None),
        (lateral, "lateral", 2, 4, None),
        (vertical, "vertical", 2, 4, None),
    ]
);

bounded_versioned_enum!(
    AngleType,
    "AngleType",
    [
        (heading, "heading", 3, 4, None),
        (pitch, "pitch", 3, 4, None),
        (roll, "roll", 3, 4, None),
    ]
);

bounded_versioned_enum!(
    StoryboardElementType,
    "StoryboardElementType",
    [
        (story, "story", 0, 4, None),
        (act, "act", 0, 4, None),
        (maneuver, "maneuver", 0, 4, None),
        (event, "event", 0, 4, None),
        (action, "action", 0, 4, None),
        (maneuver_group, "maneuverGroup", 0, 4, None),
    ]
);

bounded_versioned_enum!(
    StoryboardElementState,
    "StoryboardElementState",
    [
        (start_transition, "startTransition", 0, 4, None),
        (end_transition, "endTransition", 0, 4, None),
        (stop_transition, "stopTransition", 0, 4, None),
        (skip_transition, "skipTransition", 0, 4, None),
        (complete_state, "completeState", 0, 4, None),
        (running_state, "runningState", 0, 4, None),
        (standby_state, "standbyState", 0, 4, None),
    ]
);

bounded_versioned_enum!(
    Priority,
    "Priority",
    [
        (overwrite, "overwrite", 0, 1, Some("override")),
        (override_priority, "override", 2, 4, None),
        (skip, "skip", 0, 4, None),
        (parallel, "parallel", 0, 4, None),
    ]
);
