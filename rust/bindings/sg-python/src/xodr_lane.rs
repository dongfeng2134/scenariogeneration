use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use pyo3::exceptions::{PyIndexError, PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyModule};
use sg_engine::xodr::{
    ExplicitRoadLine, Lane, LaneAccess, LaneAccessRestriction, LaneOffset, LaneSection, Lanes,
    Poly3Struct, Road, RoadLine, RoadMark, RoadMarkColor, RoadMarkWeight,
};

use crate::impl_xodr_base_methods;
use crate::impl_xodr_xml_methods;
use crate::map_engine_error;
use crate::xodr_common::{attributes_to_py, write_xml_element, xml_element_to_py};
use crate::xodr_enums::{
    PyLaneLayer, access_restriction_type_from_any, lane_access_rule_from_any,
    lane_advisory_from_any, lane_change_from_any, lane_direction_from_any, lane_layer_from_any,
    lane_type_from_any, mark_rule_from_any, road_mark_color_from_any, road_mark_type_from_any,
    road_mark_weight_from_any,
};
use crate::xodr_links::PyLinks;
use crate::xodr_utils::{PyDataQuality, PyUserData};

fn lock_mutex<T>(mutex: &Mutex<T>) -> PyResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE object state is poisoned"))
}

static NEXT_LANE_TOKEN: AtomicU64 = AtomicU64::new(1);

fn next_lane_token() -> u64 {
    NEXT_LANE_TOKEN.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn optional_enum_from_any<T>(
    value: Option<&Bound<'_, PyAny>>,
    parse: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    match value.filter(|value| !value.is_none()) {
        Some(value) => parse(value).map(Some),
        None => Ok(None),
    }
}

fn py_error<T>(result: Result<T, sg_engine::Error>) -> PyResult<T> {
    result.map_err(map_engine_error)
}

#[pyclass(name = "_poly3struct", module = "scenariogeneration.xodr.lane")]
#[derive(Clone)]
pub(crate) struct PyPoly3Struct {
    pub(crate) inner: Poly3Struct,
}

#[pymethods]
impl PyPoly3Struct {
    #[new]
    #[pyo3(signature = (a=0.0, b=0.0, c=0.0, d=0.0, soffset=0.0))]
    fn new(a: f64, b: f64, c: f64, d: f64, soffset: f64) -> Self {
        Self {
            inner: Poly3Struct::new(a, b, c, d, soffset),
        }
    }

    fn get_width(&self, s: f64) -> f64 {
        self.inner.get_width(s)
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
    fn soffset(&self) -> f64 {
        self.inner.soffset()
    }
}

impl_xodr_xml_methods!(
    PyPoly3Struct,
    Poly3Struct,
    |inner: &Poly3Struct| Ok(inner.to_element()),
    |left: &Poly3Struct, right: &Poly3Struct| left == right
);

#[pyclass(name = "LaneAccessRestriction", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLaneAccessRestriction {
    pub(crate) inner: LaneAccessRestriction,
}

#[pymethods]
impl PyLaneAccessRestriction {
    #[new]
    #[pyo3(signature = (restriction_type=None))]
    fn new(restriction_type: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let restriction_type =
            optional_enum_from_any(restriction_type, access_restriction_type_from_any)?;
        Ok(Self {
            inner: LaneAccessRestriction::new(restriction_type),
        })
    }
}

impl_xodr_xml_methods!(
    PyLaneAccessRestriction,
    LaneAccessRestriction,
    |inner: &LaneAccessRestriction| Ok(inner.to_element()),
    |left: &LaneAccessRestriction, right: &LaneAccessRestriction| left == right
);
impl_xodr_base_methods!(PyLaneAccessRestriction);

#[pyclass(name = "LaneAccess", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLaneAccess {
    pub(crate) inner: LaneAccess,
}

#[pymethods]
impl PyLaneAccess {
    #[new]
    #[pyo3(signature = (soffset, restriction=None, rule=None))]
    fn new(
        soffset: &Bound<'_, PyAny>,
        restriction: Option<&Bound<'_, PyAny>>,
        rule: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let soffset_value = soffset.extract::<f64>()?;
        let soffset_text = if soffset.is_instance_of::<PyInt>() {
            Some(soffset.str()?.extract::<String>()?)
        } else {
            None
        };
        Ok(Self {
            inner: LaneAccess::new_with_soffset_text(
                soffset_value,
                optional_enum_from_any(restriction, access_restriction_type_from_any)?,
                optional_enum_from_any(rule, lane_access_rule_from_any)?,
                soffset_text,
            ),
        })
    }

    fn add_restriction<'py>(
        slf: &Bound<'py, Self>,
        restriction: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(restriction) = restriction.extract::<PyRef<'_, PyLaneAccessRestriction>>() else {
            return Err(PyTypeError::new_err(
                "restriction is not of type LaneAccessRestriction",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_restriction(restriction.inner.clone());
        Ok(slf.clone())
    }

    #[getter]
    fn soffset(&self) -> f64 {
        self.inner.soffset()
    }
}

impl_xodr_xml_methods!(
    PyLaneAccess,
    LaneAccess,
    |inner: &LaneAccess| Ok(inner.to_element()),
    |left: &LaneAccess, right: &LaneAccess| left == right
);
impl_xodr_base_methods!(PyLaneAccess);

#[pyclass(name = "RoadLine", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyRoadLine {
    pub(crate) inner: RoadLine,
}

#[pymethods]
impl PyRoadLine {
    #[new]
    #[pyo3(signature = (width=0.0, length=0.0, space=0.0, toffset=0.0, soffset=None, rule=None, color=None))]
    fn new(
        width: f64,
        length: f64,
        space: f64,
        toffset: f64,
        soffset: Option<&Bound<'_, PyAny>>,
        rule: Option<&Bound<'_, PyAny>>,
        color: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let soffset = soffset
            .and_then(|value| value.extract::<f64>().ok())
            .unwrap_or(0.0);
        Ok(Self {
            inner: RoadLine::new(
                width,
                length,
                space,
                toffset,
                soffset,
                optional_enum_from_any(rule, mark_rule_from_any)?,
                optional_enum_from_any(color, road_mark_color_from_any)?,
            ),
        })
    }

    #[getter]
    fn width(&self) -> f64 {
        self.inner.width()
    }

    #[getter]
    fn length(&self) -> f64 {
        self.inner.length()
    }

    #[getter]
    fn space(&self) -> f64 {
        self.inner.space()
    }

    #[getter]
    fn toffset(&self) -> f64 {
        self.inner.toffset()
    }

    #[getter]
    fn soffset(&self) -> f64 {
        self.inner.soffset()
    }

    #[setter]
    fn set_soffset(&mut self, value: f64) {
        self.inner.set_soffset(value);
    }

    #[getter]
    #[pyo3(name = "_remainder")]
    fn remainder(&self) -> f64 {
        self.inner.remainder()
    }

    #[setter]
    #[pyo3(name = "_remainder")]
    fn set_remainder(&mut self, value: f64) {
        self.inner.set_remainder(value);
    }

    #[getter]
    fn rule(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.rule() {
            Some(value) => Ok(Py::new(py, crate::xodr_enums::PyMarkRule::from(value))?.into_any()),
            None => Ok(py.None()),
        }
    }

    #[pyo3(signature = (total_length, soffset=None, previous_remainder=None))]
    fn adjust_remainder(
        &mut self,
        total_length: f64,
        soffset: Option<f64>,
        previous_remainder: Option<f64>,
    ) -> PyResult<()> {
        py_error(
            self.inner
                .adjust_remainder(total_length, soffset, previous_remainder),
        )
    }

    fn shift_soffset(&mut self) {
        self.inner.shift_soffset();
    }

    #[pyo3(signature = (total_length, remainder=None, previous_offset=None))]
    fn adjust_soffset(
        &mut self,
        total_length: f64,
        remainder: Option<f64>,
        previous_offset: Option<f64>,
    ) -> PyResult<()> {
        py_error(
            self.inner
                .adjust_soffset(total_length, remainder, previous_offset),
        )
    }
}

impl_xodr_xml_methods!(
    PyRoadLine,
    RoadLine,
    |inner: &RoadLine| Ok(inner.to_element()),
    |left: &RoadLine, right: &RoadLine| left == right
);
impl_xodr_base_methods!(PyRoadLine);

#[pyclass(name = "ExplicitRoadLine", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyExplicitRoadLine {
    pub(crate) inner: ExplicitRoadLine,
}

#[pymethods]
impl PyExplicitRoadLine {
    #[new]
    #[pyo3(signature = (width=0.0, length=0.0, toffset=0.0, soffset=0.0, rule=None))]
    fn new(
        width: f64,
        length: f64,
        toffset: f64,
        soffset: f64,
        rule: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ExplicitRoadLine::new(
                width,
                length,
                toffset,
                soffset,
                optional_enum_from_any(rule, mark_rule_from_any)?,
            ),
        })
    }
}

impl_xodr_xml_methods!(
    PyExplicitRoadLine,
    ExplicitRoadLine,
    |inner: &ExplicitRoadLine| Ok(inner.to_element()),
    |left: &ExplicitRoadLine, right: &ExplicitRoadLine| left == right
);
impl_xodr_base_methods!(PyExplicitRoadLine);

#[pyclass(name = "RoadMark", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyRoadMark {
    pub(crate) inner: RoadMark,
}

#[pymethods]
impl PyRoadMark {
    #[new]
    #[pyo3(signature = (marking_type, width=None, length=None, space=None, toffset=None, soffset=0.0, rule=None, color=None, marking_weight=None, height=None, laneChange=None))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        marking_type: &Bound<'_, PyAny>,
        width: Option<f64>,
        length: Option<f64>,
        space: Option<f64>,
        toffset: Option<f64>,
        soffset: f64,
        rule: Option<&Bound<'_, PyAny>>,
        color: Option<&Bound<'_, PyAny>>,
        marking_weight: Option<&Bound<'_, PyAny>>,
        height: Option<f64>,
        #[expect(non_snake_case)] laneChange: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let marking_type = road_mark_type_from_any(marking_type)?;
        let color = optional_enum_from_any(color, road_mark_color_from_any)?
            .unwrap_or(RoadMarkColor::Standard);
        let marking_weight = optional_enum_from_any(marking_weight, road_mark_weight_from_any)?
            .unwrap_or(RoadMarkWeight::Standard);
        Ok(Self {
            inner: RoadMark::with_options(
                marking_type,
                width,
                length,
                space,
                toffset,
                soffset,
                optional_enum_from_any(rule, mark_rule_from_any)?,
                color,
                marking_weight,
                height,
                optional_enum_from_any(laneChange, lane_change_from_any)?,
            ),
        })
    }

    fn add_specific_road_line<'py>(
        slf: &Bound<'py, Self>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(line) = line.extract::<PyRef<'_, PyRoadLine>>() else {
            return Err(PyTypeError::new_err("line is not of type RoadLine"));
        };
        slf.borrow_mut()
            .inner
            .add_specific_road_line(line.inner.clone());
        Ok(slf.clone())
    }

    fn add_explicit_road_line<'py>(
        slf: &Bound<'py, Self>,
        line: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(line) = line.extract::<PyRef<'_, PyExplicitRoadLine>>() else {
            return Err(PyTypeError::new_err("line is not of type ExplicitRoadLine"));
        };
        slf.borrow_mut()
            .inner
            .add_explicit_road_line(line.inner.clone());
        Ok(slf.clone())
    }

    #[getter]
    fn marking_type(&self) -> PyRoadMarkType {
        PyRoadMarkType::from(self.inner.marking_type())
    }

    #[getter]
    #[pyo3(name = "_line")]
    fn lines(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .inner
            .lines()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyRoadLine { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    #[pyo3(name = "_explicit_line")]
    fn explicit_lines(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .inner
            .explicit_lines()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyExplicitRoadLine { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn width(&self) -> Option<f64> {
        self.inner.width()
    }

    #[getter]
    fn length(&self) -> Option<f64> {
        self.inner.length()
    }

    #[getter]
    fn space(&self) -> Option<f64> {
        self.inner.space()
    }

    #[getter]
    fn toffset(&self) -> Option<f64> {
        self.inner.toffset()
    }

    #[getter]
    fn soffset(&self) -> f64 {
        self.inner.soffset()
    }

    #[getter]
    fn height(&self) -> Option<f64> {
        self.inner.height()
    }

    #[getter]
    fn color(&self) -> crate::xodr_enums::PyRoadMarkColor {
        crate::xodr_enums::PyRoadMarkColor::from(self.inner.color())
    }

    #[getter]
    fn marking_weight(&self) -> crate::xodr_enums::PyRoadMarkWeight {
        crate::xodr_enums::PyRoadMarkWeight::from(self.inner.marking_weight())
    }

    #[getter]
    fn rule(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.rule() {
            Some(value) => Ok(Py::new(py, crate::xodr_enums::PyMarkRule::from(value))?.into_any()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn lane_change(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.lane_change() {
            Some(value) => {
                Ok(Py::new(py, crate::xodr_enums::PyLaneChange::from(value))?.into_any())
            }
            None => Ok(py.None()),
        }
    }
}

use crate::xodr_enums::PyRoadMarkType;

impl_xodr_xml_methods!(
    PyRoadMark,
    RoadMark,
    |inner: &RoadMark| Ok(inner.to_element()),
    |left: &RoadMark, right: &RoadMark| left == right
);
impl_xodr_base_methods!(PyRoadMark);

#[pyclass(name = "LaneOffset", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLaneOffset {
    pub(crate) inner: LaneOffset,
}

#[pymethods]
impl PyLaneOffset {
    #[new]
    #[pyo3(signature = (s=0.0, a=0.0, b=0.0, c=0.0, d=0.0))]
    fn new(s: f64, a: f64, b: f64, c: f64, d: f64) -> Self {
        Self {
            inner: LaneOffset::new(s, a, b, c, d),
        }
    }

    #[getter]
    fn s(&self) -> f64 {
        self.inner.s()
    }

    fn eval_at_s(&self, s: f64) -> f64 {
        self.inner.eval_at_s(s)
    }
}

impl_xodr_xml_methods!(
    PyLaneOffset,
    LaneOffset,
    |inner: &LaneOffset| Ok(inner.to_element()),
    |left: &LaneOffset, right: &LaneOffset| left == right
);

#[derive(Clone)]
pub(crate) enum LanesSource {
    Owned(Arc<Mutex<Lanes>>),
    Road(Arc<Mutex<Road>>),
}

impl LanesSource {
    fn snapshot(&self) -> PyResult<Lanes> {
        match self {
            Self::Owned(lanes) => Ok(lock_mutex(lanes)?.clone()),
            Self::Road(road) => Ok(lock_mutex(road)?.lanes().clone()),
        }
    }

    fn with_mut<R>(&self, operation: impl FnOnce(&mut Lanes) -> PyResult<R>) -> PyResult<R> {
        match self {
            Self::Owned(lanes) => {
                let mut guard = lock_mutex(lanes)?;
                operation(&mut guard)
            }
            Self::Road(road) => {
                let mut guard = lock_mutex(road)?;
                operation(guard.lanes_mut())
            }
        }
    }
}

#[derive(Clone)]
pub(crate) enum LaneSectionSource {
    Owned(Arc<Mutex<LaneSection>>),
    Lanes {
        lanes: Arc<Mutex<Lanes>>,
        index: usize,
    },
    Road {
        road: Arc<Mutex<Road>>,
        index: usize,
    },
}

#[derive(Clone, Default)]
struct SectionLaneTokens {
    center: Option<u64>,
    left: Vec<Option<u64>>,
    right: Vec<Option<u64>>,
}

impl LaneSectionSource {
    fn snapshot(&self) -> PyResult<LaneSection> {
        match self {
            Self::Owned(section) => Ok(lock_mutex(section)?.clone()),
            Self::Lanes { lanes, index } => lock_mutex(lanes)?
                .lane_sections()
                .get(*index)
                .cloned()
                .ok_or_else(|| PyIndexError::new_err("line section index out of range")),
            Self::Road { road, index } => lock_mutex(road)?
                .lanes()
                .lane_sections()
                .get(*index)
                .cloned()
                .ok_or_else(|| PyIndexError::new_err("line section index out of range")),
        }
    }

    fn with_mut<R>(&self, operation: impl FnOnce(&mut LaneSection) -> PyResult<R>) -> PyResult<R> {
        match self {
            Self::Owned(section) => {
                let mut guard = lock_mutex(section)?;
                operation(&mut guard)
            }
            Self::Lanes { lanes, index } => {
                let mut guard = lock_mutex(lanes)?;
                let section = guard
                    .lane_sections_mut()
                    .get_mut(*index)
                    .ok_or_else(|| PyIndexError::new_err("line section index out of range"))?;
                operation(section)
            }
            Self::Road { road, index } => {
                let mut guard = lock_mutex(road)?;
                let section = guard
                    .lanes_mut()
                    .lane_sections_mut()
                    .get_mut(*index)
                    .ok_or_else(|| PyIndexError::new_err("line section index out of range"))?;
                operation(section)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum LaneSideRef {
    Center,
    Left(usize),
    Right(usize),
}

#[derive(Clone)]
pub(crate) enum LaneBacking {
    Owned(Arc<Mutex<Lane>>),
    Section {
        section: LaneSectionSource,
        side: LaneSideRef,
    },
}

impl LaneBacking {
    pub(crate) fn snapshot(&self) -> PyResult<Lane> {
        match self {
            Self::Owned(lane) => Ok(lock_mutex(lane)?.clone()),
            Self::Section { section, side } => {
                let section = section.snapshot()?;
                lane_from_section(&section, *side)
                    .cloned()
                    .ok_or_else(|| PyIndexError::new_err("lane index out of range"))
            }
        }
    }

    pub(crate) fn with_mut<R>(
        &self,
        operation: impl FnOnce(&mut Lane) -> PyResult<R>,
    ) -> PyResult<R> {
        match self {
            Self::Owned(lane) => {
                let mut guard = lock_mutex(lane)?;
                operation(&mut guard)
            }
            Self::Section { section, side } => section.with_mut(|section| {
                let lane = lane_from_section_mut(section, *side)
                    .ok_or_else(|| PyIndexError::new_err("lane index out of range"))?;
                operation(lane)
            }),
        }
    }
}

fn lane_from_section(section: &LaneSection, side: LaneSideRef) -> Option<&Lane> {
    match side {
        LaneSideRef::Center => Some(section.center_lane()),
        LaneSideRef::Left(index) => section.left_lanes().get(index),
        LaneSideRef::Right(index) => section.right_lanes().get(index),
    }
}

fn lane_from_section_mut(section: &mut LaneSection, side: LaneSideRef) -> Option<&mut Lane> {
    match side {
        LaneSideRef::Center => Some(section.center_lane_mut()),
        LaneSideRef::Left(index) => section.left_lanes_mut().get_mut(index),
        LaneSideRef::Right(index) => section.right_lanes_mut().get_mut(index),
    }
}

#[pyclass(name = "Lane", module = "scenariogeneration.xodr", dict)]
#[derive(Clone)]
pub(crate) struct PyLane {
    pub(crate) backing: LaneBacking,
    pub(crate) token: Option<u64>,
}

impl PyLane {
    pub(crate) fn from_inner(inner: Lane) -> Self {
        Self {
            backing: LaneBacking::Owned(Arc::new(Mutex::new(inner))),
            token: Some(next_lane_token()),
        }
    }

    pub(crate) fn snapshot(&self) -> PyResult<Lane> {
        self.backing.snapshot()
    }

    pub(crate) fn with_mut<R>(
        &self,
        operation: impl FnOnce(&mut Lane) -> PyResult<R>,
    ) -> PyResult<R> {
        self.backing.with_mut(operation)
    }
}

#[pymethods]
impl PyLane {
    #[getter]
    fn links(&self) -> PyLinks {
        PyLinks::from_lane(self.backing.clone())
    }

    #[new]
    #[pyo3(signature = (lane_type=None, a=0.0, b=0.0, c=0.0, d=0.0, soffset=0.0, advisory=None, direction=None, dynamic_lane_direction=None, dynamic_lane_type=None, road_works=None))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        lane_type: Option<&Bound<'_, PyAny>>,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        soffset: f64,
        advisory: Option<&Bound<'_, PyAny>>,
        direction: Option<&Bound<'_, PyAny>>,
        dynamic_lane_direction: Option<bool>,
        dynamic_lane_type: Option<bool>,
        road_works: Option<bool>,
    ) -> PyResult<Self> {
        let lane_type = match lane_type.filter(|value| !value.is_none()) {
            Some(value) => lane_type_from_any(value)?,
            None => sg_engine::xodr::LaneType::Driving,
        };
        let mut lane = Lane::with_width(lane_type, a, b, c, d, soffset);
        lane = lane
            .with_advisory(optional_enum_from_any(advisory, lane_advisory_from_any)?)
            .with_direction(optional_enum_from_any(direction, lane_direction_from_any)?)
            .with_dynamic_lane_direction(dynamic_lane_direction)
            .with_dynamic_lane_type(dynamic_lane_type)
            .with_road_works(road_works);
        Ok(Self::from_inner(lane))
    }

    #[pyo3(name = "_set_lane_id")]
    fn set_lane_id(&self, lane_id: i32) -> PyResult<()> {
        self.with_mut(|lane| {
            lane.set_lane_id(lane_id);
            Ok(())
        })
    }

    #[getter]
    fn lane_id(&self) -> PyResult<Option<i32>> {
        Ok(self.snapshot()?.lane_id())
    }

    #[getter]
    fn lane_type(&self) -> PyResult<PyLaneType> {
        Ok(PyLaneType::from(self.snapshot()?.lane_type()))
    }

    #[setter]
    fn set_lane_type(&self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let lane_type = lane_type_from_any(value)?;
        self.with_mut(|lane| {
            lane.set_lane_type(lane_type);
            Ok(())
        })
    }

    #[getter]
    fn widths(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .widths()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyPoly3Struct { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn roadmark(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .roadmarks()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyRoadMark { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[setter]
    fn set_roadmark(&self, values: &Bound<'_, PyAny>) -> PyResult<()> {
        let mut roadmarks = Vec::new();
        for value in values.try_iter()? {
            roadmarks.push(
                value?
                    .extract::<PyRef<'_, PyRoadMark>>()
                    .map_err(|_| {
                        PyTypeError::new_err("roadmark entries must be RoadMark instances")
                    })?
                    .inner
                    .clone(),
            );
        }
        self.with_mut(|lane| {
            *lane.roadmarks_mut() = roadmarks;
            Ok(())
        })
    }

    #[pyo3(signature = (a=0.0, b=0.0, c=0.0, d=0.0, soffset=0.0))]
    fn add_lane_width(&self, a: f64, b: f64, c: f64, d: f64, soffset: f64) -> PyResult<()> {
        self.with_mut(|lane| {
            lane.add_lane_width(a, b, c, d, soffset);
            Ok(())
        })
    }

    fn get_width(&self, s: f64) -> PyResult<f64> {
        Ok(self.snapshot()?.get_width(s))
    }

    #[pyo3(signature = (link_type, id, *, layer=None))]
    fn add_link<'py>(
        slf: &Bound<'py, Self>,
        link_type: String,
        id: &Bound<'_, PyAny>,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let id = crate::xosc_parameters::python_string(id)?;
        let layer = optional_enum_from_any(layer, lane_layer_from_any)?;
        slf.borrow().with_mut(|lane| {
            lane.add_link(link_type, id, layer);
            Ok(())
        })?;
        Ok(slf.clone())
    }

    fn get_linked_lane_id(&self, link_type: &str) -> PyResult<Option<i32>> {
        Ok(self.snapshot()?.get_linked_lane_id(link_type))
    }

    fn add_roadmark<'py>(
        slf: &Bound<'py, Self>,
        roadmark: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(roadmark) = roadmark.extract::<PyRef<'_, PyRoadMark>>() else {
            return Err(PyTypeError::new_err("roadmark is not of type RoadMark"));
        };
        slf.borrow().with_mut(|lane| {
            lane.add_roadmark(roadmark.inner.clone());
            Ok(())
        })?;
        Ok(slf.clone())
    }

    #[pyo3(signature = (inner, outer=None, soffset=0.0))]
    fn add_height(&self, inner: f64, outer: Option<f64>, soffset: f64) -> PyResult<()> {
        self.with_mut(|lane| {
            lane.add_height(inner, outer, soffset);
            Ok(())
        })
    }

    #[pyo3(signature = (friction, roughness=None, soffset=0.0, surface=None))]
    fn add_lane_material(
        &self,
        friction: f64,
        roughness: Option<f64>,
        soffset: f64,
        surface: Option<String>,
    ) -> PyResult<()> {
        self.with_mut(|lane| {
            lane.add_lane_material(friction, roughness, soffset, surface);
            Ok(())
        })
    }

    fn add_access<'py>(
        slf: &Bound<'py, Self>,
        access: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(access) = access.extract::<PyRef<'_, PyLaneAccess>>() else {
            return Err(PyTypeError::new_err("access is not of type LaneAccess"));
        };
        slf.borrow().with_mut(|lane| {
            lane.add_access(access.inner.clone());
            Ok(())
        })?;
        Ok(slf.clone())
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|lane| {
            lane.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }

    fn add_dataquality(&self, dataquality: &Bound<'_, PyAny>) -> PyResult<()> {
        let dataquality = dataquality
            .extract::<PyRef<'_, PyDataQuality>>()
            .map_err(|_| PyTypeError::new_err("dataquality is not of type DataQuality."))?;
        self.with_mut(|lane| {
            lane.base_mut().add_dataquality(dataquality.inner.clone());
            Ok(())
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let attributes = py_error(self.snapshot()?.attributes())?;
        attributes_to_py(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot()?.to_element())?;
        xml_element_to_py(py, &element)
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
}

use crate::xodr_enums::PyLaneType;

#[pyclass(name = "LaneSection", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLaneSection {
    pub(crate) source: LaneSectionSource,
    lane_tokens: SectionLaneTokens,
}

impl PyLaneSection {
    pub(crate) fn from_inner(inner: LaneSection) -> Self {
        Self {
            source: LaneSectionSource::Owned(Arc::new(Mutex::new(inner))),
            lane_tokens: SectionLaneTokens::default(),
        }
    }

    pub(crate) fn snapshot(&self) -> PyResult<LaneSection> {
        self.source.snapshot()
    }
}

#[pymethods]
impl PyLaneSection {
    #[new]
    #[pyo3(signature = (s, center_lane, length=None))]
    fn new(
        s: f64,
        center_lane: &Bound<'_, PyAny>,
        length: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let (center_token, center_snapshot, center_needs_token) = {
            let center_ref = center_lane
                .extract::<PyRef<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("centerlane is not of type Lane"))?;
            let token = center_ref.token.unwrap_or_else(next_lane_token);
            center_ref.with_mut(|lane| {
                lane.set_lane_id(0);
                Ok(())
            })?;
            (token, center_ref.snapshot()?, center_ref.token.is_none())
        };
        if center_needs_token {
            center_lane
                .extract::<PyRefMut<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("centerlane is not of type Lane"))?
                .token = Some(center_token);
        }
        let (length, length_text) = match length.filter(|value| !value.is_none()) {
            Some(value) => {
                let number = value.extract::<f64>().or_else(|_| {
                    value
                        .extract::<String>()?
                        .parse::<f64>()
                        .map_err(|_| PyTypeError::new_err("length must be a number"))
                })?;
                (
                    Some(number),
                    Some(crate::xosc_parameters::python_string(value)?),
                )
            }
            None => (None, None),
        };
        let mut section = Self::from_inner(
            py_error(LaneSection::with_length(s, center_snapshot, length))?
                .with_length_text(length_text),
        );
        section.lane_tokens.center = Some(center_token);
        Ok(section)
    }

    fn add_left_lane<'py>(
        slf: &Bound<'py, Self>,
        lane: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let lane_id = slf.borrow().snapshot()?.left_lanes().len() as i32 + 1;
        let (token, lane_snapshot, needs_token) = {
            let lane_ref = lane
                .extract::<PyRef<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("lane is not of type Lane"))?;
            let token = lane_ref.token.unwrap_or_else(next_lane_token);
            lane_ref.with_mut(|lane| {
                lane.set_lane_id(lane_id);
                Ok(())
            })?;
            (token, lane_ref.snapshot()?, lane_ref.token.is_none())
        };
        if needs_token {
            lane.extract::<PyRefMut<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("lane is not of type Lane"))?
                .token = Some(token);
        }
        slf.borrow().source.with_mut(|section| {
            section.add_left_lane(lane_snapshot);
            Ok(())
        })?;
        slf.borrow_mut().lane_tokens.left.push(Some(token));
        Ok(slf.clone())
    }

    fn add_right_lane<'py>(
        slf: &Bound<'py, Self>,
        lane: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let lane_id = -(slf.borrow().snapshot()?.right_lanes().len() as i32) - 1;
        let (token, lane_snapshot, needs_token) = {
            let lane_ref = lane
                .extract::<PyRef<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("lane is not of type Lane"))?;
            let token = lane_ref.token.unwrap_or_else(next_lane_token);
            lane_ref.with_mut(|lane| {
                lane.set_lane_id(lane_id);
                Ok(())
            })?;
            (token, lane_ref.snapshot()?, lane_ref.token.is_none())
        };
        if needs_token {
            lane.extract::<PyRefMut<'_, PyLane>>()
                .map_err(|_| PyTypeError::new_err("lane is not of type Lane"))?
                .token = Some(token);
        }
        slf.borrow().source.with_mut(|section| {
            section.add_right_lane(lane_snapshot);
            Ok(())
        })?;
        slf.borrow_mut().lane_tokens.right.push(Some(token));
        Ok(slf.clone())
    }

    #[getter]
    fn s(&self) -> PyResult<f64> {
        Ok(self.snapshot()?.s())
    }

    #[getter]
    fn length(&self) -> PyResult<Option<f64>> {
        Ok(self.snapshot()?.length())
    }

    #[getter]
    fn centerlane(&self) -> PyLane {
        PyLane {
            backing: LaneBacking::Section {
                section: self.source.clone(),
                side: LaneSideRef::Center,
            },
            token: self.lane_tokens.center,
        }
    }

    #[getter]
    fn leftlanes(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let count = self.snapshot()?.left_lanes().len();
        let values = (0..count)
            .map(|index| {
                Py::new(
                    py,
                    PyLane {
                        backing: LaneBacking::Section {
                            section: self.source.clone(),
                            side: LaneSideRef::Left(index),
                        },
                        token: self.lane_tokens.left.get(index).copied().flatten(),
                    },
                )
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn rightlanes(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let count = self.snapshot()?.right_lanes().len();
        let values = (0..count)
            .map(|index| {
                Py::new(
                    py,
                    PyLane {
                        backing: LaneBacking::Section {
                            section: self.source.clone(),
                            side: LaneSideRef::Right(index),
                        },
                        token: self.lane_tokens.right.get(index).copied().flatten(),
                    },
                )
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot()?.to_element())?;
        xml_element_to_py(py, &element)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        attributes_to_py(py, &self.snapshot()?.attributes())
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
}

#[pyclass(name = "_lanelink", module = "scenariogeneration.xodr.links")]
pub(crate) struct PyLaneLink {
    pub(crate) predecessor: Py<PyLane>,
    pub(crate) successor: Py<PyLane>,
    pub(crate) connecting_road: Option<i32>,
    pub(crate) used: bool,
}

#[pymethods]
impl PyLaneLink {
    #[getter]
    fn predecessor(&self, py: Python<'_>) -> Py<PyLane> {
        self.predecessor.clone_ref(py)
    }

    #[getter]
    fn successor(&self, py: Python<'_>) -> Py<PyLane> {
        self.successor.clone_ref(py)
    }

    #[getter]
    fn connecting_road(&self) -> Option<i32> {
        self.connecting_road
    }

    #[setter]
    fn set_connecting_road(&mut self, value: Option<i32>) {
        self.connecting_road = value;
    }

    #[getter]
    fn used(&self) -> bool {
        self.used
    }

    #[setter]
    fn set_used(&mut self, value: bool) {
        self.used = value;
    }
}

#[pyclass(name = "LaneLinker", module = "scenariogeneration.xodr.links")]
pub(crate) struct PyLaneLinker {
    links: Vec<Py<PyLaneLink>>,
}

#[pymethods]
impl PyLaneLinker {
    #[new]
    fn new() -> Self {
        Self { links: Vec::new() }
    }

    #[pyo3(signature = (predlane, succlane, connecting_road=None))]
    fn add_link<'py>(
        slf: &Bound<'py, Self>,
        predlane: &Bound<'_, PyAny>,
        succlane: &Bound<'_, PyAny>,
        connecting_road: Option<i32>,
    ) -> PyResult<Bound<'py, Self>> {
        let predlane = predlane
            .extract::<Py<PyLane>>()
            .map_err(|_| PyTypeError::new_err("predlane is not of type Lane"))?;
        let succlane = succlane
            .extract::<Py<PyLane>>()
            .map_err(|_| PyTypeError::new_err("succlane is not of type Lane"))?;
        let link = Py::new(
            slf.py(),
            PyLaneLink {
                predecessor: predlane,
                successor: succlane,
                connecting_road,
                used: false,
            },
        )?;
        slf.borrow_mut().links.push(link);
        Ok(slf.clone())
    }

    #[getter]
    fn links(&self, py: Python<'_>) -> Vec<Py<PyLaneLink>> {
        self.links.iter().map(|link| link.clone_ref(py)).collect()
    }
}

fn lane_linkers_from_any(value: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<Py<PyLaneLinker>>> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(Vec::new());
    };
    if let Ok(linker) = value.extract::<Py<PyLaneLinker>>() {
        return Ok(vec![linker]);
    }
    let mut linkers = Vec::new();
    for linker in value
        .try_iter()
        .map_err(|_| PyTypeError::new_err("lanelinks contains a none LaneLinker type"))?
    {
        linkers.push(
            linker?
                .extract::<Py<PyLaneLinker>>()
                .map_err(|_| PyTypeError::new_err("lanelinks contains a none LaneLinker type"))?,
        );
    }
    Ok(linkers)
}

#[derive(Default)]
struct PendingLaneLinks {
    sections: Vec<SectionLaneTokens>,
    linkers: Vec<Py<PyLaneLinker>>,
}

#[derive(Clone, Copy)]
struct LanePlacement {
    section: usize,
    side: LaneSideRef,
}

fn lane_at(lanes: &Lanes, section_index: usize, side: LaneSideRef) -> Option<&Lane> {
    lane_from_section(lanes.lane_sections().get(section_index)?, side)
}

fn lane_at_mut(lanes: &mut Lanes, placement: LanePlacement) -> Option<&mut Lane> {
    lane_from_section_mut(
        lanes.lane_sections_mut().get_mut(placement.section)?,
        placement.side,
    )
}

fn lane_placements(lanes: &Lanes, sections: &[SectionLaneTokens]) -> HashMap<u64, LanePlacement> {
    let mut placements = HashMap::new();
    for (section_index, tokens) in sections.iter().enumerate() {
        if let Some(token) = tokens.center {
            placements.insert(
                token,
                LanePlacement {
                    section: section_index,
                    side: LaneSideRef::Center,
                },
            );
        }
        for (index, token) in tokens.left.iter().enumerate() {
            if let Some(token) = token
                && lane_at(lanes, section_index, LaneSideRef::Left(index)).is_some()
            {
                placements.insert(
                    *token,
                    LanePlacement {
                        section: section_index,
                        side: LaneSideRef::Left(index),
                    },
                );
            }
        }
        for (index, token) in tokens.right.iter().enumerate() {
            if let Some(token) = token
                && lane_at(lanes, section_index, LaneSideRef::Right(index)).is_some()
            {
                placements.insert(
                    *token,
                    LanePlacement {
                        section: section_index,
                        side: LaneSideRef::Right(index),
                    },
                );
            }
        }
    }
    placements
}

fn apply_lane_link(
    lanes: &mut Lanes,
    predecessor: LanePlacement,
    successor: LanePlacement,
) -> PyResult<()> {
    let predecessor_id = lane_at(lanes, predecessor.section, predecessor.side)
        .and_then(Lane::lane_id)
        .ok_or_else(|| PyRuntimeError::new_err("predecessor lane id is not set"))?;
    let successor_id = lane_at(lanes, successor.section, successor.side)
        .and_then(Lane::lane_id)
        .ok_or_else(|| PyRuntimeError::new_err("successor lane id is not set"))?;
    lane_at_mut(lanes, predecessor)
        .ok_or_else(|| PyRuntimeError::new_err("predecessor lane is missing"))?
        .add_link("successor", successor_id, None);
    lane_at_mut(lanes, successor)
        .ok_or_else(|| PyRuntimeError::new_err("successor lane is missing"))?
        .add_link("predecessor", predecessor_id, None);
    Ok(())
}

fn apply_pending_lane_links(lanes: &PyLanes, py: Python<'_>) -> PyResult<()> {
    let state = lanes.pending.clone();
    let (sections, linkers) = {
        let pending = lock_mutex(&state)?;
        (
            pending.sections.clone(),
            pending
                .linkers
                .iter()
                .map(|linker| linker.clone_ref(py))
                .collect::<Vec<_>>(),
        )
    };
    let placements = lane_placements(&lanes.snapshot()?, &sections);
    for linker in linkers {
        let links = {
            let linker = linker.bind(py).borrow();
            linker
                .links
                .iter()
                .map(|link| link.clone_ref(py))
                .collect::<Vec<_>>()
        };
        for link in links {
            let mut link = link.bind(py).borrow_mut();
            if link.used {
                continue;
            }
            let predecessor_token = link.predecessor.bind(py).borrow().token;
            let successor_token = link.successor.bind(py).borrow().token;
            let (Some(predecessor), Some(successor)) = (
                predecessor_token.and_then(|token| placements.get(&token).copied()),
                successor_token.and_then(|token| placements.get(&token).copied()),
            ) else {
                continue;
            };
            lanes.with_mut(|lanes| apply_lane_link(lanes, predecessor, successor))?;
            link.used = true;
        }
    }
    Ok(())
}

#[pyclass(name = "Lanes", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLanes {
    pub(crate) source: LanesSource,
    pending: Arc<Mutex<PendingLaneLinks>>,
}

impl PyLanes {
    pub(crate) fn from_inner(inner: Lanes) -> Self {
        Self {
            source: LanesSource::Owned(Arc::new(Mutex::new(inner))),
            pending: Arc::new(Mutex::new(PendingLaneLinks::default())),
        }
    }

    pub(crate) fn from_road(road: Arc<Mutex<Road>>) -> Self {
        Self {
            source: LanesSource::Road(road),
            pending: Arc::new(Mutex::new(PendingLaneLinks::default())),
        }
    }

    pub(crate) fn snapshot(&self) -> PyResult<Lanes> {
        self.source.snapshot()
    }

    pub(crate) fn with_mut<R>(
        &self,
        operation: impl FnOnce(&mut Lanes) -> PyResult<R>,
    ) -> PyResult<R> {
        self.source.with_mut(operation)
    }
}

#[pymethods]
impl PyLanes {
    #[new]
    #[pyo3(signature = (layer=None))]
    fn new(layer: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self::from_inner(Lanes::new(optional_enum_from_any(
            layer,
            lane_layer_from_any,
        )?)))
    }

    #[pyo3(signature = (lanesection, lanelinks=None))]
    fn add_lanesection<'py>(
        slf: &Bound<'py, Self>,
        py: Python<'py>,
        lanesection: &Bound<'_, PyAny>,
        lanelinks: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let requested_linkers = lane_linkers_from_any(lanelinks)?;
        let (lanesection, tokens) = {
            let lanesection = lanesection
                .extract::<PyRef<'_, PyLaneSection>>()
                .map_err(|_| {
                    PyTypeError::new_err("input lanesection is not of type LaneSection")
                })?;
            (lanesection.snapshot()?, lanesection.lane_tokens.clone())
        };
        slf.borrow().with_mut(|lanes| {
            lanes.add_lanesection(lanesection);
            Ok(())
        })?;
        let pending = slf.borrow().pending.clone();
        {
            let mut pending = lock_mutex(&pending)?;
            pending.sections.push(tokens);
            pending.linkers.extend(requested_linkers);
        }
        apply_pending_lane_links(&slf.borrow(), py)?;
        Ok(slf.clone())
    }

    fn add_laneoffset<'py>(
        slf: &Bound<'py, Self>,
        laneoffset: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let laneoffset = laneoffset
            .extract::<PyRef<'_, PyLaneOffset>>()
            .map_err(|_| PyTypeError::new_err("laneoffset is not of type LaneOffset"))?
            .inner
            .clone();
        slf.borrow().with_mut(|lanes| {
            lanes.add_laneoffset(laneoffset);
            Ok(())
        })?;
        Ok(slf.clone())
    }

    #[getter]
    fn lanesections(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let count = self.snapshot()?.lane_sections().len();
        let source = self.source.clone();
        let tokens = lock_mutex(&self.pending)?.sections.clone();
        let values = (0..count)
            .map(|index| {
                let section = match &source {
                    LanesSource::Owned(lanes) => LaneSectionSource::Lanes {
                        lanes: lanes.clone(),
                        index,
                    },
                    LanesSource::Road(road) => LaneSectionSource::Road {
                        road: road.clone(),
                        index,
                    },
                };
                Py::new(
                    py,
                    PyLaneSection {
                        source: section,
                        lane_tokens: tokens.get(index).cloned().unwrap_or_default(),
                    },
                )
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn laneoffsets(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .lane_offsets()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyLaneOffset { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn layer(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.snapshot()?.layer() {
            Some(layer) => Ok(Py::new(py, PyLaneLayer::from(layer))?.into_any()),
            None => Ok(py.None()),
        }
    }

    fn eval_laneoffset_at_s(&self, s: f64) -> PyResult<f64> {
        Ok(self.snapshot()?.eval_laneoffset_at_s(s))
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|lanes| {
            lanes.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }

    fn add_dataquality(&self, dataquality: &Bound<'_, PyAny>) -> PyResult<()> {
        let dataquality = dataquality
            .extract::<PyRef<'_, PyDataQuality>>()
            .map_err(|_| PyTypeError::new_err("dataquality is not of type DataQuality."))?;
        self.with_mut(|lanes| {
            lanes.base_mut().add_dataquality(dataquality.inner.clone());
            Ok(())
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot()?.to_element())?;
        xml_element_to_py(py, &element)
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
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyPoly3Struct>()?;
    module.add_class::<PyLaneAccessRestriction>()?;
    module.add_class::<PyLaneAccess>()?;
    module.add_class::<PyRoadLine>()?;
    module.add_class::<PyExplicitRoadLine>()?;
    module.add_class::<PyRoadMark>()?;
    module.add_class::<PyLaneOffset>()?;
    module.add_class::<PyLane>()?;
    module.add_class::<PyLaneSection>()?;
    module.add_class::<PyLanes>()?;
    register_lane_linker(module)?;
    Ok(())
}

pub(crate) fn register_lane_linker(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLaneLink>()?;
    module.add_class::<PyLaneLinker>()?;
    Ok(())
}
