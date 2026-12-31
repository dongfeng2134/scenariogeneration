use std::fmt;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
use super::super::versioned_enum::VersionedEnum;

macro_rules! action_enum {
    (
        $name:ident,
        $wire:literal,
        $min:literal,
        [$(
            ($method:ident, $variant:literal, $variant_min:literal)
        ),+ $(,)?]
    ) => {
        #[derive(Debug, Clone)]
        pub struct $name(VersionedEnum);

        impl $name {
            fn defined(name: &'static str, min_minor: i32) -> Self {
                Self(VersionedEnum::defined($wire, name, min_minor, 4, None))
            }

            $(
                pub fn $method() -> Self {
                    Self::defined($variant, $variant_min)
                }
            )+

            pub fn parse(value: &str) -> Result<Self, Error> {
                VersionedEnum::parsed($wire, value, &[$($variant),+]).map(Self)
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

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl Eq for $name {}

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.raw_name())
            }
        }
    };
}

action_enum!(
    SpeedTargetValueType,
    "SpeedTargetValueType",
    0,
    [(delta, "delta", 0), (factor, "factor", 0),]
);

action_enum!(
    CoordinateSystem,
    "CoordinateSystem",
    0,
    [
        (entity, "entity", 1),
        (lane, "lane", 1),
        (road, "road", 1),
        (trajectory, "trajectory", 1),
        (world, "world", 3),
    ]
);

action_enum!(
    LongitudinalDisplacement,
    "LongitudinalDisplacement",
    0,
    [
        (any, "any", 1),
        (trailing_referenced_entity, "trailingReferencedEntity", 1),
        (leading_referenced_entity, "leadingReferencedEntity", 1),
    ]
);

action_enum!(
    LateralDisplacement,
    "LateralDisplacement",
    0,
    [
        (any, "any", 1),
        (left_to_referenced_entity, "leftToReferencedEntity", 1),
        (right_to_referenced_entity, "rightToReferencedEntity", 1),
    ]
);

action_enum!(
    AutomaticGearType,
    "AutomaticGearType",
    0,
    [
        (neutral, "n", 2),
        (park, "p", 2),
        (reverse, "r", 2),
        (drive, "d", 2),
    ]
);

action_enum!(
    LightMode,
    "LightMode",
    0,
    [(on, "on", 2), (off, "off", 2), (flashing, "flashing", 2),]
);

action_enum!(
    VehicleComponentType,
    "VehicleComponentType",
    0,
    [
        (hood, "hood", 2),
        (trunk, "trunk", 2),
        (door_front_right, "doorFrontRight", 2),
        (door_front_left, "doorFrontLeft", 2),
        (door_rear_right, "doorRearRight", 2),
        (door_rear_left, "doorRearLeft", 2),
        (window_front_right, "windowFrontRight", 2),
        (window_front_left, "windowFrontLeft", 2),
        (window_rear_right, "windowRearRight", 2),
        (window_rear_left, "windowRearLeft", 2),
        (side_mirrors, "sideMirrors", 2),
        (side_mirror_right, "sideMirrorRight", 2),
        (side_mirror_left, "sideMirrorLeft", 2),
    ]
);

action_enum!(
    VehicleLightType,
    "VehicleLightType",
    0,
    [
        (daytime_running_lights, "daytimeRunningLights", 2),
        (low_beam, "lowBeam", 2),
        (high_beam, "highBeam", 2),
        (fog_lights, "fogLights", 2),
        (fog_lights_front, "fogLightsFront", 2),
        (fog_lights_rear, "fogLightsRear", 2),
        (brake_lights, "brakeLights", 2),
        (warning_lights, "warningLights", 2),
        (indicator_left, "indicatorLeft", 2),
        (indicator_right, "indicatorRight", 2),
        (reversing_lights, "reversingLights", 2),
        (license_plate_illumination, "licensePlateIllumination", 2),
        (special_purpose_lights, "specialPurposeLights", 2),
    ]
);

action_enum!(
    PedestrianMotionType,
    "PedestrianMotionType",
    0,
    [
        (standing, "standing", 2),
        (sitting, "sitting", 2),
        (lying, "lying", 2),
        (squatting, "squatting", 2),
        (walking, "walking", 2),
        (running, "running", 2),
        (reeling, "reeling", 2),
        (crawling, "crawling", 2),
        (cycling, "cycling", 2),
        (jumping, "jumping", 2),
        (ducking, "ducking", 2),
        (bending_down, "bendingDown", 2),
    ]
);
