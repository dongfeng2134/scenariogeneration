//! Remaining OpenSCENARIO utility and environment models.

mod animation;
mod catalog_file;
mod color;
mod common;
mod enums;
mod environment;
mod lights;
mod monitor;
mod speeds;
mod xml;

#[cfg(test)]
mod tests;

pub use animation::{
    AnimationFile, AnimationType, ComponentAnimation, ComponentTarget,
    DirectionOfTravelDistribution, PedestrianAnimation, UserDefinedAnimation, UserDefinedComponent,
    VehicleComponent,
};
pub use catalog_file::{CatalogEntry, CatalogFile};
pub use color::{Color, ColorCMYK, ColorDefinition, ColorRGB};
pub use enums::{
    CloudState, ColorType, FractionalCloudCover, PedestrianGestureType, PrecipitationType, Wetness,
};
pub use environment::{
    CloudCover, Environment, Fog, Precipitation, RoadCondition, Sun, TimeOfDay, Weather, Wind,
};
pub use lights::{LightState, UserDefinedLight};
pub use monitor::{Monitor, MonitorDeclarations};
pub use speeds::{
    AbsoluteSpeed, FinalSpeed, RelativeSpeedToMaster, SteadyState, TargetDistanceSteadyState,
    TargetTimeSteadyState,
};
