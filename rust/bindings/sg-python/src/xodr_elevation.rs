use std::sync::{Arc, Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};
use sg_engine::xodr::{
    CrossSectionCoefficients, CrossSectionStrip, CrossSectionStripProfile, CrossSectionStripWidth,
    CrossSectionSurface, CrossSectionSurfaceStrips, CrossSectionTOffset, ElevationCalculator,
    ElevationProfile, ElevationType, LateralProfile, Poly3Profile, Road,
};

use crate::impl_xodr_xml_methods;
use crate::map_engine_error;
use crate::xodr_common::{attributes_to_py, write_xml_element, xml_element_to_py};
use crate::xodr_enums::{cross_section_profile_type_from_any, strip_mode_from_any};
use crate::xodr_opendrive::PyRoad;

fn py_error<T>(result: Result<T, sg_engine::Error>) -> PyResult<T> {
    result.map_err(map_engine_error)
}

fn lock_mutex<T>(mutex: &Mutex<T>) -> PyResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE object state is poisoned"))
}

#[pyclass(name = "_Poly3Profile", module = "scenariogeneration.xodr.elevation")]
#[derive(Clone)]
pub(crate) struct PyPoly3Profile {
    pub(crate) inner: Poly3Profile,
}

#[pymethods]
impl PyPoly3Profile {
    #[new]
    #[pyo3(signature = (s, a, b, c, d, t=None, elevation_type="elevation"))]
    fn new(
        s: f64,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        t: Option<f64>,
        elevation_type: &str,
    ) -> PyResult<Self> {
        let elevation_type = ElevationType::parse(elevation_type).map_err(map_engine_error)?;
        Ok(Self {
            inner: Poly3Profile::new(s, a, b, c, d, t, elevation_type),
        })
    }

    fn eval_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.inner.eval_at_s(s))
    }

    fn eval_t_at_s(&self, s: f64, t: f64) -> PyResult<f64> {
        py_error(self.inner.eval_t_at_s(s, t))
    }

    fn eval_derivative_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.inner.eval_derivative_at_s(s))
    }

    #[getter]
    fn elevation_type(&self) -> &'static str {
        self.inner.elevation_type().as_str()
    }

    #[getter]
    fn s(&self) -> f64 {
        self.inner.s()
    }

    #[getter]
    fn a(&self) -> f64 {
        self.inner.a()
    }

    #[getter]
    fn b(&self) -> f64 {
        self.inner.b()
    }

    #[getter]
    fn c(&self) -> f64 {
        self.inner.c()
    }

    #[getter]
    fn d(&self) -> f64 {
        self.inner.d()
    }

    #[getter]
    fn t(&self) -> Option<f64> {
        self.inner.t()
    }

    #[setter(elevation_type)]
    fn set_elevation_type(&mut self, value: &str) -> PyResult<()> {
        self.inner
            .set_elevation_type(ElevationType::parse(value).map_err(map_engine_error)?);
        Ok(())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        attributes_to_py(py, &self.inner.attributes())
    }

    #[pyo3(signature = (elementname=None))]
    fn get_element<'py>(
        &self,
        py: Python<'py>,
        elementname: Option<&str>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.inner.to_element(elementname))?;
        xml_element_to_py(py, &element)
    }

    #[pyo3(signature = (filename, prettyprint=true, elementname=None))]
    fn write_xml(
        &self,
        filename: String,
        prettyprint: bool,
        elementname: Option<&str>,
    ) -> PyResult<()> {
        write_xml_element(
            &py_error(self.inner.to_element(elementname))?,
            &filename,
            prettyprint,
        )
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[derive(Clone)]
enum ElevationBacking {
    Owned(Arc<Mutex<ElevationProfile>>),
    Road(Arc<Mutex<Road>>),
}

#[pyclass(name = "ElevationProfile", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyElevationProfile {
    backing: ElevationBacking,
}

impl PyElevationProfile {
    pub(crate) fn from_inner(inner: ElevationProfile) -> Self {
        Self {
            backing: ElevationBacking::Owned(Arc::new(Mutex::new(inner))),
        }
    }

    pub(crate) fn from_road(road: Arc<Mutex<Road>>) -> Self {
        Self {
            backing: ElevationBacking::Road(road),
        }
    }

    fn snapshot(&self) -> PyResult<ElevationProfile> {
        match &self.backing {
            ElevationBacking::Owned(profile) => Ok(lock_mutex(profile)?.clone()),
            ElevationBacking::Road(road) => Ok(lock_mutex(road)?.elevation_profile().clone()),
        }
    }

    fn with_mut<R>(
        &self,
        operation: impl FnOnce(&mut ElevationProfile) -> PyResult<R>,
    ) -> PyResult<R> {
        match &self.backing {
            ElevationBacking::Owned(profile) => {
                let mut guard = lock_mutex(profile)?;
                operation(&mut guard)
            }
            ElevationBacking::Road(road) => {
                let mut guard = lock_mutex(road)?;
                operation(guard.elevation_profile_mut())
            }
        }
    }
}

#[pymethods]
impl PyElevationProfile {
    #[new]
    fn new() -> Self {
        Self::from_inner(ElevationProfile::new())
    }

    fn add_elevation<'py>(
        slf: &Bound<'py, Self>,
        elevation: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let elevation = elevation
            .extract::<PyRef<'_, PyPoly3Profile>>()
            .map_err(|_| PyTypeError::new_err("elevation is not of type _Poly3Profile"))?
            .inner
            .clone();
        slf.borrow().with_mut(|profile| {
            profile.add_elevation(elevation);
            Ok(())
        })?;
        Ok(slf.clone())
    }

    fn eval_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.snapshot()?.eval_at_s(s))
    }

    fn eval_derivative_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.snapshot()?.eval_derivative_at_s(s))
    }

    #[getter]
    fn elevations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .elevations()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyPoly3Profile { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }
}

#[pymethods]
impl PyElevationProfile {
    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot()?.to_element())?;
        xml_element_to_py(py, &element)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let element = py_error(self.snapshot()?.to_element())?;
        attributes_to_py(py, element.attributes())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(
            &py_error(self.snapshot()?.to_element())?,
            &filename,
            prettyprint,
        )
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.snapshot()
            .ok()
            .zip(other.snapshot().ok())
            .map(|(left, right)| left == right)
            .unwrap_or(false)
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, crate::xodr_utils::PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|profile| {
            profile.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }
}

#[derive(Clone)]
enum LateralBacking {
    Owned(Arc<Mutex<LateralProfile>>),
    Road(Arc<Mutex<Road>>),
}

#[pyclass(name = "LateralProfile", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLateralProfile {
    backing: LateralBacking,
}

impl PyLateralProfile {
    pub(crate) fn from_inner(inner: LateralProfile) -> Self {
        Self {
            backing: LateralBacking::Owned(Arc::new(Mutex::new(inner))),
        }
    }

    pub(crate) fn from_road(road: Arc<Mutex<Road>>) -> Self {
        Self {
            backing: LateralBacking::Road(road),
        }
    }

    fn snapshot(&self) -> PyResult<LateralProfile> {
        match &self.backing {
            LateralBacking::Owned(profile) => Ok(lock_mutex(profile)?.clone()),
            LateralBacking::Road(road) => Ok(lock_mutex(road)?.lateral_profile().clone()),
        }
    }

    fn with_mut<R>(
        &self,
        operation: impl FnOnce(&mut LateralProfile) -> PyResult<R>,
    ) -> PyResult<R> {
        match &self.backing {
            LateralBacking::Owned(profile) => {
                let mut guard = lock_mutex(profile)?;
                operation(&mut guard)
            }
            LateralBacking::Road(road) => {
                let mut guard = lock_mutex(road)?;
                operation(guard.lateral_profile_mut())
            }
        }
    }
}

#[pymethods]
impl PyLateralProfile {
    #[new]
    fn new() -> Self {
        Self::from_inner(LateralProfile::new())
    }

    fn add_shape<'py>(
        slf: &Bound<'py, Self>,
        profile: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let profile = profile
            .extract::<PyRef<'_, PyPoly3Profile>>()
            .map_err(|_| PyTypeError::new_err("profile is not of type _Poly3Profile"))?
            .inner
            .clone();
        slf.borrow()
            .with_mut(|lateral| py_error(lateral.add_shape(profile)).map(|_| ()))?;
        Ok(slf.clone())
    }

    fn add_superelevation<'py>(
        slf: &Bound<'py, Self>,
        profile: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let profile = profile
            .extract::<PyRef<'_, PyPoly3Profile>>()
            .map_err(|_| PyTypeError::new_err("profile is not of type _Poly3Profile"))?
            .inner
            .clone();
        slf.borrow()
            .with_mut(|lateral| py_error(lateral.add_superelevation(profile)).map(|_| ()))?;
        Ok(slf.clone())
    }

    fn set_cross_section_surface<'py>(
        slf: &Bound<'py, Self>,
        surface: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let surface = surface
            .extract::<PyRef<'_, PyCrossSectionSurface>>()
            .map_err(|_| PyTypeError::new_err("surface is not of type CrossSectionSurface"))?
            .inner
            .clone();
        slf.borrow()
            .with_mut(|lateral| py_error(lateral.set_cross_section_surface(surface)).map(|_| ()))?;
        Ok(slf.clone())
    }

    fn eval_superelevation_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.snapshot()?.eval_superelevation_at_s(s))
    }

    fn eval_t_superelevation_at_s(&self, s: f64, t: f64) -> PyResult<f64> {
        py_error(self.snapshot()?.eval_t_superelevation_at_s(s, t))
    }

    fn eval_superelevation_derivative_at_s(&self, s: f64) -> PyResult<f64> {
        py_error(self.snapshot()?.eval_superelevation_derivative_at_s(s))
    }

    #[getter]
    fn cross_section_surface(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.snapshot()?.cross_section_surface().cloned() {
            Some(surface) => Ok(Py::new(
                py,
                PyCrossSectionSurface {
                    inner: surface.clone(),
                },
            )?
            .into_any()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn superelevations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .superelevations()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyPoly3Profile { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn shapes(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .shapes()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyPoly3Profile { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }
}

#[pymethods]
impl PyLateralProfile {
    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot()?.to_element())?;
        xml_element_to_py(py, &element)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let element = py_error(self.snapshot()?.to_element())?;
        attributes_to_py(py, element.attributes())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(
            &py_error(self.snapshot()?.to_element())?,
            &filename,
            prettyprint,
        )
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.snapshot()
            .ok()
            .zip(other.snapshot().ok())
            .map(|(left, right)| left == right)
            .unwrap_or(false)
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, crate::xodr_utils::PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|profile| {
            profile.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }
}

#[pyclass(name = "CrossSectionCoefficients", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionCoefficients {
    pub(crate) inner: CrossSectionCoefficients,
}

#[pymethods]
impl PyCrossSectionCoefficients {
    #[new]
    #[pyo3(signature = (a, b, c, d, s=None))]
    fn new(
        a: &Bound<'_, PyAny>,
        b: &Bound<'_, PyAny>,
        c: &Bound<'_, PyAny>,
        d: &Bound<'_, PyAny>,
        s: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let number = |value: &Bound<'_, PyAny>| -> PyResult<(f64, String)> {
            Ok((
                value.extract::<f64>()?,
                crate::xosc_parameters::python_string(value)?,
            ))
        };
        let (a_value, a_text) = number(a)?;
        let (b_value, b_text) = number(b)?;
        let (c_value, c_text) = number(c)?;
        let (d_value, d_text) = number(d)?;
        let (s_value, s_text) = match s.filter(|value| !value.is_none()) {
            Some(value) => number(value)?,
            None => (0.0, "0".to_owned()),
        };
        Ok(Self {
            inner: py_error(CrossSectionCoefficients::new(
                a_value, b_value, c_value, d_value, s_value,
            ))?
            .with_attribute_texts(
                Some(a_text),
                Some(b_text),
                Some(c_text),
                Some(d_text),
                Some(s_text),
            ),
        })
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionCoefficients,
    CrossSectionCoefficients,
    |inner: &CrossSectionCoefficients| Ok(inner.to_element()),
    |left: &CrossSectionCoefficients, right: &CrossSectionCoefficients| left == right
);

#[pyclass(name = "CrossSectionStripProfile", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionStripProfile {
    pub(crate) inner: CrossSectionStripProfile,
}

#[pymethods]
impl PyCrossSectionStripProfile {
    #[new]
    fn new(profile_type: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: CrossSectionStripProfile::new(cross_section_profile_type_from_any(
                profile_type,
            )?),
        })
    }

    fn add_coefficients<'py>(
        slf: &Bound<'py, Self>,
        coefficients: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let coefficients = coefficients
            .extract::<PyRef<'_, PyCrossSectionCoefficients>>()
            .map_err(|_| {
                PyTypeError::new_err("coefficients is not of type CrossSectionCoefficients")
            })?
            .inner
            .clone();
        slf.borrow_mut().inner.add_coefficients(coefficients);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionStripProfile,
    CrossSectionStripProfile,
    |inner: &CrossSectionStripProfile| inner.to_element(),
    |left: &CrossSectionStripProfile, right: &CrossSectionStripProfile| left == right
);

#[pyclass(name = "CrossSectionStripWidth", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionStripWidth {
    pub(crate) inner: CrossSectionStripWidth,
}

#[pymethods]
impl PyCrossSectionStripWidth {
    #[new]
    fn new() -> Self {
        Self {
            inner: CrossSectionStripWidth::new(),
        }
    }

    fn add_coefficients<'py>(
        slf: &Bound<'py, Self>,
        coefficients: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let coefficients = coefficients
            .extract::<PyRef<'_, PyCrossSectionCoefficients>>()
            .map_err(|_| {
                PyTypeError::new_err("coefficients is not of type CrossSectionCoefficients")
            })?
            .inner
            .clone();
        slf.borrow_mut().inner.add_coefficients(coefficients);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionStripWidth,
    CrossSectionStripWidth,
    |inner: &CrossSectionStripWidth| inner.to_element(),
    |left: &CrossSectionStripWidth, right: &CrossSectionStripWidth| left == right
);

#[pyclass(name = "CrossSectionTOffset", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionTOffset {
    pub(crate) inner: CrossSectionTOffset,
}

#[pymethods]
impl PyCrossSectionTOffset {
    #[new]
    fn new() -> Self {
        Self {
            inner: CrossSectionTOffset::new(),
        }
    }

    fn add_coefficients<'py>(
        slf: &Bound<'py, Self>,
        coefficients: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let coefficients = coefficients
            .extract::<PyRef<'_, PyCrossSectionCoefficients>>()
            .map_err(|_| {
                PyTypeError::new_err("coefficients is not of type CrossSectionCoefficients")
            })?
            .inner
            .clone();
        slf.borrow_mut().inner.add_coefficients(coefficients);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionTOffset,
    CrossSectionTOffset,
    |inner: &CrossSectionTOffset| inner.to_element(),
    |left: &CrossSectionTOffset, right: &CrossSectionTOffset| left == right
);

#[pyclass(name = "CrossSectionStrip", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionStrip {
    pub(crate) inner: CrossSectionStrip,
}

#[pymethods]
impl PyCrossSectionStrip {
    #[new]
    #[pyo3(signature = (width=None, profile=None, id=1, mode=None))]
    fn new(
        width: Option<&Bound<'_, PyAny>>,
        profile: Option<&Bound<'_, PyAny>>,
        id: i32,
        mode: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let width = match width.filter(|value| !value.is_none()) {
            Some(width) => Some(
                width
                    .extract::<PyRef<'_, PyCrossSectionStripWidth>>()
                    .map_err(|_| {
                        PyTypeError::new_err("width is not of type CrossSectionStripWidth")
                    })?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        let profile = match profile.filter(|value| !value.is_none()) {
            Some(profile) => Some(
                profile
                    .extract::<PyRef<'_, PyCrossSectionStripProfile>>()
                    .map_err(|_| {
                        PyTypeError::new_err("profile is not of type CrossSectionStripProfile")
                    })?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        let mode = match mode.filter(|value| !value.is_none()) {
            Some(value) => Some(strip_mode_from_any(value)?),
            None => None,
        };
        Ok(Self {
            inner: py_error(CrossSectionStrip::new(width, profile, id, mode))?,
        })
    }

    fn add_profile<'py>(
        slf: &Bound<'py, Self>,
        profile: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let profile = profile
            .extract::<PyRef<'_, PyCrossSectionStripProfile>>()
            .map_err(|_| PyTypeError::new_err("profile is not of type CrossSectionStripProfile"))?
            .inner
            .clone();
        py_error(slf.borrow_mut().inner.add_profile(profile))?;
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionStrip,
    CrossSectionStrip,
    |inner: &CrossSectionStrip| inner.to_element(),
    |left: &CrossSectionStrip, right: &CrossSectionStrip| left == right
);

#[pyclass(name = "CrossSectionSurfaceStrips", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionSurfaceStrips {
    pub(crate) inner: CrossSectionSurfaceStrips,
}

#[pymethods]
impl PyCrossSectionSurfaceStrips {
    #[new]
    fn new() -> Self {
        Self {
            inner: CrossSectionSurfaceStrips::new(),
        }
    }

    fn add_strip<'py>(
        slf: &Bound<'py, Self>,
        strip: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let strip = strip
            .extract::<PyRef<'_, PyCrossSectionStrip>>()
            .map_err(|_| PyTypeError::new_err("strip is not of type CrossSectionStrip"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_strip(strip);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionSurfaceStrips,
    CrossSectionSurfaceStrips,
    |inner: &CrossSectionSurfaceStrips| inner.to_element(),
    |left: &CrossSectionSurfaceStrips, right: &CrossSectionSurfaceStrips| left == right
);

#[pyclass(name = "CrossSectionSurface", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossSectionSurface {
    pub(crate) inner: CrossSectionSurface,
}

#[pymethods]
impl PyCrossSectionSurface {
    #[new]
    #[pyo3(signature = (surface_strips, t_offset=None))]
    fn new(
        surface_strips: &Bound<'_, PyAny>,
        t_offset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let strips = surface_strips
            .extract::<PyRef<'_, PyCrossSectionSurfaceStrips>>()
            .map_err(|_| {
                PyTypeError::new_err("surface_strips is not of type CrossSectionSurfaceStrips")
            })?
            .inner
            .clone();
        let mut surface = CrossSectionSurface::new(strips);
        if let Some(t_offset) = t_offset.filter(|value| !value.is_none()) {
            surface = surface.with_t_offset(
                t_offset
                    .extract::<PyRef<'_, PyCrossSectionTOffset>>()
                    .map_err(|_| {
                        PyTypeError::new_err("t_offset is not of type CrossSectionTOffset")
                    })?
                    .inner
                    .clone(),
            );
        }
        Ok(Self { inner: surface })
    }
}

impl_xodr_xml_methods!(
    PyCrossSectionSurface,
    CrossSectionSurface,
    |inner: &CrossSectionSurface| inner.to_element(),
    |left: &CrossSectionSurface, right: &CrossSectionSurface| left == right
);

#[pyclass(name = "ElevationCalculator", module = "scenariogeneration.xodr")]
pub(crate) struct PyElevationCalculator {
    main: Py<PyRoad>,
    core: ElevationCalculator,
}

impl PyElevationCalculator {
    fn commit_main(&self, py: Python<'_>) -> PyResult<()> {
        let inner = self.main.bind(py).borrow().inner.clone();
        let mut guard = lock_mutex(&inner)?;
        *guard = self.core.main_road().clone();
        Ok(())
    }
}

#[pymethods]
impl PyElevationCalculator {
    #[new]
    fn new(py: Python<'_>, main_road: &Bound<'_, PyAny>) -> PyResult<Self> {
        let main = main_road
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("main_road is not of type Road"))?;
        let road = main.bind(py).borrow().snapshot(py)?;
        Ok(Self {
            core: ElevationCalculator::new(&road),
            main,
        })
    }

    fn add_successor(&mut self, py: Python<'_>, successor_road: &Bound<'_, PyAny>) -> PyResult<()> {
        let road = successor_road
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("successor_road is not of type Road"))?;
        let road = road.bind(py).borrow().snapshot(py)?;
        self.core.add_successor(&road).map_err(map_engine_error)
    }

    fn add_predecessor(
        &mut self,
        py: Python<'_>,
        predecessor_road: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let road = predecessor_road
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("predecessor_road is not of type Road"))?;
        let road = road.bind(py).borrow().snapshot(py)?;
        self.core.add_predecessor(&road).map_err(map_engine_error)
    }

    fn create_profile(&mut self, py: Python<'_>, domain: &str) -> PyResult<()> {
        self.core.create_profile(domain).map_err(map_engine_error)?;
        self.commit_main(py)
    }

    fn set_zero_elevation(&mut self, py: Python<'_>) -> PyResult<()> {
        self.core.set_zero_elevation();
        self.commit_main(py)
    }

    #[getter]
    fn main_road(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn _super_elevation_needed(&self) -> bool {
        self.core.super_elevation_needed()
    }

    #[getter]
    fn _elevation_needed(&self) -> bool {
        self.core.elevation_needed()
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyPoly3Profile>()?;
    module.add_class::<PyElevationProfile>()?;
    module.add_class::<PyLateralProfile>()?;
    module.add_class::<PyCrossSectionCoefficients>()?;
    module.add_class::<PyCrossSectionStripProfile>()?;
    module.add_class::<PyCrossSectionStripWidth>()?;
    module.add_class::<PyCrossSectionTOffset>()?;
    module.add_class::<PyCrossSectionStrip>()?;
    module.add_class::<PyCrossSectionSurfaceStrips>()?;
    module.add_class::<PyCrossSectionSurface>()?;
    module.add_class::<PyElevationCalculator>()?;
    Ok(())
}
