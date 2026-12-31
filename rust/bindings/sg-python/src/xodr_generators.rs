use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule, PyTuple};
use sg_engine::xodr::{
    RoadGeometry, create_junction as create_junction_core, create_road as create_road_core,
    create_straight_road as create_straight_road_core, standard_lane as standard_lane_core,
    std_roadmark_broken, std_roadmark_solid,
};

use crate::xodr_geometry::{PyAdjustablePlanview, PyLine, geometry_type_from_any};
use crate::xodr_lane::{PyLane, PyRoadMark};
use crate::xodr_lane_def::lane_side_from_any;
use crate::xodr_links::PyJunction;
use crate::xodr_opendrive::PyRoad;
use crate::{RemovedFunctionality, map_engine_error};

#[pyfunction]
#[pyo3(signature = (offset=3.0, rm=None))]
fn standard_lane(offset: f64, rm: Option<&Bound<'_, PyAny>>) -> PyResult<PyLane> {
    let roadmark = match rm.filter(|value| !value.is_none()) {
        Some(rm) => rm
            .extract::<PyRef<'_, PyRoadMark>>()
            .map_err(|_| PyTypeError::new_err("rm is not of type RoadMark"))?
            .inner
            .clone(),
        None => std_roadmark_broken(),
    };
    Ok(PyLane::from_inner(standard_lane_core(
        offset,
        Some(roadmark),
    )))
}

fn geometry_from_any(value: &Bound<'_, PyAny>) -> PyResult<RoadGeometry> {
    if let Ok(value) = value.extract::<PyRef<'_, PyAdjustablePlanview>>() {
        return Ok(RoadGeometry::Adjustable(value.inner.clone()));
    }
    if let Ok(values) = value.try_iter() {
        // A scalar OpenDRIVE geometry is not iterable; reaching this branch
        // means the caller supplied a sequence of geometries.
        let mut geometries = Vec::new();
        for value in values {
            geometries.push(geometry_type_from_any(&value?)?);
        }
        return Ok(RoadGeometry::Multiple(geometries));
    }
    Ok(RoadGeometry::Single(geometry_type_from_any(value)?))
}

fn geometry_length_text(value: &Bound<'_, PyAny>) -> Option<String> {
    if let Ok(line) = value.extract::<PyRef<'_, PyLine>>() {
        return Some(line.length_text.clone());
    }
    let mut saw_line = false;
    let mut all_integers = true;
    let mut total = 0i128;
    for item in value.try_iter().ok()? {
        let Ok(item) = item else {
            return None;
        };
        let Ok(line) = item.extract::<PyRef<'_, PyLine>>() else {
            all_integers = false;
            continue;
        };
        saw_line = true;
        match line.length_text.parse::<i128>() {
            Ok(length) => total += length,
            Err(_) => all_integers = false,
        }
    }
    (saw_line && all_integers).then(|| total.to_string())
}

fn call_argument<'py>(
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
    index: usize,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if index < args.len() {
        return Ok(Some(args.get_item(index)?));
    }
    if let Some(kwargs) = kwargs
        && kwargs.contains(name)?
    {
        return Ok(Some(kwargs.get_item(name)?.unwrap()));
    }
    Ok(None)
}

#[pyfunction]
#[pyo3(signature = (*args, **kwargs))]
fn create_road(args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<PyRoad> {
    let geometry = call_argument(args, kwargs, 0, "geometry")?
        .ok_or_else(|| PyTypeError::new_err("missing geometry"))?;
    let id = call_argument(args, kwargs, 1, "id")?
        .ok_or_else(|| PyTypeError::new_err("missing id"))?
        .extract::<i32>()?;
    let left_value = call_argument(args, kwargs, 2, "left_lanes")?;
    let right_value = call_argument(args, kwargs, 3, "right_lanes")?;
    let left = match left_value.as_ref() {
        None => 1.into(),
        Some(value) if value.is_none() => sg_engine::xodr::LaneSide::Absent,
        Some(value) => lane_side_from_any(value)?,
    };
    let right = match right_value.as_ref() {
        None => 1.into(),
        Some(value) if value.is_none() => sg_engine::xodr::LaneSide::Absent,
        Some(value) => lane_side_from_any(value)?,
    };
    let road_type = call_argument(args, kwargs, 4, "road_type")?
        .map(|value| value.extract::<i32>())
        .transpose()?
        .unwrap_or(-1);
    let center_value = call_argument(args, kwargs, 5, "center_road_mark")?;
    let center_mark = match center_value.as_ref() {
        None => Some(std_roadmark_solid()),
        Some(value) if value.is_none() => None,
        Some(mark) => Some(
            mark.extract::<PyRef<'_, PyRoadMark>>()
                .map_err(|_| PyTypeError::new_err("center_road_mark is not of type RoadMark"))?
                .inner
                .clone(),
        ),
    };
    let lane_width = call_argument(args, kwargs, 6, "lane_width")?
        .map(|value| value.extract::<f64>())
        .transpose()?
        .unwrap_or(3.0);
    let lane_width_end = call_argument(args, kwargs, 7, "lane_width_end")?
        .filter(|value| !value.is_none())
        .map(|value| value.extract::<f64>())
        .transpose()?;
    let length_text = geometry_length_text(&geometry);
    let road = create_road_core(
        geometry_from_any(&geometry)?,
        id,
        left,
        right,
        road_type,
        center_mark,
        lane_width,
        lane_width_end,
    )
    .map_err(map_engine_error)?;
    Ok(PyRoad::from_inner_with_length_text(road, length_text))
}

#[pyfunction]
#[pyo3(signature = (road_id, length=None, junction=-1, n_lanes=1, lane_offset=3.0))]
fn create_straight_road(
    road_id: i32,
    length: Option<&Bound<'_, PyAny>>,
    junction: i32,
    n_lanes: i32,
    lane_offset: f64,
) -> PyResult<PyRoad> {
    let (length, length_text) = match length.filter(|value| !value.is_none()) {
        Some(value) => (
            value.extract::<f64>()?,
            crate::xosc_parameters::python_string(value)?,
        ),
        None => (100.0, "100.0".to_owned()),
    };
    Ok(PyRoad::from_inner_with_length_text(
        create_straight_road_core(road_id, length, junction, n_lanes, lane_offset),
        Some(length_text),
    ))
}

fn road_snapshots(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
    argument: &str,
) -> PyResult<Vec<sg_engine::xodr::Road>> {
    let mut roads = Vec::new();
    for road in value
        .try_iter()
        .map_err(|_| PyTypeError::new_err(format!("{argument} must be an iterable of Road")))?
    {
        let road = road?.extract::<PyRef<'_, PyRoad>>().map_err(|_| {
            PyTypeError::new_err(format!("{argument} entries must be Road instances"))
        })?;
        roads.push(road.snapshot(py)?);
    }
    Ok(roads)
}

#[pyfunction]
#[pyo3(signature = (junction_roads, id, roads, name="my junction"))]
fn create_junction(
    py: Python<'_>,
    junction_roads: &Bound<'_, PyAny>,
    id: i32,
    roads: &Bound<'_, PyAny>,
    name: &str,
) -> PyResult<PyJunction> {
    let junction_roads = road_snapshots(py, junction_roads, "junction_roads")?;
    let roads = road_snapshots(py, roads, "roads")?;
    Ok(PyJunction {
        inner: create_junction_core(&junction_roads, id, &roads, name).map_err(map_engine_error)?,
    })
}

#[pyfunction]
#[pyo3(signature = (roads, id, name="my direct junction"))]
fn create_direct_junction(roads: &Bound<'_, PyAny>, id: i32, name: &str) -> PyResult<()> {
    let _ = (roads, id, name);
    Err(RemovedFunctionality::new_err(
        "The create_direct_junction has been removed, due to its very limited functionality, \
         please try the xodr.DirectJunctionCreator instead.",
    ))
}

#[pyfunction]
fn get_road_by_id(roads: &Bound<'_, PyAny>, id: i32) -> PyResult<Option<Py<PyRoad>>> {
    for road in roads
        .try_iter()
        .map_err(|_| PyTypeError::new_err("roads must be an iterable of Road"))?
    {
        let road = road?
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("road entries must be Road instances"))?;
        let road_id = road.bind(roads.py()).borrow().snapshot(roads.py())?.id();
        if road_id == id {
            return Ok(Some(road));
        }
    }
    Ok(None)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("STD_START_CLOTH", sg_engine::xodr::STD_START_CLOTH)?;
    module.add_function(wrap_pyfunction!(standard_lane, module)?)?;
    module.add_function(wrap_pyfunction!(create_road, module)?)?;
    module.add_function(wrap_pyfunction!(create_straight_road, module)?)?;
    module.add_function(wrap_pyfunction!(create_junction, module)?)?;
    module.add_function(wrap_pyfunction!(create_direct_junction, module)?)?;
    module.add_function(wrap_pyfunction!(get_road_by_id, module)?)?;
    Ok(())
}
