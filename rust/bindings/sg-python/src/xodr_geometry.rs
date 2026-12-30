use std::sync::{Arc, Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::PyModule;
use sg_engine::xodr::{
    AdjustablePlanview, Arc as OdrArc, Geometry, GeometryType, Line, ParamPoly3, PlanView, Road,
    RoadMark, Spiral,
};

use crate::xodr_common::{attributes_to_py, write_xml_element, xml_element_to_py};
use crate::xodr_enums::road_mark_type_from_any;
use crate::{
    NotEnoughInputArguments, ToManyOptionalArguments, impl_xodr_base_methods,
    impl_xodr_xml_methods, map_engine_error,
};

fn lock_mutex<T>(mutex: &Mutex<T>) -> PyResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE object state is poisoned"))
}

fn to_geometry_result<T>(result: Result<T, sg_engine::Error>) -> PyResult<T> {
    result.map_err(map_engine_error)
}

pub(crate) fn geometry_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<GeometryType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyLine>>() {
        return Ok(value.inner.clone().into());
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyArc>>() {
        return Ok(value.inner.clone().into());
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyParamPoly3>>() {
        return Ok(value.inner.clone().into());
    }
    if let Ok(value) = value.extract::<PyRef<'_, PySpiral>>() {
        return Ok(value.inner.clone().into());
    }
    Err(PyTypeError::new_err(
        "geometry input is not a valid OpenDRIVE geometry",
    ))
}

#[pyclass(name = "Line", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLine {
    pub(crate) inner: Line,
    pub(crate) length_text: String,
}

#[pymethods]
impl PyLine {
    #[new]
    fn new(length: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Line::new(length.extract::<f64>()?),
            length_text: crate::xosc_parameters::python_string(length)?,
        })
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_end_data(x, y, h)
    }

    fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_start_data(end_x, end_y, end_h)
    }
}

impl_xodr_xml_methods!(
    PyLine,
    Line,
    |inner: &Line| Ok(inner.to_element()),
    |left: &Line, right: &Line| left == right
);
impl_xodr_base_methods!(PyLine);

#[pyclass(name = "Arc", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyArc {
    pub(crate) inner: OdrArc,
}

#[pymethods]
impl PyArc {
    #[new]
    #[pyo3(signature = (curvature, length=None, angle=None))]
    fn new(curvature: f64, length: Option<f64>, angle: Option<f64>) -> PyResult<Self> {
        let inner = match (length, angle) {
            (None, None) => {
                return Err(NotEnoughInputArguments::new_err(
                    "neither length nor angle defined, for arc",
                ));
            }
            (Some(_), Some(_)) => {
                return Err(ToManyOptionalArguments::new_err(
                    "both length and angle set, only one is requiered",
                ));
            }
            (Some(length), None) => OdrArc::from_length(curvature, length),
            (None, Some(angle)) => OdrArc::from_angle(curvature, angle),
        }
        .map_err(map_engine_error)?;
        Ok(Self { inner })
    }

    #[getter]
    fn curvature(&self) -> f64 {
        self.inner.curvature()
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    #[getter]
    fn angle(&self) -> f64 {
        self.inner.angle()
    }

    fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_end_data(x, y, h)
    }

    fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_start_data(end_x, end_y, end_h)
    }
}

impl_xodr_xml_methods!(
    PyArc,
    OdrArc,
    |inner: &OdrArc| Ok(inner.to_element()),
    |left: &OdrArc, right: &OdrArc| left == right
);
impl_xodr_base_methods!(PyArc);

#[pyclass(name = "ParamPoly3", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyParamPoly3 {
    pub(crate) inner: ParamPoly3,
}

#[pymethods]
impl PyParamPoly3 {
    #[new]
    #[pyo3(signature = (au, bu, cu, du, av, bv, cv, dv, prange="normalized", length=None))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        au: f64,
        bu: f64,
        cu: f64,
        du: f64,
        av: f64,
        bv: f64,
        cv: f64,
        dv: f64,
        prange: &str,
        length: Option<f64>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ParamPoly3::new(au, bu, cu, du, av, bv, cv, dv, prange, length)
                .map_err(map_engine_error)?,
        })
    }

    #[getter]
    fn prange(&self) -> &str {
        self.inner.prange()
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    fn get_end_data(&mut self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_end_data(x, y, h)
    }

    fn get_start_data(&mut self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_start_data(end_x, end_y, end_h)
    }
}

impl_xodr_xml_methods!(
    PyParamPoly3,
    ParamPoly3,
    |inner: &ParamPoly3| Ok(inner.to_element()),
    |left: &ParamPoly3, right: &ParamPoly3| left == right
);
impl_xodr_base_methods!(PyParamPoly3);

#[pyclass(name = "Spiral", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySpiral {
    pub(crate) inner: Spiral,
}

#[pymethods]
impl PySpiral {
    #[new]
    #[pyo3(signature = (curvstart, curvend, length=None, angle=None, cdot=None))]
    fn new(
        curvstart: f64,
        curvend: f64,
        length: Option<f64>,
        angle: Option<f64>,
        cdot: Option<f64>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Spiral::new(curvstart, curvend, length, angle, cdot)
                .map_err(map_engine_error)?,
        })
    }

    #[getter]
    fn curvstart(&self) -> f64 {
        self.inner.curvstart()
    }

    #[getter]
    fn curvend(&self) -> f64 {
        self.inner.curvend()
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_end_data(x, y, h)
    }

    fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        self.inner.get_start_data(end_x, end_y, end_h)
    }
}

impl_xodr_xml_methods!(
    PySpiral,
    Spiral,
    |inner: &Spiral| Ok(inner.to_element()),
    |left: &Spiral, right: &Spiral| left == right
);
impl_xodr_base_methods!(PySpiral);

#[pyclass(name = "_Geometry", module = "scenariogeneration.xodr.geometry")]
#[derive(Clone)]
pub(crate) struct PyGeometry {
    pub(crate) inner: Geometry,
}

#[pymethods]
impl PyGeometry {
    #[new]
    fn new(s: f64, x: f64, y: f64, heading: f64, geom_type: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Geometry::new(s, x, y, heading, geometry_type_from_any(geom_type)?),
        })
    }

    #[getter]
    fn s(&self) -> Option<f64> {
        self.inner.s()
    }

    #[getter]
    fn x(&self) -> f64 {
        self.inner.x()
    }

    #[getter]
    fn y(&self) -> f64 {
        self.inner.y()
    }

    #[getter]
    fn heading(&self) -> f64 {
        self.inner.heading()
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    fn set_s(&mut self, s: f64) {
        self.inner.set_s(s);
    }

    fn get_end_data(&mut self) -> (f64, f64, f64, f64) {
        self.inner.get_end_data()
    }

    fn get_start_data(&mut self) -> (f64, f64, f64, f64) {
        self.inner.get_start_data()
    }
}

impl_xodr_xml_methods!(
    PyGeometry,
    Geometry,
    |inner: &Geometry| Ok(inner.to_element()),
    |left: &Geometry, right: &Geometry| left == right
);
impl_xodr_base_methods!(PyGeometry);

#[derive(Clone)]
enum PlanViewBacking {
    Owned(Arc<Mutex<PlanView>>),
    Road(Arc<Mutex<Road>>),
}

#[pyclass(name = "PlanView", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyPlanView {
    backing: PlanViewBacking,
}

impl PyPlanView {
    pub(crate) fn from_inner(inner: PlanView) -> Self {
        Self {
            backing: PlanViewBacking::Owned(Arc::new(Mutex::new(inner))),
        }
    }

    pub(crate) fn from_road(road: Arc<Mutex<Road>>) -> Self {
        Self {
            backing: PlanViewBacking::Road(road),
        }
    }

    pub(crate) fn snapshot(&self) -> PyResult<PlanView> {
        match &self.backing {
            PlanViewBacking::Owned(planview) => Ok(lock_mutex(planview)?.clone()),
            PlanViewBacking::Road(road) => Ok(lock_mutex(road)?.planview().clone()),
        }
    }

    fn with_mut<R>(&self, operation: impl FnOnce(&mut PlanView) -> PyResult<R>) -> PyResult<R> {
        match &self.backing {
            PlanViewBacking::Owned(planview) => {
                let mut guard = lock_mutex(planview)?;
                operation(&mut guard)
            }
            PlanViewBacking::Road(road) => {
                let mut guard = lock_mutex(road)?;
                operation(guard.planview_mut())
            }
        }
    }
}

#[pymethods]
impl PyPlanView {
    #[new]
    #[pyo3(signature = (x_start=None, y_start=None, h_start=None))]
    fn new(x_start: Option<f64>, y_start: Option<f64>, h_start: Option<f64>) -> PyResult<Self> {
        let mut planview = PlanView::new();
        match (x_start, y_start, h_start) {
            (Some(x), Some(y), Some(h)) => planview.set_start_point(x, y, h),
            (None, None, None) => {}
            _ => {
                return Err(NotEnoughInputArguments::new_err(
                    "If a start position is wanted for the PlanView, all inputs must be used.",
                ));
            }
        }
        Ok(Self::from_inner(planview))
    }

    #[pyo3(signature = (geom, heading=None))]
    fn add_geometry<'py>(
        slf: &Bound<'py, Self>,
        geom: &Bound<'_, PyAny>,
        heading: Option<f64>,
    ) -> PyResult<Bound<'py, Self>> {
        let geom = geometry_type_from_any(geom)?;
        slf.borrow().with_mut(|planview| {
            to_geometry_result(planview.add_geometry(geom, heading).map(|_| ()))
        })?;
        Ok(slf.clone())
    }

    #[pyo3(signature = (geom, x_start, y_start, h_start, s=None))]
    fn add_fixed_geometry<'py>(
        slf: &Bound<'py, Self>,
        geom: &Bound<'_, PyAny>,
        x_start: f64,
        y_start: f64,
        h_start: f64,
        s: Option<f64>,
    ) -> PyResult<Bound<'py, Self>> {
        let geom = geometry_type_from_any(geom)?;
        slf.borrow().with_mut(|planview| {
            to_geometry_result(
                planview
                    .add_fixed_geometry(geom, x_start, y_start, h_start, s)
                    .map(|_| ()),
            )
        })?;
        Ok(slf.clone())
    }

    #[pyo3(signature = (x_start=0.0, y_start=0.0, h_start=0.0))]
    fn set_start_point(&self, x_start: f64, y_start: f64, h_start: f64) -> PyResult<()> {
        self.with_mut(|planview| {
            planview.set_start_point(x_start, y_start, h_start);
            Ok(())
        })
    }

    fn get_start_point(&self) -> PyResult<(Option<f64>, Option<f64>, Option<f64>)> {
        Ok(self.snapshot()?.get_start_point())
    }

    fn get_end_point(&self) -> PyResult<(Option<f64>, Option<f64>, Option<f64>)> {
        Ok(self.snapshot()?.get_end_point())
    }

    #[pyo3(signature = (from_end=false))]
    fn adjust_geometries(&self, from_end: bool) -> PyResult<()> {
        self.with_mut(|planview| {
            planview.adjust_geometries(from_end);
            Ok(())
        })
    }

    fn get_total_length(&self) -> PyResult<f64> {
        Ok(self.snapshot()?.get_total_length())
    }

    fn is_adjusted(&self) -> PyResult<bool> {
        Ok(self.snapshot()?.is_adjusted())
    }
}

#[pymethods]
impl PyPlanView {
    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = self.snapshot()?.to_element();
        xml_element_to_py(py, &element)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let element = self.snapshot()?.to_element();
        attributes_to_py(py, element.attributes())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(&self.snapshot()?.to_element(), &filename, prettyprint)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return Ok(false);
        };
        Ok(self.snapshot()? == other.snapshot()?)
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, crate::xodr_utils::PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|planview| {
            planview.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }

    fn add_dataquality(&self, dataquality: &Bound<'_, PyAny>) -> PyResult<()> {
        let dataquality = dataquality
            .extract::<PyRef<'_, crate::xodr_utils::PyDataQuality>>()
            .map_err(|_| PyTypeError::new_err("dataquality is not of type DataQuality."))?;
        self.with_mut(|planview| {
            planview
                .base_mut()
                .add_dataquality(dataquality.inner.clone());
            Ok(())
        })
    }
}

#[pyclass(name = "AdjustablePlanview", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyAdjustablePlanview {
    pub(crate) inner: AdjustablePlanview,
}

#[pymethods]
impl PyAdjustablePlanview {
    #[new]
    #[pyo3(signature = (left_lane_defs=None, right_lane_defs=None, center_road_mark=None, lane_width=None, lane_width_end=None))]
    fn new(
        left_lane_defs: Option<&Bound<'_, PyAny>>,
        right_lane_defs: Option<&Bound<'_, PyAny>>,
        center_road_mark: Option<&Bound<'_, PyAny>>,
        lane_width: Option<f64>,
        lane_width_end: Option<f64>,
    ) -> PyResult<Self> {
        let mut inner = AdjustablePlanview {
            lane_width,
            lane_width_end,
            ..Default::default()
        };
        if let Some(mark) = center_road_mark.filter(|value| !value.is_none()) {
            let mark_type = road_mark_type_from_any(mark)?;
            inner.center_road_mark = Some(RoadMark::new(mark_type));
        }
        let _ = (left_lane_defs, right_lane_defs);
        Ok(Self { inner })
    }

    #[getter]
    fn fixed(&self) -> bool {
        self.inner.fixed
    }

    #[setter]
    fn set_fixed(&mut self, value: bool) {
        self.inner.fixed = value;
    }

    #[getter]
    fn adjusted(&self) -> bool {
        self.inner.adjusted
    }

    #[setter]
    fn set_adjusted(&mut self, value: bool) {
        self.inner.adjusted = value;
    }

    #[getter]
    fn lane_width(&self) -> Option<f64> {
        self.inner.lane_width
    }

    #[setter]
    fn set_lane_width(&mut self, value: Option<f64>) {
        self.inner.lane_width = value;
    }

    #[getter]
    fn lane_width_end(&self) -> Option<f64> {
        self.inner.lane_width_end
    }

    #[setter]
    fn set_lane_width_end(&mut self, value: Option<f64>) {
        self.inner.lane_width_end = value;
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLine>()?;
    module.add_class::<PyArc>()?;
    module.add_class::<PyParamPoly3>()?;
    module.add_class::<PySpiral>()?;
    module.add_class::<PyPlanView>()?;
    module.add_class::<PyAdjustablePlanview>()?;
    module.add_class::<PyGeometry>()?;
    module.add_function(wrap_pyfunction!(wrap_pi, module)?)?;
    Ok(())
}

#[pyfunction]
fn wrap_pi(angle: f64) -> f64 {
    sg_engine::xodr::wrap_pi(angle)
}
