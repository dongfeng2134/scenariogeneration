use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::bounding_box::BoundingBox;
use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::parameter_declarations::ParameterDeclarations;
use super::super::properties::Properties;
use super::super::version::OpenScenarioVersion;
use super::common::{UtilityCodec, impl_utility_api};
use super::enums::{CloudState, FractionalCloudCover, PrecipitationType, Wetness};
use super::xml;

/// Calendar date and time for an environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeOfDay {
    animation: bool,
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    minute: i32,
    second: i32,
}

impl TimeOfDay {
    pub fn new(
        animation: bool,
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
    ) -> Self {
        Self {
            animation,
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }

    pub fn animation(&self) -> bool {
        self.animation
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    pub fn month(&self) -> i32 {
        self.month
    }

    pub fn day(&self) -> i32 {
        self.day
    }

    pub fn hour(&self) -> i32 {
        self.hour
    }

    pub fn minute(&self) -> i32 {
        self.minute
    }

    pub fn second(&self) -> i32 {
        self.second
    }

    pub fn date_time(&self) -> String {
        format!(
            "{}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("animation".to_owned(), xml::bool_string(self.animation)),
            ("dateTime".to_owned(), self.date_time()),
        ]
    }
}

impl UtilityCodec for TimeOfDay {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::empty(writer, "TimeOfDay", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let date_time = required_attribute(node, "dateTime")?;
        if date_time.len() < 19
            || date_time.as_bytes()[4] != b'-'
            || date_time.as_bytes()[7] != b'-'
            || date_time.as_bytes()[10] != b'T'
            || date_time.as_bytes()[13] != b':'
            || date_time.as_bytes()[16] != b':'
        {
            return Err(Error::validation(format!(
                "invalid TimeOfDay dateTime `{date_time}`"
            )));
        }
        let parse = |range: std::ops::Range<usize>| {
            date_time
                .get(range)
                .ok_or_else(|| {
                    Error::validation(format!("invalid TimeOfDay dateTime `{date_time}`"))
                })?
                .parse::<i32>()
                .map_err(|_| Error::validation(format!("invalid TimeOfDay dateTime `{date_time}`")))
        };
        Ok(Self::new(
            xml::bool_attr(node, "animation")?,
            parse(0..4)?,
            parse(5..7)?,
            parse(8..10)?,
            parse(11..13)?,
            parse(14..16)?,
            parse(17..19)?,
        ))
    }
}
impl_utility_api!(TimeOfDay);

/// Fog visual range and optional volumetric bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fog {
    visual_range: String,
    bounding_box: Option<BoundingBox>,
}

impl Fog {
    pub fn new(visual_range: impl ToString, bounding_box: Option<BoundingBox>) -> Self {
        Self {
            visual_range: visual_range.to_string(),
            bounding_box,
        }
    }

    pub fn visual_range(&self) -> &str {
        &self.visual_range
    }

    pub fn bounding_box(&self) -> Option<&BoundingBox> {
        self.bounding_box.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("visualRange".to_owned(), self.visual_range.clone())]
    }
}

impl UtilityCodec for Fog {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if let Some(bounding_box) = &self.bounding_box {
            xml::start(writer, "Fog", &self.attributes())?;
            bounding_box.write_to(writer)?;
            xml::end(writer, "Fog")
        } else {
            xml::empty(writer, "Fog", &self.attributes())
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "visualRange")?,
            xml::optional_child(node, "BoundingBox")
                .map(|node| BoundingBox::parse_xml(&xml::node_xml(node)?))
                .transpose()?,
        ))
    }
}
impl_utility_api!(Fog);

/// Sun illumination and angular position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sun {
    intensity: String,
    azimuth: String,
    elevation: String,
}

impl Sun {
    pub fn new(intensity: impl ToString, azimuth: impl ToString, elevation: impl ToString) -> Self {
        Self {
            intensity: intensity.to_string(),
            azimuth: azimuth.to_string(),
            elevation: elevation.to_string(),
        }
    }

    pub fn intensity(&self) -> &str {
        &self.intensity
    }

    pub fn azimuth(&self) -> &str {
        &self.azimuth
    }

    pub fn elevation(&self) -> &str {
        &self.elevation
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let intensity_name = if version.minor() >= 2 {
            "illuminance"
        } else {
            "intensity"
        };
        vec![
            ("azimuth".to_owned(), self.azimuth.clone()),
            (intensity_name.to_owned(), self.intensity.clone()),
            ("elevation".to_owned(), self.elevation.clone()),
        ]
    }
}

impl UtilityCodec for Sun {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::empty(writer, "Sun", &self.attributes(version))
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let intensity = node
            .attribute("intensity")
            .or_else(|| node.attribute("illuminance"))
            .ok_or_else(|| {
                Error::named_exception("KeyError", "missing intensity or illuminance for Sun")
            })?;
        Ok(Self::new(
            intensity,
            required_attribute(node, "azimuth")?,
            required_attribute(node, "elevation")?,
        ))
    }
}
impl_utility_api!(Sun);

/// Precipitation type and normalized intensity.
#[derive(Debug, Clone, PartialEq)]
pub struct Precipitation {
    precipitation: PrecipitationType,
    intensity: NumericValue,
}

impl Precipitation {
    pub fn new(precipitation: PrecipitationType, intensity: NumericValue) -> Self {
        Self {
            precipitation,
            intensity,
        }
    }

    pub fn precipitation(&self) -> &PrecipitationType {
        &self.precipitation
    }

    pub fn intensity(&self) -> &NumericValue {
        &self.intensity
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let intensity_name = if version.minor() == 0 {
            "intensity"
        } else {
            "precipitationIntensity"
        };
        vec![
            (
                "precipitationType".to_owned(),
                self.precipitation.raw_name().to_owned(),
            ),
            (intensity_name.to_owned(), self.intensity.python_string()),
        ]
    }
}

impl UtilityCodec for Precipitation {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::empty(writer, "Precipitation", &self.attributes(version))
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let intensity = node
            .attribute("precipitationIntensity")
            .or_else(|| node.attribute("intensity"))
            .ok_or_else(|| {
                Error::named_exception("KeyError", "missing precipitationIntensity or intensity")
            })?;
        Ok(Self::new(
            PrecipitationType::parse(required_attribute(node, "precipitationType")?)?,
            NumericValue::parse(intensity)?,
        ))
    }
}
impl_utility_api!(Precipitation);

/// Wind direction and speed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wind {
    direction: String,
    speed: String,
}

impl Wind {
    pub fn new(direction: impl ToString, speed: impl ToString) -> Self {
        Self {
            direction: direction.to_string(),
            speed: speed.to_string(),
        }
    }

    pub fn direction(&self) -> &str {
        &self.direction
    }

    pub fn speed(&self) -> &str {
        &self.speed
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("direction".to_owned(), self.direction.clone()),
            ("speed".to_owned(), self.speed.clone()),
        ]
    }
}

impl UtilityCodec for Wind {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() == 0 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Wind was introduced in OSC 1.1",
            ));
        }
        xml::empty(writer, "Wind", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "direction")?,
            required_attribute(node, "speed")?,
        ))
    }
}
impl_utility_api!(Wind);

/// OpenSCENARIO cloud field, which switches type at version 1.2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudCover {
    CloudState(CloudState),
    Fractional(FractionalCloudCover),
    Expression(String),
}

impl From<CloudState> for CloudCover {
    fn from(value: CloudState) -> Self {
        Self::CloudState(value)
    }
}

impl From<FractionalCloudCover> for CloudCover {
    fn from(value: FractionalCloudCover) -> Self {
        Self::Fractional(value)
    }
}

/// Weather state and atmospheric attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct Weather {
    cloud_cover: Option<CloudCover>,
    atmospheric_pressure: Option<String>,
    temperature: Option<String>,
    sun: Option<Sun>,
    fog: Option<Fog>,
    precipitation: Option<Precipitation>,
    wind: Option<Wind>,
    dome_image: Option<String>,
    dome_azimuth_offset: Option<NumericValue>,
}

impl Default for Weather {
    fn default() -> Self {
        Self::new()
    }
}

impl Weather {
    pub fn new() -> Self {
        Self {
            cloud_cover: None,
            atmospheric_pressure: None,
            temperature: None,
            sun: None,
            fog: None,
            precipitation: None,
            wind: None,
            dome_image: None,
            dome_azimuth_offset: None,
        }
    }

    pub fn with_cloud_cover(mut self, cloud_cover: impl Into<CloudCover>) -> Self {
        self.cloud_cover = Some(cloud_cover.into());
        self
    }

    pub fn with_cloud_cover_expression(mut self, expression: impl Into<String>) -> Self {
        self.cloud_cover = Some(CloudCover::Expression(expression.into()));
        self
    }

    pub fn with_atmospheric_pressure(mut self, value: impl ToString) -> Self {
        self.atmospheric_pressure = Some(value.to_string());
        self
    }

    pub fn with_temperature(mut self, value: impl ToString) -> Self {
        self.temperature = Some(value.to_string());
        self
    }

    pub fn with_sun(mut self, value: Sun) -> Self {
        self.sun = Some(value);
        self
    }

    pub fn with_fog(mut self, value: Fog) -> Self {
        self.fog = Some(value);
        self
    }

    pub fn with_precipitation(mut self, value: Precipitation) -> Self {
        self.precipitation = Some(value);
        self
    }

    pub fn with_wind(mut self, value: Wind) -> Self {
        self.wind = Some(value);
        self
    }

    pub fn with_dome_image(
        mut self,
        filepath: impl Into<String>,
        azimuth_offset: Option<NumericValue>,
    ) -> Self {
        self.dome_image = Some(filepath.into());
        self.dome_azimuth_offset = azimuth_offset;
        self
    }

    pub fn cloud_cover(&self) -> Option<&CloudCover> {
        self.cloud_cover.as_ref()
    }

    pub fn atmospheric_pressure(&self) -> Option<&str> {
        self.atmospheric_pressure.as_deref()
    }

    pub fn temperature(&self) -> Option<&str> {
        self.temperature.as_deref()
    }

    pub fn sun(&self) -> Option<&Sun> {
        self.sun.as_ref()
    }

    pub fn fog(&self) -> Option<&Fog> {
        self.fog.as_ref()
    }

    pub fn precipitation(&self) -> Option<&Precipitation> {
        self.precipitation.as_ref()
    }

    pub fn wind(&self) -> Option<&Wind> {
        self.wind.as_ref()
    }

    pub fn dome_image(&self) -> Option<&str> {
        self.dome_image.as_deref()
    }

    pub fn dome_azimuth_offset(&self) -> Option<&NumericValue> {
        self.dome_azimuth_offset.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = Vec::new();
        if let Some(cloud_cover) = &self.cloud_cover {
            match cloud_cover {
                CloudCover::CloudState(cloud_state) => {
                    if version.minor() >= 2 {
                        return Err(Error::new(
                            ErrorCode::VersionFeature,
                            "Cloudstate is replaced with FractionalCloudCover for OSC versions > 1.1",
                        ));
                    }
                    attributes.push(("cloudState".to_owned(), cloud_state.raw_name().to_owned()));
                }
                CloudCover::Fractional(fractional) => {
                    if version.minor() <= 1 {
                        return Err(Error::new(
                            ErrorCode::VersionFeature,
                            "FractionalCloudCover was introduced in OSC 1.2",
                        ));
                    }
                    attributes.push((
                        "fractionalCloudCover".to_owned(),
                        fractional.raw_name().to_owned(),
                    ));
                }
                CloudCover::Expression(expression) => {
                    let attribute = if version.minor() >= 2 {
                        "fractionalCloudCover"
                    } else {
                        "cloudState"
                    };
                    attributes.push((attribute.to_owned(), expression.clone()));
                }
            }
        }
        if let Some(temperature) = &self.temperature {
            if version.minor() == 0 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "temperature was introduced in OpenSCENARIO V1.1",
                ));
            }
            attributes.push(("temperature".to_owned(), temperature.clone()));
        }
        if let Some(pressure) = &self.atmospheric_pressure {
            if version.minor() == 0 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "atmosphericPressure was introduced in OpenSCENARIO V1.1",
                ));
            }
            attributes.push(("atmosphericPressure".to_owned(), pressure.clone()));
        }
        Ok(attributes)
    }
}

impl UtilityCodec for Weather {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() == 0 {
            if self.sun.is_none() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "In OpenScenario 1.0, Sun is required.",
                ));
            }
            if self.cloud_cover.is_none() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "In OpenScenario 1.0, CloudState is required.",
                ));
            }
            if self.fog.is_none() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "In OpenScenario 1.0, Fog is required.",
                ));
            }
            if self.precipitation.is_none() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "In OpenScenario 1.0, Precipitation is required.",
                ));
            }
        }
        let attributes = self.attributes(version)?;
        let has_children = self.sun.is_some()
            || self.fog.is_some()
            || self.precipitation.is_some()
            || self.wind.is_some()
            || self.dome_image.is_some();
        if !has_children {
            return xml::empty(writer, "Weather", &attributes);
        }
        xml::start(writer, "Weather", &attributes)?;
        if let Some(sun) = &self.sun {
            sun.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(fog) = &self.fog {
            fog.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(precipitation) = &self.precipitation {
            precipitation.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(wind) = &self.wind {
            wind.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(dome_image) = &self.dome_image {
            if version.minor() <= 1 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "DomeImage was introduced in OpenSCENARIO V1.2",
                ));
            }
            let dome_attributes = self
                .dome_azimuth_offset
                .as_ref()
                .filter(|value| match value {
                    NumericValue::Number(number) => *number != 0.0,
                    NumericValue::Expression(expression) => !expression.is_empty(),
                    NumericValue::Unset => false,
                })
                .map(|offset| vec![("azimuthOffset".to_owned(), offset.python_string())])
                .unwrap_or_default();
            xml::start(writer, "DomeImage", &dome_attributes)?;
            xml::empty(
                writer,
                "DomeFile",
                &[("filepath".to_owned(), dome_image.clone())],
            )?;
            xml::end(writer, "DomeImage")?;
        }
        xml::end(writer, "Weather")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let cloud_cover = if let Some(value) = node.attribute("cloudState") {
            Some(if value.starts_with('$') {
                CloudCover::Expression(value.to_owned())
            } else {
                CloudCover::CloudState(CloudState::parse(value)?)
            })
        } else if let Some(value) = node.attribute("fractionalCloudCover") {
            Some(if value.starts_with('$') {
                CloudCover::Expression(value.to_owned())
            } else {
                CloudCover::Fractional(FractionalCloudCover::parse(value)?)
            })
        } else {
            None
        };
        let mut weather = Self {
            cloud_cover,
            atmospheric_pressure: node.attribute("atmosphericPressure").map(str::to_owned),
            temperature: node.attribute("temperature").map(str::to_owned),
            sun: None,
            fog: None,
            precipitation: None,
            wind: None,
            dome_image: None,
            dome_azimuth_offset: None,
        };
        if let Some(sun) = xml::optional_child(node, "Sun") {
            weather.sun = Some(UtilityCodec::parse_node(
                sun,
                OpenScenarioVersion::latest(),
            )?);
        }
        if let Some(fog) = xml::optional_child(node, "Fog") {
            weather.fog = Some(UtilityCodec::parse_node(
                fog,
                OpenScenarioVersion::latest(),
            )?);
        }
        if let Some(precipitation) = xml::optional_child(node, "Precipitation") {
            weather.precipitation = Some(UtilityCodec::parse_node(
                precipitation,
                OpenScenarioVersion::latest(),
            )?);
        }
        if let Some(wind) = xml::optional_child(node, "Wind") {
            weather.wind = Some(UtilityCodec::parse_node(
                wind,
                OpenScenarioVersion::latest(),
            )?);
        }
        if let Some(dome) = xml::optional_child(node, "DomeImage") {
            weather.dome_azimuth_offset = dome
                .attribute("azimuthOffset")
                .map(NumericValue::parse)
                .transpose()?;
            let dome_file = xml::child(dome, "DomeFile")?;
            weather.dome_image = Some(required_attribute(dome_file, "filepath")?.to_owned());
        }
        Ok(weather)
    }
}
impl_utility_api!(Weather);

/// Road surface state.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadCondition {
    friction_scale_factor: NumericValue,
    properties: Option<Properties>,
    wetness: Option<Wetness>,
}

impl RoadCondition {
    pub fn new(
        friction_scale_factor: NumericValue,
        properties: Option<Properties>,
        wetness: Option<Wetness>,
    ) -> Self {
        Self {
            friction_scale_factor,
            properties,
            wetness,
        }
    }

    pub fn friction_scale_factor(&self) -> &NumericValue {
        &self.friction_scale_factor
    }

    pub fn properties(&self) -> Option<&Properties> {
        self.properties.as_ref()
    }

    pub fn wetness(&self) -> Option<&Wetness> {
        self.wetness.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![(
            "frictionScaleFactor".to_owned(),
            self.friction_scale_factor.python_string(),
        )];
        if let Some(wetness) = &self.wetness {
            attributes.push((
                "wetness".to_owned(),
                wetness.wire_name(version)?.0.to_owned(),
            ));
        }
        Ok(attributes)
    }
}

impl UtilityCodec for RoadCondition {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        let properties = self
            .properties
            .as_ref()
            .map(|properties| properties.to_xml(version))
            .transpose()?
            .flatten();
        if let Some(properties) = properties {
            xml::start(writer, "RoadCondition", &attributes)?;
            xml::write_xml(writer, &properties)?;
            xml::end(writer, "RoadCondition")
        } else {
            xml::empty(writer, "RoadCondition", &attributes)
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let wetness = node.attribute("wetness").map(Wetness::parse).transpose()?;
        let properties = xml::optional_child(node, "Properties")
            .map(|properties| Properties::parse_xml(&xml::node_xml(properties)?))
            .transpose()?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "frictionScaleFactor")?)?,
            properties,
            wetness,
        ))
    }
}
impl_utility_api!(RoadCondition);

/// Complete environment description.
#[derive(Debug, Clone, PartialEq)]
pub struct Environment {
    name: String,
    time_of_day: Option<TimeOfDay>,
    weather: Option<Weather>,
    road_condition: Option<RoadCondition>,
    parameters: ParameterDeclarations,
}

impl Environment {
    pub fn new(
        name: impl Into<String>,
        time_of_day: Option<TimeOfDay>,
        weather: Option<Weather>,
        road_condition: Option<RoadCondition>,
        parameters: Option<ParameterDeclarations>,
    ) -> Self {
        Self {
            name: name.into(),
            time_of_day,
            weather,
            road_condition,
            parameters: parameters.unwrap_or_default(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn time_of_day(&self) -> Option<&TimeOfDay> {
        self.time_of_day.as_ref()
    }

    pub fn weather(&self) -> Option<&Weather> {
        self.weather.as_ref()
    }

    pub fn road_condition(&self) -> Option<&RoadCondition> {
        self.road_condition.as_ref()
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn add_parameter(&mut self, parameter: super::super::parameter::Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("name".to_owned(), self.name.clone())]
    }
}

impl UtilityCodec for Environment {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::start(writer, "Environment", &self.attributes())?;
        if let Some(time_of_day) = &self.time_of_day {
            time_of_day.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(weather) = &self.weather {
            weather.write_xml(writer, version, &mut Vec::new())?;
        }
        if let Some(road_condition) = &self.road_condition {
            road_condition.write_xml(writer, version, &mut Vec::new())?;
        }
        self.parameters.write_to(writer, version, warnings)?;
        xml::end(writer, "Environment")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let parameters = xml::optional_child(node, "ParameterDeclarations")
            .map(ParameterDeclarations::parse_node)
            .transpose()?;
        let time_of_day = xml::optional_child(node, "TimeOfDay")
            .map(|node| UtilityCodec::parse_node(node, OpenScenarioVersion::latest()))
            .transpose()?;
        let weather = xml::optional_child(node, "Weather")
            .map(|node| UtilityCodec::parse_node(node, OpenScenarioVersion::latest()))
            .transpose()?;
        let road_condition = xml::optional_child(node, "RoadCondition")
            .map(|node| UtilityCodec::parse_node(node, OpenScenarioVersion::latest()))
            .transpose()?;
        Ok(Self::new(
            required_attribute(node, "name")?,
            time_of_day,
            weather,
            road_condition,
            parameters,
        ))
    }
}
impl_utility_api!(Environment);
