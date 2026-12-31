use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};
use sg_engine::xodr::{
    LaneDef, LaneSide, Lanes, create_lane_lists as create_lane_lists_core,
    create_lanes_merge_split as create_lanes_merge_split_core, std_roadmark_broken,
    std_roadmark_broken_broken, std_roadmark_broken_long_line, std_roadmark_broken_solid,
    std_roadmark_broken_tight, std_roadmark_solid, std_roadmark_solid_broken,
    std_roadmark_solid_solid,
};

use crate::map_engine_error;
use crate::xodr_lane::{PyLanes, PyRoadMark};

#[pyclass(name = "LaneDef", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLaneDef {
    pub(crate) inner: LaneDef,
}

#[pymethods]
impl PyLaneDef {
    #[new]
    #[pyo3(signature = (s_start, s_end, n_lanes_start, n_lanes_end, sub_lane=None, lane_start_widths=None, lane_end_widths=None))]
    fn new(
        s_start: f64,
        s_end: f64,
        n_lanes_start: i32,
        n_lanes_end: i32,
        sub_lane: Option<i32>,
        lane_start_widths: Option<Vec<f64>>,
        lane_end_widths: Option<Vec<f64>>,
    ) -> Self {
        Self {
            inner: LaneDef::new(
                s_start,
                s_end,
                n_lanes_start,
                n_lanes_end,
                sub_lane,
                lane_start_widths.unwrap_or_default(),
                lane_end_widths.unwrap_or_default(),
            ),
        }
    }

    #[getter]
    fn s_start(&self) -> f64 {
        self.inner.s_start()
    }

    #[getter]
    fn s_end(&self) -> f64 {
        self.inner.s_end()
    }

    #[getter]
    fn n_lanes_start(&self) -> i32 {
        self.inner.n_lanes_start()
    }

    #[getter]
    fn n_lanes_end(&self) -> i32 {
        self.inner.n_lanes_end()
    }

    #[getter]
    fn sub_lane(&self) -> Option<i32> {
        self.inner.sub_lane()
    }

    #[getter]
    fn lane_start_widths(&self) -> Vec<f64> {
        self.inner.lane_start_widths().to_vec()
    }

    #[getter]
    fn lane_end_widths(&self) -> Vec<f64> {
        self.inner.lane_end_widths().to_vec()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

pub(crate) fn lane_side_from_any(value: &Bound<'_, PyAny>) -> PyResult<LaneSide> {
    if value.is_none() {
        return Ok(LaneSide::Absent);
    }
    if let Ok(value) = value.extract::<i32>() {
        return Ok(LaneSide::Constant(value));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyLaneDef>>() {
        return Ok(LaneSide::Definitions(vec![value.inner.clone()]));
    }
    if let Ok(values) = value.try_iter() {
        let mut definitions = Vec::new();
        for value in values {
            let value = value?;
            definitions.push(
                value
                    .extract::<PyRef<'_, PyLaneDef>>()
                    .map_err(|_| {
                        PyTypeError::new_err("lane definitions must contain LaneDef instances")
                    })?
                    .inner
                    .clone(),
            );
        }
        return Ok(LaneSide::Definitions(definitions));
    }
    Err(PyTypeError::new_err(
        "lane input must be an integer, a LaneDef, or a list of LaneDef",
    ))
}

fn lane_defs_to_py(py: Python<'_>, definitions: Vec<LaneDef>) -> PyResult<Py<PyAny>> {
    let values = definitions
        .into_iter()
        .map(|inner| Py::new(py, PyLaneDef { inner }))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(py, values)?.into_any().unbind())
}

#[pyfunction]
#[pyo3(name = "_create_lane_lists")]
fn create_lane_lists_binding(
    py: Python<'_>,
    right: &Bound<'_, PyAny>,
    left: &Bound<'_, PyAny>,
    total_length: f64,
    default_lane_width: f64,
) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
    let (right, left) = create_lane_lists_core(
        lane_side_from_any(right)?,
        lane_side_from_any(left)?,
        total_length,
        default_lane_width,
    );
    Ok((lane_defs_to_py(py, right)?, lane_defs_to_py(py, left)?))
}

#[pyfunction]
fn create_lanes_merge_split(
    right_lane_def: &Bound<'_, PyAny>,
    left_lane_def: &Bound<'_, PyAny>,
    road_length: f64,
    center_road_mark: Option<&Bound<'_, PyAny>>,
    lane_width: f64,
    lane_width_end: Option<f64>,
) -> PyResult<PyLanes> {
    let center_road_mark = match center_road_mark.filter(|value| !value.is_none()) {
        Some(mark) => Some(
            mark.extract::<PyRef<'_, PyRoadMark>>()
                .map_err(|_| PyTypeError::new_err("center_road_mark is not of type RoadMark"))?
                .inner
                .clone(),
        ),
        None => None,
    };
    let lanes: Lanes = create_lanes_merge_split_core(
        lane_side_from_any(right_lane_def)?,
        lane_side_from_any(left_lane_def)?,
        road_length,
        center_road_mark,
        lane_width,
        lane_width_end,
    )
    .map_err(map_engine_error)?;
    Ok(PyLanes::from_inner(lanes))
}

#[pyfunction]
#[pyo3(name = "std_roadmark_solid")]
fn std_roadmark_solid_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_solid(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_broken")]
fn std_roadmark_broken_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_broken(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_broken_long_line")]
fn std_roadmark_broken_long_line_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_broken_long_line(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_broken_tight")]
fn std_roadmark_broken_tight_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_broken_tight(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_broken_broken")]
fn std_roadmark_broken_broken_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_broken_broken(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_solid_solid")]
fn std_roadmark_solid_solid_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_solid_solid(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_solid_broken")]
fn std_roadmark_solid_broken_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_solid_broken(),
    }
}

#[pyfunction]
#[pyo3(name = "std_roadmark_broken_solid")]
fn std_roadmark_broken_solid_binding() -> PyRoadMark {
    PyRoadMark {
        inner: std_roadmark_broken_solid(),
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLaneDef>()?;
    module.add_function(wrap_pyfunction!(create_lane_lists_binding, module)?)?;
    module.add_function(wrap_pyfunction!(create_lanes_merge_split, module)?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_solid_binding, module)?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_broken_binding, module)?)?;
    module.add_function(wrap_pyfunction!(
        std_roadmark_broken_long_line_binding,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_broken_tight_binding, module)?)?;
    module.add_function(wrap_pyfunction!(
        std_roadmark_broken_broken_binding,
        module
    )?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_solid_solid_binding, module)?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_solid_broken_binding, module)?)?;
    module.add_function(wrap_pyfunction!(std_roadmark_broken_solid_binding, module)?)?;
    Ok(())
}
