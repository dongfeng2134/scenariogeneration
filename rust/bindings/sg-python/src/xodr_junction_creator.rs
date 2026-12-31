use std::sync::MutexGuard;

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyModule};
use sg_engine::xodr::{
    CommonJunctionCreator, DirectJunctionCreator, LaneSelection, LaneSide, RoadConnection,
};

use crate::map_engine_error;
use crate::xodr_enums::PyContactPoint;
use crate::xodr_lane_def::PyLaneDef;
use crate::xodr_links::PyJunction;
use crate::xodr_opendrive::PyRoad;

fn lock_road(road: &PyRoad) -> PyResult<MutexGuard<'_, sg_engine::xodr::Road>> {
    road.inner
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE road state is poisoned"))
}

fn lane_selection(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<LaneSelection>> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(None);
    };
    if let Ok(id) = value.extract::<i32>() {
        return Ok(Some(LaneSelection::Ids(vec![id])));
    }
    if let Ok(values) = value.try_iter() {
        let mut ids = Vec::new();
        for id in values {
            ids.push(id?.extract::<i32>()?);
        }
        return Ok(Some(LaneSelection::Ids(ids)));
    }
    Err(PyTypeError::new_err(
        "lane ids must be an int or a list of ints",
    ))
}

fn parse_road_connection(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<RoadConnection>> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(None);
    };
    let value = value.extract::<String>()?;
    RoadConnection::parse(&value)
        .map(Some)
        .map_err(map_engine_error)
}

fn lane_side_to_py(py: Python<'_>, side: LaneSide) -> PyResult<Py<PyAny>> {
    match side {
        LaneSide::Definitions(definitions) => {
            if let Some(definition) = definitions.into_iter().next() {
                Ok(Py::new(py, PyLaneDef { inner: definition })?.into_any())
            } else {
                Ok(PyInt::new(py, 0).into_any().unbind())
            }
        }
        LaneSide::Constant(count) => Ok(PyInt::new(py, count).into_any().unbind()),
        LaneSide::Absent => Ok(PyInt::new(py, 0).into_any().unbind()),
    }
}

#[pyclass(name = "CommonJunctionCreator", module = "scenariogeneration.xodr")]
pub(crate) struct PyCommonJunctionCreator {
    pub(crate) inner: CommonJunctionCreator,
    incoming_handles: Vec<Py<PyRoad>>,
    connecting_handles: Vec<Py<PyRoad>>,
}

impl PyCommonJunctionCreator {
    pub(crate) fn connecting_handles(&mut self, py: Python<'_>) -> PyResult<Vec<Py<PyRoad>>> {
        let core_roads = self.inner.get_connecting_roads();
        while self.connecting_handles.len() < core_roads.len() {
            let index = self.connecting_handles.len();
            self.connecting_handles
                .push(Py::new(py, PyRoad::from_inner(core_roads[index].clone()))?);
        }
        Ok(self
            .connecting_handles
            .iter()
            .map(|road| road.clone_ref(py))
            .collect())
    }
}

#[pymethods]
impl PyCommonJunctionCreator {
    #[new]
    #[pyo3(signature = (id, name, startnum=100))]
    fn new(id: i32, name: String, startnum: i32) -> Self {
        Self {
            inner: CommonJunctionCreator::new(id, name, startnum),
            incoming_handles: Vec::new(),
            connecting_handles: Vec::new(),
        }
    }

    #[getter]
    fn id(&self) -> i32 {
        self.inner.id()
    }

    #[getter]
    fn startnum(&self) -> i32 {
        self.inner.start_number()
    }

    #[getter]
    fn junction(&self) -> PyJunction {
        PyJunction {
            inner: self.inner.junction().clone(),
        }
    }

    #[getter]
    fn incoming_roads(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .incoming_handles
            .iter()
            .map(|road| road.clone_ref(py).into_any())
            .collect::<Vec<_>>();
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    #[getter]
    fn junction_roads(&mut self, py: Python<'_>) -> PyResult<Vec<Py<PyRoad>>> {
        self.connecting_handles(py)
    }

    fn get_connecting_roads(&mut self, py: Python<'_>) -> PyResult<Vec<Py<PyRoad>>> {
        self.connecting_handles(py)
    }

    #[pyo3(signature = (road, x, y, heading, road_connection=None))]
    fn add_incoming_road_cartesian_geometry(
        &mut self,
        road: &Bound<'_, PyAny>,
        x: f64,
        y: f64,
        heading: f64,
        road_connection: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let road_handle = road;
        let road = road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("road is not of type Road"))?;
        let connection = parse_road_connection(road_connection)?;
        let mut road_inner = lock_road(&road)?;
        self.inner
            .add_incoming_road_cartesian_geometry(&mut road_inner, x, y, heading, connection)
            .map_err(map_engine_error)?;
        drop(road_inner);
        self.incoming_handles.push(road_handle.extract()?);
        Ok(())
    }

    #[pyo3(signature = (road, radius, angle, road_connection=None))]
    fn add_incoming_road_circular_geometry(
        &mut self,
        road: &Bound<'_, PyAny>,
        radius: f64,
        angle: f64,
        road_connection: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let road_handle = road;
        let road = road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("road is not of type Road"))?;
        let connection = parse_road_connection(road_connection)?;
        let mut road_inner = lock_road(&road)?;
        self.inner
            .add_incoming_road_circular_geometry(&mut road_inner, radius, angle, connection)
            .map_err(map_engine_error)?;
        drop(road_inner);
        self.incoming_handles.push(road_handle.extract()?);
        Ok(())
    }

    fn add_constant_elevation(&mut self, py: Python<'_>, height: f64) -> PyResult<()> {
        self.inner.add_constant_elevation(height);
        self.connecting_handles(py)?;
        for (index, handle) in self.connecting_handles.iter().enumerate() {
            let core_road = self.inner.get_connecting_roads()[index].clone();
            let pyroad = handle.bind(py).borrow();
            let mut road = lock_road(&pyroad)?;
            if road.planview().is_adjusted() {
                road.add_elevation(0.0, height, 0.0, 0.0, 0.0);
            } else {
                *road = core_road;
            }
        }
        Ok(())
    }

    #[pyo3(signature = (road_one_id, road_two_id, lane_one_id=None, lane_two_id=None))]
    fn add_connection(
        &mut self,
        py: Python<'_>,
        road_one_id: i32,
        road_two_id: i32,
        lane_one_id: Option<&Bound<'_, PyAny>>,
        lane_two_id: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        self.inner
            .add_connection(
                road_one_id,
                road_two_id,
                lane_selection(lane_one_id)?,
                lane_selection(lane_two_id)?,
            )
            .map_err(map_engine_error)?;
        let _ = self.connecting_handles(py);
        Ok(())
    }

    fn _get_minimum_lanes_to_connect(
        &self,
        incoming_road: &Bound<'_, PyAny>,
        linked_road: &Bound<'_, PyAny>,
    ) -> PyResult<(Vec<i32>, Vec<i32>)> {
        let incoming = incoming_road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("incoming_road is not of type Road"))?
            .snapshot(incoming_road.py())?;
        let linked = linked_road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("linked_road is not of type Road"))?
            .snapshot(linked_road.py())?;
        CommonJunctionCreator::minimum_lanes_to_connect(&incoming, &linked)
            .map_err(map_engine_error)
    }

    fn _get_contact_point_connecting_road(&self, road_id: i32) -> PyResult<PyContactPoint> {
        self.inner
            .contact_point_for_connecting_road(road_id)
            .map(|inner| PyContactPoint { inner })
            .map_err(map_engine_error)
    }

    fn _get_connecting_lane_section(&self, index: usize) -> PyResult<isize> {
        self.inner
            .connecting_lane_section(index)
            .map_err(map_engine_error)
    }

    #[pyo3(signature = (first_index, second_index, connecting_road_length, allow_empty_lane=false))]
    fn _get_lane_defs(
        &self,
        py: Python<'_>,
        first_index: usize,
        second_index: usize,
        connecting_road_length: f64,
        allow_empty_lane: bool,
    ) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
        let (left, right) = self
            .inner
            .get_lane_defs(
                first_index,
                second_index,
                connecting_road_length,
                allow_empty_lane,
            )
            .map_err(map_engine_error)?;
        Ok((lane_side_to_py(py, left)?, lane_side_to_py(py, right)?))
    }
}

#[pyclass(name = "DirectJunctionCreator", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyDirectJunctionCreator {
    pub(crate) inner: DirectJunctionCreator,
}

#[pymethods]
impl PyDirectJunctionCreator {
    #[new]
    fn new(id: i32, name: String) -> Self {
        Self {
            inner: DirectJunctionCreator::new(id, name),
        }
    }

    #[getter]
    fn id(&self) -> i32 {
        self.inner.id()
    }

    #[getter]
    fn junction(&self) -> PyJunction {
        PyJunction {
            inner: self.inner.junction().clone(),
        }
    }

    #[pyo3(signature = (incoming_road, linked_road, incoming_lane_ids=None, linked_lane_ids=None))]
    fn add_connection(
        &mut self,
        incoming_road: &Bound<'_, PyAny>,
        linked_road: &Bound<'_, PyAny>,
        incoming_lane_ids: Option<&Bound<'_, PyAny>>,
        linked_lane_ids: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let incoming = incoming_road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("incoming_road is not of type Road"))?;
        let linked = linked_road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("linked_road is not of type Road"))?;
        let incoming_lanes = lane_selection(incoming_lane_ids)?;
        let linked_lanes = lane_selection(linked_lane_ids)?;
        let mut incoming_inner = lock_road(&incoming)?;
        let mut linked_inner = lock_road(&linked)?;
        self.inner
            .add_connection(
                &mut incoming_inner,
                &mut linked_inner,
                incoming_lanes,
                linked_lanes,
            )
            .map_err(map_engine_error)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCommonJunctionCreator>()?;
    module.add_class::<PyDirectJunctionCreator>()?;
    Ok(())
}
