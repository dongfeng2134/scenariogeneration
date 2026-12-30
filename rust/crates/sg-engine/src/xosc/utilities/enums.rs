use std::fmt;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
use super::super::versioned_enum::VersionedEnum;

macro_rules! utility_enum {
    (
        $name:ident,
        $wire:literal,
        [$(
            ($method:ident, $value:literal, $min:literal)
        ),+ $(,)?]
    ) => {
        #[derive(Debug, Clone)]
        pub struct $name(VersionedEnum);

        impl $name {
            fn defined(value: &'static str, min_minor: i32) -> Self {
                Self(VersionedEnum::defined($wire, value, min_minor, 4, None))
            }

            $(
                pub fn $method() -> Self {
                    Self::defined($value, $min)
                }
            )+

            pub fn parse(value: &str) -> Result<Self, Error> {
                VersionedEnum::parsed($wire, value, &[$($value),+]).map(Self)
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

utility_enum!(
    CloudState,
    "CloudState",
    [
        (sky_off, "skyOff", 0),
        (free, "free", 0),
        (cloudy, "cloudy", 0),
        (overcast, "overcast", 0),
        (rainy, "rainy", 0),
    ]
);

utility_enum!(
    FractionalCloudCover,
    "FractionalCloudCover",
    [
        (zero_oktas, "zeroOktas", 2),
        (one_oktas, "oneOktas", 2),
        (two_oktas, "twoOktas", 2),
        (three_oktas, "threeOktas", 2),
        (four_oktas, "fourOktas", 2),
        (five_oktas, "fiveOktas", 2),
        (six_oktas, "sixOktas", 2),
        (seven_oktas, "sevenOktas", 2),
        (eight_oktas, "eightOktas", 2),
        (nine_oktas, "nineOktas", 2),
    ]
);

utility_enum!(
    PrecipitationType,
    "PrecipitationType",
    [(dry, "dry", 0), (rain, "rain", 0), (snow, "snow", 0),]
);

utility_enum!(
    Wetness,
    "Wetness",
    [
        (dry, "dry", 2),
        (moist, "moist", 2),
        (wet_with_puddles, "wetWithPuddles", 2),
        (low_flooded, "lowFlooded", 2),
        (high_flooded, "highFlooded", 2),
    ]
);

utility_enum!(
    ColorType,
    "ColorType",
    [
        (other, "other", 2),
        (red, "red", 2),
        (yellow, "yellow", 2),
        (green, "green", 2),
        (blue, "blue", 2),
        (violet, "violet", 2),
        (orange, "orange", 2),
        (brown, "brown", 2),
        (black, "black", 2),
        (grey, "grey", 2),
        (white, "white", 2),
    ]
);

utility_enum!(
    PedestrianGestureType,
    "PedestrianGestureType",
    [
        (phone_call_right_hand, "phoneCallRightHand", 2),
        (phone_call_left_hand, "phoneCallLeftHand", 2),
        (phone_text_right_hand, "phoneTextRightHand", 2),
        (phone_text_left_hand, "phoneTextLeftHand", 2),
        (waving_right_arm, "wavingRightArm", 2),
        (waving_left_arm, "wavingLeftArm", 2),
        (umbrella_right_hand, "umbrellaRightHand", 2),
        (umbrella_left_hand, "umbrellaLeftHand", 2),
        (cross_arms, "crossArms", 2),
        (coffee_right_hand, "coffeeRightHand", 2),
        (coffee_left_hand, "coffeeLeftHand", 2),
        (sandwich_right_hand, "sandwichRightHand", 2),
        (sandwich_left_hand, "sandwichLeftHand", 2),
    ]
);
