use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::{
    DynamicsDimension, DynamicsShapes, FollowingMode, Orientation, ReferenceContext,
    TransitionDynamics,
};

use crate::state;
use crate::xosc_entities::numeric_from_any;
use crate::xosc_parameters::{attributes_to_dict, emit_warnings, enum_fallback_type_error};
use crate::{element_to_xml, map_engine_error, xml_to_element};

macro_rules! py_simple_enum {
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
                    Self {
                        inner: <$core>::$ctor(),
                    }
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

py_simple_enum!(
    PyDynamicsDimension,
    DynamicsDimension,
    "DynamicsDimension",
    [
        (rate, "rate", rate),
        (time, "time", time),
        (distance, "distance", distance),
    ]
);
py_simple_enum!(
    PyDynamicsShapes,
    DynamicsShapes,
    "DynamicsShapes",
    [
        (linear, "linear", linear),
        (cubic, "cubic", cubic),
        (sinusoidal, "sinusoidal", sinusoidal),
        (step, "step", step),
    ]
);
py_simple_enum!(
    PyFollowingMode,
    FollowingMode,
    "FollowingMode",
    [(position, "position", position), (follow, "follow", follow)]
);
py_simple_enum!(
    PyReferenceContext,
    ReferenceContext,
    "ReferenceContext",
    [
        (relative, "relative", relative),
        (absolute, "absolute", absolute)
    ]
);

#[pyclass(name = "Orientation", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyOrientation {
    inner: Orientation,
}

impl PyOrientation {
    pub(crate) fn from_inner(inner: Orientation) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyOrientation {
    #[new]
    #[pyo3(signature = (h=None, p=None, r=None, reference=None))]
    fn new(
        h: Option<&Bound<'_, PyAny>>,
        p: Option<&Bound<'_, PyAny>>,
        r: Option<&Bound<'_, PyAny>>,
        reference: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Orientation::new(
                optional_numeric(h)?,
                optional_numeric(p)?,
                optional_numeric(r)?,
                reference.map(reference_context_from_any).transpose()?,
            ),
        })
    }

    fn is_filled(&self) -> bool {
        self.inner.is_filled()
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Orientation::parse_xml(&xml)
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

pub(crate) fn orientation_from_any(value: &Bound<'_, PyAny>) -> PyResult<Orientation> {
    if let Ok(value) = value.extract::<PyRef<'_, PyOrientation>>() {
        return Ok(value.inner.clone());
    }
    Err(pyo3::exceptions::PyTypeError::new_err(
        "input orientation is not of type Orientation",
    ))
}

#[pyclass(name = "TransitionDynamics", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTransitionDynamics {
    pub(crate) inner: TransitionDynamics,
}

#[pymethods]
impl PyTransitionDynamics {
    #[new]
    #[pyo3(signature = (shape, dimension, value, following_mode=None))]
    fn new(
        shape: &Bound<'_, PyAny>,
        dimension: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
        following_mode: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TransitionDynamics::new(
                dynamics_shape_from_any(shape)?,
                dynamics_dimension_from_any(dimension)?,
                numeric_from_any(value)?,
                following_mode.map(following_mode_from_any).transpose()?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TransitionDynamics::parse_xml(&xml)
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

    #[pyo3(signature = (name="TransitionDynamics"))]
    fn get_element<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml_named(name, state::current_version())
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

fn optional_numeric(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<Option<sg_engine::xosc::NumericValue>> {
    value.map(numeric_from_any).transpose()
}

pub(crate) fn dynamics_shape_from_any(value: &Bound<'_, PyAny>) -> PyResult<DynamicsShapes> {
    if let Ok(value) = value.extract::<PyRef<'_, PyDynamicsShapes>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return DynamicsShapes::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "DynamicsShapes")
}

pub(crate) fn dynamics_dimension_from_any(value: &Bound<'_, PyAny>) -> PyResult<DynamicsDimension> {
    if let Ok(value) = value.extract::<PyRef<'_, PyDynamicsDimension>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return DynamicsDimension::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "DynamicsDimension")
}

pub(crate) fn following_mode_from_any(value: &Bound<'_, PyAny>) -> PyResult<FollowingMode> {
    if let Ok(value) = value.extract::<PyRef<'_, PyFollowingMode>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return FollowingMode::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "FollowingMode")
}

pub(crate) fn reference_context_from_any(value: &Bound<'_, PyAny>) -> PyResult<ReferenceContext> {
    if let Ok(value) = value.extract::<PyRef<'_, PyReferenceContext>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ReferenceContext::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ReferenceContext")
}

impl_sg_version_methods!(
    PyDynamicsDimension,
    PyDynamicsShapes,
    PyFollowingMode,
    PyReferenceContext,
    PyOrientation,
    PyTransitionDynamics,
);
