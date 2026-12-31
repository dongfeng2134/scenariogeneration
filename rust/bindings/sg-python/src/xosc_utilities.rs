use pyo3::IntoPyObjectExt;
use pyo3::PyClass;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::actions::{
    LightMode, PedestrianMotionType, SpeedTargetValueType, VehicleComponentType,
};
use sg_engine::xosc::{
    AbsoluteSpeed, AnimationFile, AnimationType, CatalogEntry, CatalogFile, CloudCover, CloudState,
    Color, ColorCMYK, ColorDefinition, ColorRGB, ColorType, ComponentAnimation, ComponentTarget,
    DirectionOfTravelDistribution, Environment, Fog, FractionalCloudCover, LightState, Monitor,
    MonitorDeclarations, NumericValue, PedestrianAnimation, PedestrianGestureType, Precipitation,
    PrecipitationType, RelativeSpeedToMaster, RoadCondition, SteadyState, Sun,
    TargetDistanceSteadyState, TargetTimeSteadyState, TimeOfDay, UserDefinedAnimation,
    UserDefinedComponent, UserDefinedLight, VehicleComponent, Weather, Wetness, Wind,
};

use crate::state;
use crate::xosc_entities::{PyBoundingBox, PyMiscObject, PyPedestrian, numeric_from_any};
use crate::xosc_parameters::{
    PyParameter, PyParameterDeclarations, attributes_to_dict, emit_warnings,
    enum_fallback_type_error, python_string,
};
use crate::xosc_positions::{PyRoute, PyTrajectory};
use crate::xosc_vehicles::{PyController, PyVehicle};
use crate::{PyLicense, PyProperties, element_to_xml, map_engine_error, xml_to_element};

fn numeric_to_py(py: Python<'_>, value: &NumericValue) -> PyResult<Py<PyAny>> {
    match value {
        NumericValue::Number(number) => number.into_py_any(py),
        NumericValue::Expression(expression) => expression.clone().into_py_any(py),
        NumericValue::Unset => Ok(py.None()),
    }
}

fn action_enum_to_py(py: Python<'_>, class_name: &str, member_name: &str) -> PyResult<Py<PyAny>> {
    if let Ok(module) = py.import("scenariogeneration.xosc")
        && let Ok(class) = module.getattr(class_name)
        && let Ok(value) = class.getattr(member_name)
    {
        return Ok(value.unbind());
    }
    member_name.into_py_any(py)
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
            _ => Err(PyValueError::new_err(format!(
                "{value} is not a valid type of boolean input to openscenario, \
                 if a string is used as a boolean value (parameter or expression), \
                 it should have a $ as the first char.."
            ))),
        };
    }
    Err(PyTypeError::new_err("value is not a bool, int or string"))
}

fn required_object<'a, T: PyClass>(
    value: &'a Bound<'_, PyAny>,
    message: &'static str,
) -> PyResult<PyRef<'a, T>> {
    value
        .extract::<PyRef<'a, T>>()
        .map_err(|_| PyTypeError::new_err(message))
}

macro_rules! py_utility_enum {
    ($field:ident, $core:ty, $name:literal, [$(($attr:ident, $ctor:ident)),+ $(,)?]) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $field {
            pub(crate) inner: $core,
        }

        impl $field {
            pub(crate) fn from_inner(inner: $core) -> Self {
                Self { inner }
            }
        }

        #[pymethods]
        impl $field {
            $(
                #[classattr]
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

py_utility_enum!(
    PyCloudState,
    CloudState,
    "CloudState",
    [
        (sky_off, sky_off),
        (free, free),
        (cloudy, cloudy),
        (overcast, overcast),
        (rainy, rainy),
    ]
);

#[pymethods]
impl PyCloudState {
    #[classattr]
    #[pyo3(name = "skyOff")]
    fn sky_off_alias() -> Self {
        Self::from_inner(CloudState::sky_off())
    }
}

py_utility_enum!(
    PyFractionalCloudCover,
    FractionalCloudCover,
    "FractionalCloudCover",
    [
        (zero_oktas, zero_oktas),
        (one_oktas, one_oktas),
        (two_oktas, two_oktas),
        (three_oktas, three_oktas),
        (four_oktas, four_oktas),
        (five_oktas, five_oktas),
        (six_oktas, six_oktas),
        (seven_oktas, seven_oktas),
        (eight_oktas, eight_oktas),
        (nine_oktas, nine_oktas),
    ]
);

#[pymethods]
impl PyFractionalCloudCover {
    #[classattr]
    #[pyo3(name = "zeroOktas")]
    fn zero_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::zero_oktas())
    }
    #[classattr]
    #[pyo3(name = "oneOktas")]
    fn one_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::one_oktas())
    }
    #[classattr]
    #[pyo3(name = "twoOktas")]
    fn two_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::two_oktas())
    }
    #[classattr]
    #[pyo3(name = "threeOktas")]
    fn three_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::three_oktas())
    }
    #[classattr]
    #[pyo3(name = "fourOktas")]
    fn four_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::four_oktas())
    }
    #[classattr]
    #[pyo3(name = "fiveOktas")]
    fn five_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::five_oktas())
    }
    #[classattr]
    #[pyo3(name = "sixOktas")]
    fn six_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::six_oktas())
    }
    #[classattr]
    #[pyo3(name = "sevenOktas")]
    fn seven_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::seven_oktas())
    }
    #[classattr]
    #[pyo3(name = "eightOktas")]
    fn eight_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::eight_oktas())
    }
    #[classattr]
    #[pyo3(name = "nineOktas")]
    fn nine_oktas_alias() -> Self {
        Self::from_inner(FractionalCloudCover::nine_oktas())
    }
}

py_utility_enum!(
    PyPrecipitationType,
    PrecipitationType,
    "PrecipitationType",
    [(dry, dry), (rain, rain), (snow, snow)]
);

py_utility_enum!(
    PyWetness,
    Wetness,
    "Wetness",
    [
        (dry, dry),
        (moist, moist),
        (wet_with_puddles, wet_with_puddles),
        (low_flooded, low_flooded),
        (high_flooded, high_flooded),
    ]
);

#[pymethods]
impl PyWetness {
    #[classattr]
    #[pyo3(name = "wetWithPuddles")]
    fn wet_with_puddles_alias() -> Self {
        Self::from_inner(Wetness::wet_with_puddles())
    }
    #[classattr]
    #[pyo3(name = "lowFlooded")]
    fn low_flooded_alias() -> Self {
        Self::from_inner(Wetness::low_flooded())
    }
    #[classattr]
    #[pyo3(name = "highFlooded")]
    fn high_flooded_alias() -> Self {
        Self::from_inner(Wetness::high_flooded())
    }
}

py_utility_enum!(
    PyColorType,
    ColorType,
    "ColorType",
    [
        (other, other),
        (red, red),
        (yellow, yellow),
        (green, green),
        (blue, blue),
        (violet, violet),
        (orange, orange),
        (brown, brown),
        (black, black),
        (grey, grey),
        (white, white),
    ]
);

py_utility_enum!(
    PyPedestrianGestureType,
    PedestrianGestureType,
    "PedestrianGestureType",
    [
        (phone_call_right_hand, phone_call_right_hand),
        (phone_call_left_hand, phone_call_left_hand),
        (phone_text_right_hand, phone_text_right_hand),
        (phone_text_left_hand, phone_text_left_hand),
        (waving_right_arm, waving_right_arm),
        (waving_left_arm, waving_left_arm),
        (umbrella_right_hand, umbrella_right_hand),
        (umbrella_left_hand, umbrella_left_hand),
        (cross_arms, cross_arms),
        (coffee_right_hand, coffee_right_hand),
        (coffee_left_hand, coffee_left_hand),
        (sandwich_right_hand, sandwich_right_hand),
        (sandwich_left_hand, sandwich_left_hand),
    ]
);

#[pymethods]
impl PyPedestrianGestureType {
    #[classattr]
    #[pyo3(name = "phoneCallRightHand")]
    fn phone_call_right_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::phone_call_right_hand())
    }
    #[classattr]
    #[pyo3(name = "phoneCallLeftHand")]
    fn phone_call_left_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::phone_call_left_hand())
    }
    #[classattr]
    #[pyo3(name = "phoneTextRightHand")]
    fn phone_text_right_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::phone_text_right_hand())
    }
    #[classattr]
    #[pyo3(name = "phoneTextLeftHand")]
    fn phone_text_left_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::phone_text_left_hand())
    }
    #[classattr]
    #[pyo3(name = "wavingRightArm")]
    fn waving_right_arm_alias() -> Self {
        Self::from_inner(PedestrianGestureType::waving_right_arm())
    }
    #[classattr]
    #[pyo3(name = "wavingLeftArm")]
    fn waving_left_arm_alias() -> Self {
        Self::from_inner(PedestrianGestureType::waving_left_arm())
    }
    #[classattr]
    #[pyo3(name = "umbrellaRightHand")]
    fn umbrella_right_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::umbrella_right_hand())
    }
    #[classattr]
    #[pyo3(name = "umbrellaLeftHand")]
    fn umbrella_left_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::umbrella_left_hand())
    }
    #[classattr]
    #[pyo3(name = "crossArms")]
    fn cross_arms_alias() -> Self {
        Self::from_inner(PedestrianGestureType::cross_arms())
    }
    #[classattr]
    #[pyo3(name = "coffeeRightHand")]
    fn coffee_right_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::coffee_right_hand())
    }
    #[classattr]
    #[pyo3(name = "coffeeLeftHand")]
    fn coffee_left_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::coffee_left_hand())
    }
    #[classattr]
    #[pyo3(name = "sandwichRightHand")]
    fn sandwich_right_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::sandwich_right_hand())
    }
    #[classattr]
    #[pyo3(name = "sandwichLeftHand")]
    fn sandwich_left_hand_alias() -> Self {
        Self::from_inner(PedestrianGestureType::sandwich_left_hand())
    }
}

fn precipitation_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<PrecipitationType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPrecipitationType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return PrecipitationType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "PrecipitationType")
}

fn wetness_from_any(value: &Bound<'_, PyAny>) -> PyResult<Wetness> {
    if let Ok(value) = value.extract::<PyRef<'_, PyWetness>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return Wetness::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "Wetness")
}

fn color_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<ColorType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyColorType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ColorType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ColorType")
}

fn pedestrian_gesture_from_any(value: &Bound<'_, PyAny>) -> PyResult<PedestrianGestureType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPedestrianGestureType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return PedestrianGestureType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "PedestrianGestureType")
}

pub(crate) fn light_mode_from_any(value: &Bound<'_, PyAny>) -> PyResult<LightMode> {
    LightMode::parse(&python_string(value)?).map_err(map_engine_error)
}

pub(crate) fn speed_target_value_type_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<SpeedTargetValueType> {
    SpeedTargetValueType::parse(&python_string(value)?).map_err(map_engine_error)
}

pub(crate) fn vehicle_component_type_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<VehicleComponentType> {
    VehicleComponentType::parse(&python_string(value)?).map_err(map_engine_error)
}

pub(crate) fn pedestrian_motion_type_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<PedestrianMotionType> {
    PedestrianMotionType::parse(&python_string(value)?).map_err(map_engine_error)
}

fn time_of_day_from_any(value: &Bound<'_, PyAny>) -> PyResult<TimeOfDay> {
    required_object::<PyTimeOfDay>(value, "timeofday input is not of type TimeOfDay")
        .map(|value| value.inner.clone())
}

fn weather_from_any(value: &Bound<'_, PyAny>) -> PyResult<Weather> {
    required_object::<PyWeather>(value, "weather input is not of type Weather")
        .map(|value| value.inner.clone())
}

fn road_condition_from_any(value: &Bound<'_, PyAny>) -> PyResult<RoadCondition> {
    required_object::<PyRoadCondition>(value, "roadcondition input is not of type RoadCondition")
        .map(|value| value.inner.clone())
}

#[pyclass(name = "TimeOfDay", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTimeOfDay {
    pub(crate) inner: TimeOfDay,
}

#[pymethods]
impl PyTimeOfDay {
    #[new]
    fn new(
        animation: &Bound<'_, PyAny>,
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TimeOfDay::new(
                bool_from_any(animation)?,
                year,
                month,
                day,
                hour,
                minute,
                second,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        TimeOfDay::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn animation(&self) -> bool {
        self.inner.animation()
    }

    #[getter]
    fn year(&self) -> i32 {
        self.inner.year()
    }

    #[getter]
    fn month(&self) -> i32 {
        self.inner.month()
    }

    #[getter]
    fn day(&self) -> i32 {
        self.inner.day()
    }

    #[getter]
    fn hour(&self) -> i32 {
        self.inner.hour()
    }

    #[getter]
    fn minute(&self) -> i32 {
        self.inner.minute()
    }

    #[getter]
    fn second(&self) -> i32 {
        self.inner.second()
    }
}

#[pyclass(name = "Fog", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyFog {
    pub(crate) inner: Fog,
}

#[pymethods]
impl PyFog {
    #[new]
    #[pyo3(signature = (visual_range, bounding_box=None))]
    fn new(
        visual_range: &Bound<'_, PyAny>,
        bounding_box: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let bounding_box = match bounding_box {
            Some(value) if !value.is_none() => Some(
                required_object::<PyBoundingBox>(value, "bounding_box not of type BoundingBox")?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        Ok(Self {
            inner: Fog::new(python_string(visual_range)?, bounding_box),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Fog::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn visual_range(&self) -> &str {
        self.inner.visual_range()
    }

    #[getter]
    fn bounding_box(&self) -> Option<PyBoundingBox> {
        self.inner
            .bounding_box()
            .cloned()
            .map(|inner| PyBoundingBox { inner })
    }
}

#[pyclass(name = "Sun", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PySun {
    pub(crate) inner: Sun,
}

#[pymethods]
impl PySun {
    #[new]
    fn new(
        intensity: &Bound<'_, PyAny>,
        azimuth: &Bound<'_, PyAny>,
        elevation: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Sun::new(
                python_string(intensity)?,
                python_string(azimuth)?,
                python_string(elevation)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Sun::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes(state::current_version()))
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn intensity(&self) -> &str {
        self.inner.intensity()
    }

    #[getter]
    fn azimuth(&self) -> &str {
        self.inner.azimuth()
    }

    #[getter]
    fn elevation(&self) -> &str {
        self.inner.elevation()
    }
}

#[pyclass(name = "Precipitation", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPrecipitation {
    pub(crate) inner: Precipitation,
}

#[pymethods]
impl PyPrecipitation {
    #[new]
    fn new(precipitation: &Bound<'_, PyAny>, intensity: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Precipitation::new(
                precipitation_type_from_any(precipitation)?,
                numeric_from_any(intensity)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Precipitation::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes(state::current_version()))
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn precipitation(&self) -> PyPrecipitationType {
        PyPrecipitationType::from_inner(self.inner.precipitation().clone())
    }

    #[getter]
    fn intensity(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.intensity())
    }
}

#[pyclass(name = "Wind", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyWind {
    pub(crate) inner: Wind,
}

#[pymethods]
impl PyWind {
    #[new]
    fn new(direction: &Bound<'_, PyAny>, speed: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Wind::new(python_string(direction)?, python_string(speed)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Wind::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn direction(&self) -> &str {
        self.inner.direction()
    }

    #[getter]
    fn speed(&self) -> &str {
        self.inner.speed()
    }
}

fn cloud_cover_from_any(value: &Bound<'_, PyAny>) -> PyResult<Option<CloudCover>> {
    if value.is_none() {
        return Ok(None);
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyCloudState>>() {
        return Ok(Some(CloudCover::CloudState(value.inner.clone())));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyFractionalCloudCover>>() {
        return Ok(Some(CloudCover::Fractional(value.inner.clone())));
    }
    if let Ok(value) = value.extract::<String>() {
        if value.starts_with('$') {
            return Ok(Some(CloudCover::Expression(value)));
        }
        if let Ok(value) = CloudState::parse(&value) {
            return Ok(Some(CloudCover::CloudState(value)));
        }
        return FractionalCloudCover::parse(&value)
            .map(|value| Some(CloudCover::Fractional(value)))
            .map_err(map_engine_error);
    }
    Err(PyTypeError::new_err(
        "cloudstate input is not a valid enumeration or str type.",
    ))
}

#[pyclass(name = "Weather", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyWeather {
    pub(crate) inner: Weather,
}

#[pymethods]
impl PyWeather {
    #[new]
    #[pyo3(signature = (cloudstate=None, atmosphericPressure=None, temperature=None, sun=None, fog=None, precipitation=None, wind=None, dome_image=None, dome_azimuth_offset=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        cloudstate: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        atmosphericPressure: Option<&Bound<'_, PyAny>>,
        temperature: Option<&Bound<'_, PyAny>>,
        sun: Option<&Bound<'_, PyAny>>,
        fog: Option<&Bound<'_, PyAny>>,
        precipitation: Option<&Bound<'_, PyAny>>,
        wind: Option<&Bound<'_, PyAny>>,
        dome_image: Option<String>,
        dome_azimuth_offset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut weather = Weather::new();
        if let Some(cloudstate) = cloudstate
            && let Some(cloud_cover) = cloud_cover_from_any(cloudstate)?
        {
            weather = match cloud_cover {
                CloudCover::CloudState(value) => weather.with_cloud_cover(value),
                CloudCover::Fractional(value) => weather.with_cloud_cover(value),
                CloudCover::Expression(value) => weather.with_cloud_cover_expression(value),
            };
        }
        if let Some(value) = atmosphericPressure {
            weather = weather.with_atmospheric_pressure(python_string(value)?);
        }
        if let Some(value) = temperature {
            weather = weather.with_temperature(python_string(value)?);
        }
        if let Some(value) = sun {
            let value = required_object::<PySun>(value, "sun input is not of type Sun")?;
            weather = weather.with_sun(value.inner.clone());
        }
        if let Some(value) = fog {
            let value = required_object::<PyFog>(value, "fog input is not of type Fog")?;
            weather = weather.with_fog(value.inner.clone());
        }
        if let Some(value) = precipitation {
            let value = required_object::<PyPrecipitation>(
                value,
                "precipitation input is not of type Precipitation",
            )?;
            weather = weather.with_precipitation(value.inner.clone());
        }
        if let Some(value) = wind {
            let value = required_object::<PyWind>(value, "wind input is not of type Wind")?;
            weather = weather.with_wind(value.inner.clone());
        }
        if let Some(dome_image) = dome_image {
            weather = weather.with_dome_image(
                dome_image,
                dome_azimuth_offset.map(numeric_from_any).transpose()?,
            );
        }
        Ok(Self { inner: weather })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Weather::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn cloudstate(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.cloud_cover() {
            None => Ok(py.None()),
            Some(CloudCover::CloudState(value)) => {
                Ok(Py::new(py, PyCloudState::from_inner(value.clone()))?.into_any())
            }
            Some(CloudCover::Fractional(value)) => {
                Ok(Py::new(py, PyFractionalCloudCover::from_inner(value.clone()))?.into_any())
            }
            Some(CloudCover::Expression(value)) => Ok(Py::new(
                py,
                PyCloudState::from_inner(CloudState::parse(value).map_err(map_engine_error)?),
            )?
            .into_any()),
        }
    }

    #[getter]
    fn sun(&self) -> Option<PySun> {
        self.inner.sun().cloned().map(|inner| PySun { inner })
    }

    #[getter]
    fn fog(&self) -> Option<PyFog> {
        self.inner.fog().cloned().map(|inner| PyFog { inner })
    }

    #[getter]
    fn precipitation(&self) -> Option<PyPrecipitation> {
        self.inner
            .precipitation()
            .cloned()
            .map(|inner| PyPrecipitation { inner })
    }

    #[getter]
    fn wind(&self) -> Option<PyWind> {
        self.inner.wind().cloned().map(|inner| PyWind { inner })
    }

    #[getter]
    #[pyo3(name = "atmosphericPressure")]
    fn atmospheric_pressure(&self) -> Option<String> {
        self.inner.atmospheric_pressure().map(str::to_owned)
    }

    #[getter]
    fn temperature(&self) -> Option<String> {
        self.inner.temperature().map(str::to_owned)
    }

    #[getter]
    fn dome_image(&self) -> Option<&str> {
        self.inner.dome_image()
    }
}

#[pyclass(name = "RoadCondition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRoadCondition {
    pub(crate) inner: RoadCondition,
}

#[pymethods]
impl PyRoadCondition {
    #[new]
    #[pyo3(signature = (friction_scale_factor, properties=None, wetness=None))]
    fn new(
        friction_scale_factor: &Bound<'_, PyAny>,
        properties: Option<&Bound<'_, PyAny>>,
        wetness: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let properties = match properties {
            Some(value) if !value.is_none() => Some(
                required_object::<PyProperties>(
                    value,
                    "properties input is not of type Properties",
                )?
                .inner
                .clone(),
            ),
            _ => None,
        };
        Ok(Self {
            inner: RoadCondition::new(
                numeric_from_any(friction_scale_factor)?,
                properties,
                wetness.map(wetness_from_any).transpose()?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        RoadCondition::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn properties(&self) -> Option<PyProperties> {
        self.inner
            .properties()
            .cloned()
            .map(PyProperties::from_inner)
    }

    #[getter]
    fn wetness(&self) -> Option<PyWetness> {
        self.inner.wetness().cloned().map(PyWetness::from_inner)
    }

    #[getter]
    fn friction_scale_factor(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.friction_scale_factor())
    }
}

#[pyclass(name = "Environment", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEnvironment {
    pub(crate) inner: Environment,
}

#[pymethods]
impl PyEnvironment {
    #[new]
    #[pyo3(signature = (name, timeofday=None, weather=None, roadcondition=None, parameters=None))]
    fn new(
        name: String,
        timeofday: Option<&Bound<'_, PyAny>>,
        weather: Option<&Bound<'_, PyAny>>,
        roadcondition: Option<&Bound<'_, PyAny>>,
        parameters: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let time_of_day = timeofday
            .filter(|value| !value.is_none())
            .map(time_of_day_from_any)
            .transpose()?;
        let weather = weather
            .filter(|value| !value.is_none())
            .map(weather_from_any)
            .transpose()?;
        let road_condition = roadcondition
            .filter(|value| !value.is_none())
            .map(road_condition_from_any)
            .transpose()?;
        let parameters = parameters
            .filter(|value| !value.is_none())
            .map(|value| {
                required_object::<PyParameterDeclarations>(
                    value,
                    "parameters input is not of type ParameterDeclarations",
                )
                .map(|value| value.inner.clone())
            })
            .transpose()?;
        Ok(Self {
            inner: Environment::new(name, time_of_day, weather, road_condition, parameters),
        })
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let parameter =
            required_object::<PyParameter>(parameter, "parameter input is not of type Parameter")?;
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Environment::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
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

    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn timeofday(&self) -> Option<PyTimeOfDay> {
        self.inner
            .time_of_day()
            .cloned()
            .map(|inner| PyTimeOfDay { inner })
    }

    #[getter]
    fn weather(&self) -> Option<PyWeather> {
        self.inner
            .weather()
            .cloned()
            .map(|inner| PyWeather { inner })
    }

    #[getter]
    fn roadcondition(&self) -> Option<PyRoadCondition> {
        self.inner
            .road_condition()
            .cloned()
            .map(|inner| PyRoadCondition { inner })
    }

    #[getter]
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }

    #[pyo3(name = "dump_to_catalog", signature = (filename, catalogtype, description, author, licence=None, creation_date=None, properties=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 method mirrors the public Python signature"
    )]
    fn dump_to_catalog(
        &self,
        py: Python<'_>,
        filename: String,
        catalogtype: String,
        description: String,
        author: String,
        licence: Option<&Bound<'_, PyAny>>,
        creation_date: Option<&Bound<'_, PyAny>>,
        properties: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        dump_catalog_entry(
            py,
            &self.inner,
            filename,
            catalogtype,
            description,
            author,
            licence,
            creation_date,
            properties,
        )
    }

    #[pyo3(name = "append_to_catalog")]
    fn append_to_catalog(&self, filename: String) -> PyResult<()> {
        self.inner
            .append_to_catalog(filename, state::current_version())
            .map_err(map_engine_error)
    }
}

#[pyclass(name = "TargetDistanceSteadyState", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTargetDistanceSteadyState {
    pub(crate) inner: TargetDistanceSteadyState,
}

#[pymethods]
impl PyTargetDistanceSteadyState {
    #[new]
    fn new(distance: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TargetDistanceSteadyState::new(python_string(distance)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        TargetDistanceSteadyState::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "TargetTimeSteadyState", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTargetTimeSteadyState {
    pub(crate) inner: TargetTimeSteadyState,
}

#[pymethods]
impl PyTargetTimeSteadyState {
    #[new]
    fn new(time_gap: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: TargetTimeSteadyState::new(python_string(time_gap)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        TargetTimeSteadyState::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

fn steady_state_from_any(value: &Bound<'_, PyAny>) -> PyResult<SteadyState> {
    if let Ok(value) = value.extract::<PyRef<'_, PyTargetDistanceSteadyState>>() {
        return Ok(SteadyState::Distance(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyTargetTimeSteadyState>>() {
        return Ok(SteadyState::Time(value.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "steadyState input is not a TargetTimeSteadyState or \
         TargetDistanceSteadyState input",
    ))
}

fn steady_state_to_py(py: Python<'_>, value: Option<&SteadyState>) -> PyResult<Py<PyAny>> {
    match value {
        None => Ok(py.None()),
        Some(SteadyState::Distance(value)) => Ok(Py::new(
            py,
            PyTargetDistanceSteadyState {
                inner: value.clone(),
            },
        )?
        .into_any()),
        Some(SteadyState::Time(value)) => Ok(Py::new(
            py,
            PyTargetTimeSteadyState {
                inner: value.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(name = "AbsoluteSpeed", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAbsoluteSpeed {
    pub(crate) inner: AbsoluteSpeed,
}

#[pymethods]
impl PyAbsoluteSpeed {
    #[new]
    #[pyo3(signature = (value, steadyState=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        steadyState: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let steady_state = steadyState
            .filter(|value| !value.is_none())
            .map(steady_state_from_any)
            .transpose()?;
        Ok(Self {
            inner: AbsoluteSpeed::new(python_string(value)?, steady_state),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        AbsoluteSpeed::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }

    #[getter]
    #[pyo3(name = "steadyState")]
    fn steady_state(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        steady_state_to_py(py, self.inner.steady_state())
    }
}

#[pyclass(name = "RelativeSpeedToMaster", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeSpeedToMaster {
    pub(crate) inner: RelativeSpeedToMaster,
}

#[pymethods]
impl PyRelativeSpeedToMaster {
    #[new]
    #[pyo3(signature = (value, speedTargetValueType, steadyState=None))]
    fn new(
        value: &Bound<'_, PyAny>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        speedTargetValueType: &Bound<'_, PyAny>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        steadyState: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let steady_state = steadyState
            .filter(|value| !value.is_none())
            .map(steady_state_from_any)
            .transpose()?;
        Ok(Self {
            inner: RelativeSpeedToMaster::new(
                python_string(value)?,
                speed_target_value_type_from_any(speedTargetValueType)?,
                steady_state,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        RelativeSpeedToMaster::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }

    #[getter]
    #[pyo3(name = "steadyState")]
    fn steady_state(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        steady_state_to_py(py, self.inner.steady_state())
    }

    #[getter]
    #[pyo3(name = "speedTargetValueType")]
    fn speed_target_value_type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        action_enum_to_py(
            py,
            "SpeedTargetValueType",
            self.inner.speed_target_value_type().raw_name(),
        )
    }
}

#[pyclass(name = "ColorRGB", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyColorRGB {
    pub(crate) inner: ColorRGB,
}

#[pymethods]
impl PyColorRGB {
    #[new]
    #[pyo3(signature = (red=None, green=None, blue=None))]
    fn new(
        red: Option<&Bound<'_, PyAny>>,
        green: Option<&Bound<'_, PyAny>>,
        blue: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let value = |value: Option<&Bound<'_, PyAny>>| -> PyResult<String> {
            match value {
                Some(value) => python_string(value),
                None => Ok("0".to_owned()),
            }
        };
        Ok(Self {
            inner: ColorRGB::new(value(red)?, value(green)?, value(blue)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        ColorRGB::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn red(&self) -> &str {
        self.inner.red()
    }

    #[getter]
    fn green(&self) -> &str {
        self.inner.green()
    }

    #[getter]
    fn blue(&self) -> &str {
        self.inner.blue()
    }
}

#[pyclass(name = "ColorCMYK", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyColorCMYK {
    pub(crate) inner: ColorCMYK,
}

#[pymethods]
impl PyColorCMYK {
    #[new]
    #[pyo3(signature = (cyan=None, magenta=None, yellow=None, key=None))]
    fn new(
        cyan: Option<&Bound<'_, PyAny>>,
        magenta: Option<&Bound<'_, PyAny>>,
        yellow: Option<&Bound<'_, PyAny>>,
        key: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let value = |value: Option<&Bound<'_, PyAny>>| -> PyResult<String> {
            match value {
                Some(value) => python_string(value),
                None => Ok("0".to_owned()),
            }
        };
        Ok(Self {
            inner: ColorCMYK::new(value(cyan)?, value(magenta)?, value(yellow)?, value(key)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        ColorCMYK::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn cyan(&self) -> &str {
        self.inner.cyan()
    }

    #[getter]
    fn magenta(&self) -> &str {
        self.inner.magenta()
    }

    #[getter]
    fn yellow(&self) -> &str {
        self.inner.yellow()
    }

    #[getter]
    fn key(&self) -> &str {
        self.inner.key()
    }
}

fn color_definition_from_any(value: &Bound<'_, PyAny>) -> PyResult<ColorDefinition> {
    if let Ok(value) = value.extract::<PyRef<'_, PyColorRGB>>() {
        return Ok(ColorDefinition::Rgb(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyColorCMYK>>() {
        return Ok(ColorDefinition::Cmyk(value.inner.clone()));
    }
    Err(PyTypeError::new_err("input is not a color definition"))
}

fn color_definition_to_py(py: Python<'_>, value: &ColorDefinition) -> PyResult<Py<PyAny>> {
    match value {
        ColorDefinition::Rgb(inner) => Ok(Py::new(
            py,
            PyColorRGB {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        ColorDefinition::Cmyk(inner) => Ok(Py::new(
            py,
            PyColorCMYK {
                inner: inner.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(name = "Color", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyColor {
    pub(crate) inner: Color,
}

#[pymethods]
impl PyColor {
    #[new]
    fn new(color_type: &Bound<'_, PyAny>, color_definition: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Color::new(
                color_type_from_any(color_type)?,
                color_definition_from_any(color_definition)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Color::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn color_type(&self) -> PyColorType {
        PyColorType::from_inner(self.inner.color_type().clone())
    }

    #[getter]
    fn color_definition(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        color_definition_to_py(py, self.inner.definition())
    }
}

#[pyclass(name = "UserDefinedLight", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUserDefinedLight {
    pub(crate) inner: UserDefinedLight,
}

#[pymethods]
impl PyUserDefinedLight {
    #[new]
    fn new(user_defined_type: String) -> Self {
        Self {
            inner: UserDefinedLight::new(user_defined_type),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        UserDefinedLight::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn r#type(&self) -> &str {
        self.inner.light_type()
    }
}

pub(crate) fn color_from_any(value: &Bound<'_, PyAny>) -> PyResult<Color> {
    required_object::<PyColor>(value, "color input is not of type Color")
        .map(|value| value.inner.clone())
}

#[pyclass(name = "_LightState", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLightState {
    pub(crate) inner: LightState,
}

#[pymethods]
impl PyLightState {
    #[new]
    #[pyo3(signature = (mode, color=None, intensity=None, flashing_off_duration=None, flashing_on_duration=None))]
    fn new(
        mode: &Bound<'_, PyAny>,
        color: Option<&Bound<'_, PyAny>>,
        intensity: Option<&Bound<'_, PyAny>>,
        flashing_off_duration: Option<&Bound<'_, PyAny>>,
        flashing_on_duration: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: LightState::new(
                light_mode_from_any(mode)?,
                color
                    .filter(|value| !value.is_none())
                    .map(color_from_any)
                    .transpose()?,
                intensity.map(numeric_from_any).transpose()?,
                flashing_off_duration.map(numeric_from_any).transpose()?,
                flashing_on_duration.map(numeric_from_any).transpose()?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        LightState::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn mode(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        action_enum_to_py(py, "LightMode", self.inner.mode().raw_name())
    }

    #[getter]
    fn color(&self) -> Option<PyColor> {
        self.inner.color().cloned().map(|inner| PyColor { inner })
    }

    #[getter]
    fn intensity(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.intensity() {
            Some(value) => numeric_to_py(py, value),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn flashing_on_duration(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.flashing_on_duration() {
            Some(value) => numeric_to_py(py, value),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn flashing_off_duration(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.flashing_off_duration() {
            Some(value) => numeric_to_py(py, value),
            None => Ok(py.None()),
        }
    }
}

#[pyclass(name = "AnimationFile", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAnimationFile {
    pub(crate) inner: AnimationFile,
}

#[pymethods]
impl PyAnimationFile {
    #[new]
    #[pyo3(signature = (file, timeOffset=None))]
    fn new(
        file: String,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        timeOffset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AnimationFile::new(file, timeOffset.map(numeric_from_any).transpose()?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        AnimationFile::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn file(&self) -> &str {
        self.inner.file()
    }

    #[getter]
    #[pyo3(name = "timeOffset")]
    fn time_offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.time_offset() {
            Some(value) => numeric_to_py(py, value),
            None => Ok(py.None()),
        }
    }
}

#[pyclass(
    name = "DirectionOfTravelDistribution",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyDirectionOfTravelDistribution {
    pub(crate) inner: DirectionOfTravelDistribution,
}

#[pymethods]
impl PyDirectionOfTravelDistribution {
    #[new]
    fn new(opposite: &Bound<'_, PyAny>, same: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: DirectionOfTravelDistribution::new(
                numeric_from_any(opposite)?,
                numeric_from_any(same)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        DirectionOfTravelDistribution::parse_xml(
            &element_to_xml(element)?,
            state::current_version(),
        )
        .map(|inner| Self { inner })
        .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn opposite(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.opposite())
    }

    #[getter]
    fn same(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.same())
    }
}

#[pyclass(name = "UserDefinedAnimation", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUserDefinedAnimation {
    pub(crate) inner: UserDefinedAnimation,
}

#[pymethods]
impl PyUserDefinedAnimation {
    #[new]
    fn new(user_defined_animation_type: String) -> Self {
        Self {
            inner: UserDefinedAnimation::new(user_defined_animation_type),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        UserDefinedAnimation::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn r#type(&self) -> &str {
        self.inner.animation_type()
    }
}

#[pyclass(name = "UserDefinedComponent", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUserDefinedComponent {
    pub(crate) inner: UserDefinedComponent,
}

#[pymethods]
impl PyUserDefinedComponent {
    #[new]
    fn new(user_defined_component_type: String) -> Self {
        Self {
            inner: UserDefinedComponent::new(user_defined_component_type),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        UserDefinedComponent::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn r#type(&self) -> &str {
        self.inner.component_type()
    }
}

#[pyclass(name = "_VehicleComponent", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVehicleComponent {
    pub(crate) inner: VehicleComponent,
}

#[pymethods]
impl PyVehicleComponent {
    #[new]
    fn new(component_type: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: VehicleComponent::new(vehicle_component_type_from_any(component_type)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        VehicleComponent::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn r#type(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        action_enum_to_py(
            py,
            "VehicleComponentType",
            self.inner.component_type().raw_name(),
        )
    }
}

#[pyclass(name = "_ComponentAnimation", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyComponentAnimation {
    pub(crate) inner: ComponentAnimation,
}

#[pymethods]
impl PyComponentAnimation {
    #[new]
    fn new(component: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Ok(value) = component.extract::<PyRef<'_, PyVehicleComponent>>() {
            return Ok(Self {
                inner: ComponentAnimation::new(value.inner.clone()),
            });
        }
        if let Ok(value) = component.extract::<PyRef<'_, PyUserDefinedComponent>>() {
            return Ok(Self {
                inner: ComponentAnimation::new(value.inner.clone()),
            });
        }
        Err(PyTypeError::new_err(
            "component is not of type _VehicleComponent or UserDefinedComponent",
        ))
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        ComponentAnimation::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn component(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.component() {
            ComponentTarget::Vehicle(value) => Ok(Py::new(
                py,
                PyVehicleComponent {
                    inner: value.clone(),
                },
            )?
            .into_any()),
            ComponentTarget::UserDefined(value) => Ok(Py::new(
                py,
                PyUserDefinedComponent {
                    inner: value.clone(),
                },
            )?
            .into_any()),
        }
    }
}

#[pyclass(name = "PedestrianAnimation", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPedestrianAnimation {
    pub(crate) inner: PedestrianAnimation,
}

#[pymethods]
impl PyPedestrianAnimation {
    #[new]
    #[pyo3(signature = (motion=None, animation=None))]
    fn new(motion: Option<&Bound<'_, PyAny>>, animation: Option<String>) -> PyResult<Self> {
        let motion = motion
            .filter(|value| !value.is_none())
            .map(pedestrian_motion_type_from_any)
            .transpose()?;
        Ok(Self {
            inner: PedestrianAnimation::new(motion, animation),
        })
    }

    fn add_gesture<'py>(
        slf: &Bound<'py, Self>,
        gesture: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_gesture(pedestrian_gesture_from_any(gesture)?);
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        PedestrianAnimation::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn gestures(&self) -> Vec<PyPedestrianGestureType> {
        self.inner
            .gestures()
            .iter()
            .cloned()
            .map(PyPedestrianGestureType::from_inner)
            .collect()
    }

    #[getter]
    fn motion(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.motion() {
            Some(value) => action_enum_to_py(py, "PedestrianMotionType", value.raw_name()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn animation(&self) -> Option<&str> {
        self.inner.user_defined_animation()
    }
}

fn animation_type_to_py(py: Python<'_>, value: AnimationType) -> PyResult<Py<PyAny>> {
    match value {
        AnimationType::AnimationFile(inner) => {
            Ok(Py::new(py, PyAnimationFile { inner })?.into_any())
        }
        AnimationType::UserDefinedAnimation(inner) => {
            Ok(Py::new(py, PyUserDefinedAnimation { inner })?.into_any())
        }
        AnimationType::UserDefinedComponent(inner) => {
            Ok(Py::new(py, PyUserDefinedComponent { inner })?.into_any())
        }
        AnimationType::PedestrianAnimation(inner) => {
            Ok(Py::new(py, PyPedestrianAnimation { inner })?.into_any())
        }
        AnimationType::ComponentAnimation(inner) => {
            Ok(Py::new(py, PyComponentAnimation { inner })?.into_any())
        }
    }
}

#[pyclass(name = "_AnimationTypeFactory", module = "scenariogeneration.xosc")]
pub(crate) struct PyAnimationTypeFactory;

#[pymethods]
impl PyAnimationTypeFactory {
    #[staticmethod]
    fn parse_animationtype(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let animation =
            AnimationType::parse_xml(&element_to_xml(element)?, state::current_version())
                .map_err(map_engine_error)?;
        animation_type_to_py(py, animation)
    }
}

#[pyclass(name = "Monitor", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyMonitor {
    pub(crate) inner: Monitor,
}

#[pymethods]
impl PyMonitor {
    #[new]
    fn new(name: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Monitor::new(name, bool_from_any(value)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        Monitor::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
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
    fn value(&self) -> bool {
        self.inner.value()
    }
}

#[pyclass(name = "MonitorDeclarations", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyMonitorDeclarations {
    pub(crate) inner: MonitorDeclarations,
}

#[pymethods]
impl PyMonitorDeclarations {
    #[new]
    fn new() -> Self {
        Self {
            inner: MonitorDeclarations::new(),
        }
    }

    fn add_monitor<'py>(
        slf: &Bound<'py, Self>,
        monitor: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let monitor =
            required_object::<PyMonitor>(monitor, "{monitor} input is not of type Monitor")?;
        slf.borrow_mut().inner.add_monitor(monitor.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        MonitorDeclarations::parse_xml(&element_to_xml(element)?, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn monitors(&self) -> Vec<PyMonitor> {
        self.inner
            .monitors()
            .iter()
            .cloned()
            .map(|inner| PyMonitor { inner })
            .collect()
    }
}

#[pyclass(name = "CatalogFile", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCatalogFile {
    pub(crate) inner: CatalogFile,
}

impl PyCatalogFile {
    pub(crate) fn from_inner(inner: CatalogFile) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyCatalogFile {
    #[new]
    #[pyo3(signature = (prettyprint=true, encoding="utf-8"))]
    fn new(prettyprint: bool, encoding: &str) -> Self {
        Self {
            inner: CatalogFile::new()
                .with_prettyprint(prettyprint)
                .with_encoding(encoding)
                .with_version(state::current_version()),
        }
    }

    #[pyo3(name = "create_catalog", signature = (filename, catalogtype, description, author, licence=None, creation_date=None, properties=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 method mirrors the public Python signature"
    )]
    fn create_catalog(
        &mut self,
        filename: String,
        catalogtype: String,
        description: String,
        author: String,
        licence: Option<&Bound<'_, PyAny>>,
        creation_date: Option<&Bound<'_, PyAny>>,
        properties: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let license = match licence {
            Some(value) if !value.is_none() => Some(
                required_object::<PyLicense>(value, "license input is not of type License")?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        let creation_date = match creation_date {
            Some(value) if !value.is_none() => {
                if value.hasattr("isoformat")? {
                    Some(value.call_method0("isoformat")?.extract::<String>()?)
                } else {
                    Some(python_string(value)?)
                }
            }
            _ => None,
        };
        let properties = match properties {
            Some(value) if !value.is_none() => Some(
                required_object::<PyProperties>(
                    value,
                    "properties input is not of type Properties",
                )?
                .inner
                .clone(),
            ),
            _ => None,
        };
        self.inner.set_version(state::current_version());
        self.inner
            .create_catalog_with_metadata(
                filename,
                catalogtype,
                description,
                author,
                license,
                creation_date,
                properties,
            )
            .map_err(map_engine_error)
    }

    fn add_to_catalog<'py>(
        slf: &Bound<'py, Self>,
        object: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        if !object.hasattr("get_element")? {
            return Err(PyTypeError::new_err(
                "object input does not provide get_element",
            ));
        }
        let element = object.call_method0("get_element")?;
        let xml = element_to_xml(&element)?;
        let warnings = {
            let mut file = slf.borrow_mut();
            file.inner
                .add_xml_to_catalog(xml, state::current_version())
                .map_err(map_engine_error)?;
            file.inner.take_warnings()
        };
        if !warnings.is_empty() {
            let warnings_module = slf.py().import("warnings")?;
            for warning in warnings {
                warnings_module.call_method1("warn", (warning,))?;
            }
        }
        Ok(slf.clone())
    }

    fn open_catalog(&mut self, filename: String) -> PyResult<()> {
        self.inner.open_catalog(filename).map_err(map_engine_error)
    }

    fn dump(&self) -> PyResult<()> {
        self.inner.dump().map_err(map_engine_error)
    }

    #[getter]
    fn catalog_element(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        if self.inner.catalog_name().is_none() {
            return Ok(py.None());
        }
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        Ok(xml_to_element(py, &xml)?.unbind())
    }

    #[getter]
    fn filename(&self) -> String {
        self.inner
            .filename()
            .map(|path| path.display().to_string())
            .unwrap_or_default()
    }

    #[getter]
    fn prettyprint(&self) -> bool {
        self.inner.prettyprint()
    }

    #[getter]
    fn encoding(&self) -> &str {
        self.inner.encoding()
    }
}

fn creation_date_string(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<String>> {
    match value {
        Some(value) if !value.is_none() => {
            if value.hasattr("isoformat")? {
                Ok(Some(value.call_method0("isoformat")?.extract::<String>()?))
            } else {
                Ok(Some(python_string(value)?))
            }
        }
        _ => Ok(None),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "catalog helper mirrors the Python dump_to_catalog parameters"
)]
pub(crate) fn dump_catalog_entry<T: CatalogEntry>(
    py: Python<'_>,
    entry: &T,
    filename: String,
    catalogtype: String,
    description: String,
    author: String,
    licence: Option<&Bound<'_, PyAny>>,
    creation_date: Option<&Bound<'_, PyAny>>,
    properties: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let license = match licence {
        Some(value) if !value.is_none() => Some(
            required_object::<PyLicense>(value, "license input is not of type License")?
                .inner
                .clone(),
        ),
        _ => None,
    };
    let properties = match properties {
        Some(value) if !value.is_none() => Some(
            required_object::<PyProperties>(value, "properties input is not of type Properties")?
                .inner
                .clone(),
        ),
        _ => None,
    };
    let mut file = CatalogFile::new().with_version(state::current_version());
    file.create_catalog_with_metadata(
        filename,
        catalogtype,
        description,
        author,
        license,
        creation_date_string(creation_date)?,
        properties,
    )
    .map_err(map_engine_error)?;
    file.add_to_catalog(entry).map_err(map_engine_error)?;
    file.dump().map_err(map_engine_error)?;
    let warnings = file.take_warnings();
    if !warnings.is_empty() {
        let warnings_module = py.import("warnings")?;
        for warning in warnings {
            warnings_module.call_method1("warn", (warning,))?;
        }
    }
    Ok(())
}

macro_rules! catalog_dump_bindings {
    ($py:ty) => {
        #[pymethods]
        impl $py {
            #[pyo3(name = "dump_to_catalog", signature = (filename, catalogtype, description, author, licence=None, creation_date=None, properties=None))]
            #[expect(
                clippy::too_many_arguments,
                reason = "PyO3 method mirrors the public Python signature"
            )]
            fn dump_to_catalog(
                &self,
                py: Python<'_>,
                filename: String,
                catalogtype: String,
                description: String,
                author: String,
                licence: Option<&Bound<'_, PyAny>>,
                creation_date: Option<&Bound<'_, PyAny>>,
                properties: Option<&Bound<'_, PyAny>>,
            ) -> PyResult<()> {
                dump_catalog_entry(
                    py,
                    &self.inner,
                    filename,
                    catalogtype,
                    description,
                    author,
                    licence,
                    creation_date,
                    properties,
                )
            }

            #[pyo3(name = "append_to_catalog")]
            fn append_to_catalog(
                &self,
                filename: String,
            ) -> PyResult<()> {
                let mut file = CatalogFile::new();
                file.open_catalog(filename).map_err(map_engine_error)?;
                file.add_to_catalog(&self.inner)
                    .map_err(map_engine_error)?;
                file.dump().map_err(map_engine_error)
            }
        }
    };
}

catalog_dump_bindings!(PyController);
catalog_dump_bindings!(PyVehicle);
catalog_dump_bindings!(PyPedestrian);
catalog_dump_bindings!(PyMiscObject);
catalog_dump_bindings!(PyRoute);
catalog_dump_bindings!(PyTrajectory);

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
    PyCloudState,
    PyFractionalCloudCover,
    PyPrecipitationType,
    PyWetness,
    PyColorType,
    PyPedestrianGestureType,
    PyTimeOfDay,
    PyFog,
    PySun,
    PyPrecipitation,
    PyWind,
    PyWeather,
    PyRoadCondition,
    PyEnvironment,
    PyTargetDistanceSteadyState,
    PyTargetTimeSteadyState,
    PyAbsoluteSpeed,
    PyRelativeSpeedToMaster,
    PyColorRGB,
    PyColorCMYK,
    PyColor,
    PyUserDefinedLight,
    PyLightState,
    PyAnimationFile,
    PyDirectionOfTravelDistribution,
    PyUserDefinedAnimation,
    PyUserDefinedComponent,
    PyVehicleComponent,
    PyComponentAnimation,
    PyPedestrianAnimation,
    PyMonitor,
    PyMonitorDeclarations,
    PyCatalogFile,
);

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCloudState>()?;
    module.add_class::<PyFractionalCloudCover>()?;
    module.add_class::<PyPrecipitationType>()?;
    module.add_class::<PyWetness>()?;
    module.add_class::<PyColorType>()?;
    module.add_class::<PyPedestrianGestureType>()?;
    module.add_class::<PyTimeOfDay>()?;
    module.add_class::<PyFog>()?;
    module.add_class::<PySun>()?;
    module.add_class::<PyPrecipitation>()?;
    module.add_class::<PyWind>()?;
    module.add_class::<PyWeather>()?;
    module.add_class::<PyRoadCondition>()?;
    module.add_class::<PyEnvironment>()?;
    module.add_class::<PyTargetDistanceSteadyState>()?;
    module.add_class::<PyTargetTimeSteadyState>()?;
    module.add_class::<PyAbsoluteSpeed>()?;
    module.add_class::<PyRelativeSpeedToMaster>()?;
    module.add_class::<PyColorRGB>()?;
    module.add_class::<PyColorCMYK>()?;
    module.add_class::<PyColor>()?;
    module.add_class::<PyUserDefinedLight>()?;
    module.add_class::<PyLightState>()?;
    module.add_class::<PyAnimationFile>()?;
    module.add_class::<PyDirectionOfTravelDistribution>()?;
    module.add_class::<PyUserDefinedAnimation>()?;
    module.add_class::<PyUserDefinedComponent>()?;
    module.add_class::<PyVehicleComponent>()?;
    module.add_class::<PyComponentAnimation>()?;
    module.add_class::<PyPedestrianAnimation>()?;
    module.add_class::<PyAnimationTypeFactory>()?;
    module.add_class::<PyMonitor>()?;
    module.add_class::<PyMonitorDeclarations>()?;
    module.add_class::<PyCatalogFile>()?;

    if module.name()? == "scenariogeneration.xosc" {
        let utils = crate::new_submodule(module, "utils")?;
        utils.add_class::<PyCloudState>()?;
        utils.add_class::<PyFractionalCloudCover>()?;
        utils.add_class::<PyPrecipitationType>()?;
        utils.add_class::<PyWetness>()?;
        utils.add_class::<PyColorType>()?;
        utils.add_class::<PyPedestrianGestureType>()?;
        utils.add_class::<PyTimeOfDay>()?;
        utils.add_class::<PyFog>()?;
        utils.add_class::<PySun>()?;
        utils.add_class::<PyPrecipitation>()?;
        utils.add_class::<PyWind>()?;
        utils.add_class::<PyWeather>()?;
        utils.add_class::<PyRoadCondition>()?;
        utils.add_class::<PyEnvironment>()?;
        utils.add_class::<PyTargetDistanceSteadyState>()?;
        utils.add_class::<PyTargetTimeSteadyState>()?;
        utils.add_class::<PyAbsoluteSpeed>()?;
        utils.add_class::<PyRelativeSpeedToMaster>()?;
        utils.add_class::<PyColorRGB>()?;
        utils.add_class::<PyColorCMYK>()?;
        utils.add_class::<PyColor>()?;
        utils.add_class::<PyUserDefinedLight>()?;
        utils.add_class::<PyLightState>()?;
        utils.add_class::<PyAnimationFile>()?;
        utils.add_class::<PyDirectionOfTravelDistribution>()?;
        utils.add_class::<PyUserDefinedAnimation>()?;
        utils.add_class::<PyUserDefinedComponent>()?;
        utils.add_class::<PyVehicleComponent>()?;
        utils.add_class::<PyComponentAnimation>()?;
        utils.add_class::<PyPedestrianAnimation>()?;
        utils.add_class::<PyAnimationTypeFactory>()?;
        utils.add_class::<PyMonitor>()?;
        utils.add_class::<PyMonitorDeclarations>()?;
        utils.add_class::<PyCatalogFile>()?;
        crate::attach_submodule(module, "utils", &utils)?;
    }
    Ok(())
}
