use std::collections::HashSet;

use crate::map_engine_error;
use crate::xodr_lane::PyLanes;
use crate::xodr_opendrive::PyRoad;
use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};
use sg_engine::xodr::{
    AdjustableRoadAdjuster as CoreAdjustableRoadAdjuster, ConnectionLayout,
    ContactPoint as CoreContactPoint, ElementType, ElevationRoadAdjuster, Pose,
    RoadAdjuster as CoreRoadAdjuster, RoadmarkRoadAdjuster,
    connection_lateral_offset as engine_connection_lateral_offset,
};

fn road_snapshot(py: Python<'_>, handle: &Py<PyRoad>) -> PyResult<sg_engine::xodr::Road> {
    handle.bind(py).borrow().snapshot(py)
}

fn unique_roads(
    py: Python<'_>,
    handles: &[Py<PyRoad>],
) -> PyResult<Vec<(Py<PyRoad>, sg_engine::xodr::Road)>> {
    let mut seen = HashSet::new();
    let mut roads = Vec::new();
    for handle in handles {
        let road = road_snapshot(py, handle)?;
        if seen.insert(road.id()) {
            roads.push((handle.clone_ref(py), road));
        }
    }
    Ok(roads)
}

fn commit_roads(py: Python<'_>, entries: &[(Py<PyRoad>, sg_engine::xodr::Road)]) -> PyResult<()> {
    for (handle, road) in entries {
        let pyroad = handle.bind(py).borrow();
        let mut guard = pyroad
            .inner
            .lock()
            .map_err(|_| PyRuntimeError::new_err("OpenDRIVE road state is poisoned"))?;
        *guard = road.clone();
    }
    Ok(())
}

fn road_has_reciprocal_link(
    main: &sg_engine::xodr::Road,
    neighbor: &sg_engine::xodr::Road,
    at_end: bool,
) -> PyResult<Option<ConnectionLayout>> {
    let link = if at_end {
        main.successor()
    } else {
        main.predecessor()
    };
    let direct = if at_end {
        main.succ_direct_junctions()
    } else {
        main.pred_direct_junctions()
    };
    if direct.contains_key(&neighbor.id()) {
        let junction_id = link
            .filter(|link| link.element_type() == Some(ElementType::Junction))
            .map(|link| link.element_id().to_owned());
        let neighbor_from_end = neighbor.succ_direct_junctions().contains_key(&main.id())
            || (!neighbor.pred_direct_junctions().contains_key(&main.id())
                && neighbor.successor().is_some_and(|candidate| {
                    candidate.element_type() == Some(ElementType::Junction)
                        && junction_id.as_deref() == Some(candidate.element_id())
                }));
        return Ok(Some(ConnectionLayout::direct(at_end, neighbor_from_end)));
    }
    let Some(link) = link else {
        return Ok(None);
    };
    if link.element_type() != Some(ElementType::Road)
        || link.element_id() != neighbor.id().to_string()
    {
        return Ok(None);
    }
    let back = match link.contact_point() {
        Some(CoreContactPoint::Start) => neighbor.predecessor(),
        Some(CoreContactPoint::End) => neighbor.successor(),
        None => None,
    };
    let (back_type, back_id) = if main.road_type() == -1 {
        (ElementType::Road, main.id().to_string())
    } else {
        (ElementType::Junction, main.road_type().to_string())
    };
    let links_back = |candidate: Option<&sg_engine::xodr::Link>| {
        candidate.is_some_and(|candidate| {
            candidate.element_type() == Some(back_type) && candidate.element_id() == back_id
        })
    };
    if !links_back(neighbor.predecessor()) && !links_back(neighbor.successor()) {
        let expected = if main.road_type() == -1 {
            format!("road {}", main.id())
        } else {
            format!("junction {}", main.road_type())
        };
        return Err(crate::UndefinedRoadNetwork::new_err(format!(
            "Road {} does not link back to {expected}.",
            neighbor.id()
        )));
    }
    let main_end = if at_end {
        CoreContactPoint::End
    } else {
        CoreContactPoint::Start
    };
    let consistent = links_back(back)
        && (main.road_type() != -1
            || back.and_then(sg_engine::xodr::Link::contact_point) == Some(main_end));
    if !consistent {
        return Err(crate::MixingDrivingDirection::new_err(format!(
            "road {} and road {} have a mismatch in connections.",
            main.id(),
            neighbor.id()
        )));
    }
    Ok(Some(ConnectionLayout::new(
        at_end,
        link.contact_point() == Some(CoreContactPoint::End),
    )))
}

fn pose_at(road: &sg_engine::xodr::Road, at_end: bool) -> (f64, f64, f64) {
    if at_end {
        road.planview().end_pose()
    } else {
        road.planview().start_pose()
    }
}

fn wrap_angle(angle: f64) -> f64 {
    let mut value = angle % (2.0 * std::f64::consts::PI);
    if value < 0.0 {
        value += 2.0 * std::f64::consts::PI;
    }
    value
}

fn pose_mismatch_value(
    main: &sg_engine::xodr::Road,
    neighbor: &sg_engine::xodr::Road,
    layout: ConnectionLayout,
) -> (f64, f64) {
    let mut distance: f64 = 0.0;
    let mut heading: f64 = 0.0;
    for target_is_main in [true, false] {
        let (source_road, source_at_end, target_road, target_at_end) = if target_is_main {
            (
                neighbor,
                layout.neighbor_from_end,
                main,
                layout.main_from_end,
            )
        } else {
            (
                main,
                layout.main_from_end,
                neighbor,
                layout.neighbor_from_end,
            )
        };
        let (sx, sy, sh) = pose_at(source_road, source_at_end);
        let expected_h = if source_at_end {
            wrap_angle(sh)
        } else {
            wrap_angle(sh + std::f64::consts::PI)
        };
        let (tx, ty, th) = pose_at(target_road, target_at_end);
        let actual_h = if target_at_end {
            wrap_angle(th + std::f64::consts::PI)
        } else {
            wrap_angle(th)
        };
        distance = distance.max(((sx - tx).powi(2) + (sy - ty).powi(2)).sqrt());
        let difference = wrap_angle(expected_h - actual_h);
        heading = heading.max(difference.min(2.0 * std::f64::consts::PI - difference));
    }
    (distance, heading)
}

#[pyclass(
    name = "ConnectionLayout",
    module = "scenariogeneration.xodr.road_linkers"
)]
#[derive(Clone, Copy)]
pub(crate) struct PyConnectionLayout {
    pub(crate) inner: ConnectionLayout,
}

#[pymethods]
impl PyConnectionLayout {
    #[new]
    #[pyo3(signature = (main_from_end, neighbor_from_end, direct_junction=false))]
    fn new(main_from_end: bool, neighbor_from_end: bool, direct_junction: bool) -> Self {
        Self {
            inner: ConnectionLayout {
                main_from_end,
                neighbor_from_end,
                direct_junction,
            },
        }
    }

    #[getter]
    fn main_from_end(&self) -> bool {
        self.inner.main_from_end
    }

    #[getter]
    fn neighbor_from_end(&self) -> bool {
        self.inner.neighbor_from_end
    }

    #[getter]
    fn direct_junction(&self) -> bool {
        self.inner.direct_junction
    }

    #[getter]
    fn head_on(&self) -> bool {
        self.inner.head_on()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "_Connection", module = "scenariogeneration.xodr.road_linkers")]
pub(crate) struct PyRoadConnection {
    pub(crate) main: Option<Py<PyRoad>>,
    pub(crate) neighbor: Py<PyRoad>,
    pub(crate) layout: ConnectionLayout,
}

fn geometry_connection_lateral_offset(
    py: Python<'_>,
    main: &Py<PyRoad>,
    neighbor: &Py<PyRoad>,
    layout: ConnectionLayout,
    target_is_main: bool,
) -> PyResult<f64> {
    let main_road = road_snapshot(py, main)?;
    let neighbor_road = road_snapshot(py, neighbor)?;
    let main_pose = Pose::of(&main_road, layout.main_from_end);
    let neighbor_pose = Pose::of(&neighbor_road, layout.neighbor_from_end);
    let (source_id, target_id, source_pose, target_pose) = if target_is_main {
        (neighbor_road.id(), main_road.id(), neighbor_pose, main_pose)
    } else {
        (main_road.id(), neighbor_road.id(), main_pose, neighbor_pose)
    };
    let along = source_pose.along(target_pose);
    if along.abs() > 1e-3 {
        let warnings = py.import("warnings")?;
        warnings.call_method1(
            "warn",
            (format!(
                "Road {target_id} and road {source_id} do not touch (the contact points are \
                 {along:.3} m apart along the road), the profiles may not match."
            ),),
        )?;
    }
    Ok(source_pose.lateral(target_pose))
}

#[pyclass(
    name = "_OffsetCalculator",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyOffsetCalculator {
    main: Option<Py<PyRoad>>,
    neighbor: Py<PyRoad>,
    layout: ConnectionLayout,
}

#[pymethods]
impl PyOffsetCalculator {
    fn calc_lane_offset_for_neighbor(&self, py: Python<'_>) -> PyResult<f64> {
        let main = self.main.as_ref().unwrap_or(&self.neighbor);
        let main_road = road_snapshot(py, main)?;
        let neighbor_road = road_snapshot(py, &self.neighbor)?;
        if !self.layout.direct_junction
            && main_road.road_type() == -1
            && neighbor_road.road_type() != -1
        {
            Ok(engine_connection_lateral_offset(
                &neighbor_road,
                &main_road,
                self.layout.neighbor_from_end,
                self.layout.main_from_end,
                false,
            ))
        } else {
            Ok(engine_connection_lateral_offset(
                &main_road,
                &neighbor_road,
                self.layout.main_from_end,
                self.layout.neighbor_from_end,
                self.layout.direct_junction,
            ))
        }
    }
}

#[pymethods]
impl PyRoadConnection {
    #[getter]
    fn layout(&self) -> PyConnectionLayout {
        PyConnectionLayout { inner: self.layout }
    }

    #[getter]
    fn main_road(&self, py: Python<'_>) -> Option<Py<PyRoad>> {
        self.main.as_ref().map(|road| road.clone_ref(py))
    }

    #[getter]
    fn neighbor(&self, py: Python<'_>) -> Py<PyRoad> {
        self.neighbor.clone_ref(py)
    }

    #[getter]
    fn connection(&self, py: Python<'_>) -> PyResult<Py<PyRoadConnection>> {
        Py::new(
            py,
            PyRoadConnection {
                main: self.main.as_ref().map(|road| road.clone_ref(py)),
                neighbor: self.neighbor.clone_ref(py),
                layout: self.layout,
            },
        )
    }

    #[getter]
    fn _offset_calc(&self, py: Python<'_>) -> PyResult<Py<PyOffsetCalculator>> {
        Py::new(
            py,
            PyOffsetCalculator {
                main: self.main.as_ref().map(|road| road.clone_ref(py)),
                neighbor: self.neighbor.clone_ref(py),
                layout: self.layout,
            },
        )
    }

    #[pyo3(signature = (target_is_main=true))]
    fn lateral_offset(&self, py: Python<'_>, target_is_main: bool) -> PyResult<f64> {
        let main = self.main.as_ref().unwrap_or(&self.neighbor);
        geometry_connection_lateral_offset(py, main, &self.neighbor, self.layout, target_is_main)
    }

    fn pose_mismatch(&self, py: Python<'_>) -> PyResult<(f64, f64)> {
        let main = match &self.main {
            Some(main) => road_snapshot(py, main)?,
            None => road_snapshot(py, &self.neighbor)?,
        };
        let neighbor = road_snapshot(py, &self.neighbor)?;
        Ok(pose_mismatch_value(&main, &neighbor, self.layout))
    }
}

fn connection_for(
    py: Python<'_>,
    main: &Py<PyRoad>,
    neighbor: &Py<PyRoad>,
    _at_end: bool,
    layout: ConnectionLayout,
) -> PyRoadConnection {
    PyRoadConnection {
        main: Some(main.clone_ref(py)),
        neighbor: neighbor.clone_ref(py),
        layout,
    }
}

fn layout_for_side(
    py: Python<'_>,
    main: &Py<PyRoad>,
    neighbor: &Py<PyRoad>,
    at_end: bool,
) -> PyResult<Option<ConnectionLayout>> {
    let main = road_snapshot(py, main)?;
    let neighbor = road_snapshot(py, neighbor)?;
    road_has_reciprocal_link(&main, &neighbor, at_end)
}

fn junction_layout(
    main: &sg_engine::xodr::Road,
    neighbor: &sg_engine::xodr::Road,
    at_end: bool,
) -> PyResult<ConnectionLayout> {
    let direct = if at_end {
        main.succ_direct_junctions()
    } else {
        main.pred_direct_junctions()
    };
    if direct.contains_key(&neighbor.id()) {
        let link = if at_end {
            main.successor()
        } else {
            main.predecessor()
        };
        let junction_id = link.map(|link| link.element_id().to_owned());
        let neighbor_from_end = neighbor.succ_direct_junctions().contains_key(&main.id())
            || (!neighbor.pred_direct_junctions().contains_key(&main.id())
                && neighbor.successor().is_some_and(|candidate| {
                    candidate.element_type() == Some(ElementType::Junction)
                        && junction_id.as_deref() == Some(candidate.element_id())
                }));
        return Ok(ConnectionLayout::direct(at_end, neighbor_from_end));
    }
    let link = if at_end {
        main.successor()
    } else {
        main.predecessor()
    };
    let Some(junction_id) = link
        .filter(|link| link.element_type() == Some(ElementType::Junction))
        .map(|link| link.element_id())
    else {
        return Err(crate::UndefinedRoadNetwork::new_err(format!(
            "Road {} has no junction link for road {}.",
            main.id(),
            neighbor.id()
        )));
    };
    if neighbor.road_type().to_string() != junction_id {
        return Err(crate::UndefinedRoadNetwork::new_err(format!(
            "Road {} is not a connecting road of junction {}.",
            neighbor.id(),
            junction_id
        )));
    }
    let connecting_from_end = if neighbor.predecessor().is_some_and(|link| {
        link.element_type() == Some(ElementType::Road) && link.element_id() == main.id().to_string()
    }) {
        false
    } else if neighbor.successor().is_some_and(|link| {
        link.element_type() == Some(ElementType::Road) && link.element_id() == main.id().to_string()
    }) {
        true
    } else {
        return Err(crate::UndefinedRoadNetwork::new_err(format!(
            "Connecting road {} is not linked to road {}.",
            neighbor.id(),
            main.id()
        )));
    };
    Ok(ConnectionLayout::new(connecting_from_end, at_end))
}

fn undefined_road_network(message: impl Into<String>) -> PyErr {
    crate::UndefinedRoadNetwork::new_err(message.into())
}

fn optional_road(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<Py<PyRoad>>> {
    match value.filter(|value| !value.is_none()) {
        Some(value) => {
            Ok(Some(value.extract::<Py<PyRoad>>().map_err(|_| {
                PyTypeError::new_err("road input is not of type Road")
            })?))
        }
        None => Ok(None),
    }
}

fn road_list(value: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<Py<PyRoad>>> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(Vec::new());
    };
    let mut roads = Vec::new();
    for item in value
        .try_iter()
        .map_err(|_| PyTypeError::new_err("road neighbors must be an iterable of Road"))?
    {
        roads.push(
            item?
                .extract::<Py<PyRoad>>()
                .map_err(|_| PyTypeError::new_err("road neighbor is not of type Road"))?,
        );
    }
    Ok(roads)
}

fn side_link(road: &sg_engine::xodr::Road, at_end: bool) -> Option<&sg_engine::xodr::Link> {
    if at_end {
        road.successor()
    } else {
        road.predecessor()
    }
}

fn is_road_link_to(road: &sg_engine::xodr::Road, at_end: bool, neighbor_id: i32) -> bool {
    side_link(road, at_end).is_some_and(|link| {
        link.element_type() == Some(ElementType::Road)
            && link.element_id() == neighbor_id.to_string()
    })
}

fn road_connection(
    py: Python<'_>,
    main: &Py<PyRoad>,
    predecessor: &Option<Py<PyRoad>>,
    successor: &Option<Py<PyRoad>>,
    at_end: bool,
) -> PyResult<Option<PyRoadConnection>> {
    let neighbor = if at_end { successor } else { predecessor };
    let Some(neighbor) = neighbor else {
        return Ok(None);
    };
    let Some(layout) = layout_for_side(py, main, neighbor, at_end)? else {
        return Ok(None);
    };
    Ok(Some(connection_for(py, main, neighbor, at_end, layout)))
}

#[pyclass(
    name = "BaseAdjusterFactory",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyBaseAdjusterFactory {
    main: Py<PyRoad>,
    pre: Option<Py<PyRoad>>,
    suc: Option<Py<PyRoad>>,
    pre_junction_neighbors: Vec<Py<PyRoad>>,
    suc_junction_neighbors: Vec<Py<PyRoad>>,
}

impl PyBaseAdjusterFactory {
    fn candidates_for_side(
        &self,
        py: Python<'_>,
        at_end: bool,
    ) -> PyResult<Vec<(Py<PyRoad>, ConnectionLayout)>> {
        let main = road_snapshot(py, &self.main)?;
        let link = side_link(&main, at_end);
        let Some(link) = link else {
            return Err(undefined_road_network(format!(
                "An AdjustablePlanview needs both a predecessor and a successor (road {}).",
                main.id()
            )));
        };
        match link.element_type() {
            Some(ElementType::Road) => {
                let neighbor = if at_end { &self.suc } else { &self.pre };
                let Some(neighbor) = neighbor else {
                    return Err(undefined_road_network(format!(
                        "An AdjustablePlanview needs both a predecessor and a successor road (road {}).",
                        main.id()
                    )));
                };
                let layout =
                    layout_for_side(py, &self.main, neighbor, at_end)?.ok_or_else(|| {
                        undefined_road_network(format!(
                            "Road {} and its neighbor {} are not linked consistently.",
                            main.id(),
                            link.element_id()
                        ))
                    })?;
                Ok(vec![(neighbor.clone_ref(py), layout)])
            }
            Some(ElementType::Junction) => {
                let neighbors = if at_end {
                    &self.suc_junction_neighbors
                } else {
                    &self.pre_junction_neighbors
                };
                if neighbors.is_empty() {
                    return Err(undefined_road_network(format!(
                        "Road {} (AdjustablePlanview) has no road connected to it through junction {}.",
                        main.id(),
                        link.element_id()
                    )));
                }
                let mut candidates = Vec::new();
                for neighbor in neighbors {
                    let neighbor_road = road_snapshot(py, neighbor)?;
                    let layout = if let Some(layout) =
                        road_has_reciprocal_link(&main, &neighbor_road, at_end)?
                    {
                        layout
                    } else {
                        junction_layout(&main, &neighbor_road, at_end)?
                    };
                    candidates.push((neighbor.clone_ref(py), layout));
                }
                Ok(candidates)
            }
            _ => Err(undefined_road_network(format!(
                "An AdjustablePlanview needs both a predecessor and a successor (road {}).",
                main.id()
            ))),
        }
    }

    fn side_connections(&self, py: Python<'_>, at_end: bool) -> PyResult<Vec<PyRoadConnection>> {
        let main = road_snapshot(py, &self.main)?;
        let Some(link) = side_link(&main, at_end) else {
            return Ok(Vec::new());
        };
        if link.element_type() == Some(ElementType::Road) {
            let neighbor = if at_end { &self.suc } else { &self.pre };
            let Some(neighbor) = neighbor else {
                return Ok(Vec::new());
            };
            let neighbor_road = road_snapshot(py, neighbor)?;
            if !is_road_link_to(&main, at_end, neighbor_road.id()) {
                return Ok(Vec::new());
            }
            let Some(layout) = road_has_reciprocal_link(&main, &neighbor_road, at_end)? else {
                return Ok(Vec::new());
            };
            return Ok(vec![connection_for(
                py, &self.main, neighbor, at_end, layout,
            )]);
        }
        if link.element_type() != Some(ElementType::Junction) {
            return Ok(Vec::new());
        }
        let neighbors = if at_end {
            &self.suc_junction_neighbors
        } else {
            &self.pre_junction_neighbors
        };
        let mut connections = Vec::new();
        for neighbor in neighbors {
            let neighbor_road = road_snapshot(py, neighbor)?;
            let mut layout =
                if let Some(layout) = road_has_reciprocal_link(&main, &neighbor_road, at_end)? {
                    layout
                } else {
                    match junction_layout(&main, &neighbor_road, at_end) {
                        Ok(layout) => layout,
                        Err(_) => continue,
                    }
                };
            if neighbor_road.road_type() != -1
                && neighbor_road.road_type().to_string() == link.element_id()
            {
                layout = ConnectionLayout::new(at_end, layout.main_from_end);
            }
            connections.push(connection_for(py, &self.main, neighbor, at_end, layout));
        }
        Ok(connections)
    }

    fn direct_neighbors(&self, py: Python<'_>, at_end: bool) -> PyResult<Vec<PyRoadConnection>> {
        let main = road_snapshot(py, &self.main)?;
        let direct = if at_end {
            main.succ_direct_junctions()
        } else {
            main.pred_direct_junctions()
        };
        let linked = if at_end { &self.suc } else { &self.pre };
        let linked_id = linked
            .as_ref()
            .map(|road| road_snapshot(py, road).map(|road| road.id()))
            .transpose()?;
        let neighbors = if at_end {
            &self.suc_junction_neighbors
        } else {
            &self.pre_junction_neighbors
        };
        let mut connections = Vec::new();
        for neighbor in neighbors {
            let neighbor_road = road_snapshot(py, neighbor)?;
            if linked_id == Some(neighbor_road.id()) || !direct.contains_key(&neighbor_road.id()) {
                continue;
            }
            let layout = junction_layout(&main, &neighbor_road, at_end)?;
            connections.push(connection_for(py, &self.main, neighbor, at_end, layout));
        }
        Ok(connections)
    }
}

fn road_adjuster_snapshot(
    py: Python<'_>,
    main: &Py<PyRoad>,
    predecessor: Option<&Py<PyRoad>>,
    successor: Option<&Py<PyRoad>>,
) -> PyResult<(CoreRoadAdjuster, Vec<Py<PyRoad>>)> {
    let main_road = road_snapshot(py, main)?;
    let predecessor_road = predecessor
        .map(|road| road_snapshot(py, road))
        .transpose()?;
    let successor_road = successor.map(|road| road_snapshot(py, road)).transpose()?;
    let core = CoreRoadAdjuster::new(
        &main_road,
        predecessor_road.as_ref(),
        successor_road.as_ref(),
    );
    let mut handles = vec![main.clone_ref(py)];
    if let Some(predecessor) = predecessor {
        handles.push(predecessor.clone_ref(py));
    }
    if let Some(successor) = successor {
        handles.push(successor.clone_ref(py));
    }
    Ok((core, handles))
}

fn adjust_roads_with_core(
    py: Python<'_>,
    core: &mut CoreRoadAdjuster,
    handles: &[Py<PyRoad>],
) -> PyResult<usize> {
    let entries = unique_roads(py, handles)?;
    let mut roads: Vec<_> = entries.iter().map(|(_, road)| road.clone()).collect();
    let adjusted = core.adjust_roads(&mut roads);
    let updated: Vec<_> = entries
        .into_iter()
        .zip(roads)
        .map(|((handle, _), road)| (handle, road))
        .collect();
    commit_roads(py, &updated)?;
    Ok(adjusted)
}

fn check_roads_with_core(
    py: Python<'_>,
    core: &CoreRoadAdjuster,
    handles: &[Py<PyRoad>],
) -> PyResult<Vec<String>> {
    let entries = unique_roads(py, handles)?;
    let roads: Vec<_> = entries.into_iter().map(|(_, road)| road).collect();
    Ok(core.check(&roads))
}

#[pyclass(
    name = "SimpleRoadAdjuster",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PySimpleRoadAdjuster {
    main: Py<PyRoad>,
    predecessor: Option<Py<PyRoad>>,
    successor: Option<Py<PyRoad>>,
    predecessor_connection: Option<PyRoadConnection>,
    successor_connection: Option<PyRoadConnection>,
    core: CoreRoadAdjuster,
    handles: Vec<Py<PyRoad>>,
}

impl PySimpleRoadAdjuster {
    fn new(
        py: Python<'_>,
        main: Py<PyRoad>,
        predecessor: Option<Py<PyRoad>>,
        successor: Option<Py<PyRoad>>,
        predecessor_connection: Option<PyRoadConnection>,
        successor_connection: Option<PyRoadConnection>,
    ) -> PyResult<Self> {
        let (core, handles) =
            road_adjuster_snapshot(py, &main, predecessor.as_ref(), successor.as_ref())?;
        Ok(Self {
            main,
            predecessor,
            successor,
            predecessor_connection,
            successor_connection,
            core,
            handles,
        })
    }

    fn connection_to_py(
        py: Python<'_>,
        connection: &Option<PyRoadConnection>,
    ) -> PyResult<Option<Py<PyRoadConnection>>> {
        connection
            .as_ref()
            .map(|connection| {
                Py::new(
                    py,
                    PyRoadConnection {
                        main: connection.main.as_ref().map(|road| road.clone_ref(py)),
                        neighbor: connection.neighbor.clone_ref(py),
                        layout: connection.layout,
                    },
                )
            })
            .transpose()
    }
}

#[pymethods]
impl PySimpleRoadAdjuster {
    fn adjust_roads(&mut self, py: Python<'_>) -> PyResult<usize> {
        adjust_roads_with_core(py, &mut self.core, &self.handles)
    }

    fn check(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        check_roads_with_core(py, &self.core, &self.handles)
    }

    fn priority(&self) -> Option<i32> {
        Some(1)
    }

    #[getter]
    fn main(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn main_road(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn predecessor(&self, py: Python<'_>) -> Option<Py<PyRoad>> {
        self.predecessor.as_ref().map(|road| road.clone_ref(py))
    }

    #[getter]
    fn successor(&self, py: Python<'_>) -> Option<Py<PyRoad>> {
        self.successor.as_ref().map(|road| road.clone_ref(py))
    }

    #[getter]
    fn predecessor_connection(&self, py: Python<'_>) -> PyResult<Option<Py<PyRoadConnection>>> {
        Self::connection_to_py(py, &self.predecessor_connection)
    }

    #[getter]
    fn successor_connection(&self, py: Python<'_>) -> PyResult<Option<Py<PyRoadConnection>>> {
        Self::connection_to_py(py, &self.successor_connection)
    }
}

#[pyclass(
    name = "AdjustableLinkData",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyAdjustableData {
    pub(crate) neighbor: Py<PyRoad>,
    pub(crate) layout: ConnectionLayout,
}

#[pymethods]
impl PyAdjustableData {
    #[getter]
    fn layout(&self) -> PyConnectionLayout {
        PyConnectionLayout { inner: self.layout }
    }

    #[getter]
    fn neighbor_road(&self, py: Python<'_>) -> Py<PyRoad> {
        self.neighbor.clone_ref(py)
    }

    #[getter]
    fn neighbor(&self, py: Python<'_>) -> Py<PyRoad> {
        self.neighbor.clone_ref(py)
    }
}

#[pyclass(
    name = "AdjustableRoadAdjuster",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyAdjustableRoadAdjuster {
    main: Py<PyRoad>,
    predecessor_candidates: Vec<(Py<PyRoad>, ConnectionLayout)>,
    successor_candidates: Vec<(Py<PyRoad>, ConnectionLayout)>,
    predecessor_index: usize,
    successor_index: usize,
}

impl PyAdjustableRoadAdjuster {
    fn new(
        py: Python<'_>,
        main: Py<PyRoad>,
        predecessor_candidates: Vec<(Py<PyRoad>, ConnectionLayout)>,
        successor_candidates: Vec<(Py<PyRoad>, ConnectionLayout)>,
    ) -> Self {
        let _ = py;
        Self {
            main,
            predecessor_candidates,
            successor_candidates,
            predecessor_index: 0,
            successor_index: 0,
        }
    }

    fn data(
        &self,
        py: Python<'_>,
        side: &[(Py<PyRoad>, ConnectionLayout)],
        index: usize,
    ) -> Option<PyAdjustableData> {
        side.get(index).map(|(neighbor, layout)| PyAdjustableData {
            neighbor: neighbor.clone_ref(py),
            layout: *layout,
        })
    }
}

fn extract_connections(value: &Bound<'_, PyAny>) -> PyResult<Vec<Py<PyRoadConnection>>> {
    let mut connections = Vec::new();
    for item in value
        .try_iter()
        .map_err(|_| PyTypeError::new_err("connections must be an iterable of road connections"))?
    {
        connections.push(
            item?
                .extract::<Py<PyRoadConnection>>()
                .map_err(|_| PyTypeError::new_err("connection is not a road connection"))?,
        );
    }
    Ok(connections)
}

fn wrap_connections(
    py: Python<'_>,
    connections: Vec<PyRoadConnection>,
) -> PyResult<Vec<Py<PyRoadConnection>>> {
    connections
        .into_iter()
        .map(|connection| Py::new(py, connection))
        .collect()
}

#[pyclass(
    name = "ElevationRoadAdjuster",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyElevationRoadAdjuster {
    main: Py<PyRoad>,
    predecessor_connections: Vec<Py<PyRoadConnection>>,
    successor_connections: Vec<Py<PyRoadConnection>>,
    core: ElevationRoadAdjuster,
    handles: Vec<Py<PyRoad>>,
}

impl PyElevationRoadAdjuster {
    fn from_connections(
        py: Python<'_>,
        domain: &str,
        main: Py<PyRoad>,
        predecessor_connections: Vec<Py<PyRoadConnection>>,
        successor_connections: Vec<Py<PyRoadConnection>>,
    ) -> PyResult<Self> {
        let main_road = road_snapshot(py, &main)?;
        let all: Vec<_> = predecessor_connections
            .iter()
            .chain(&successor_connections)
            .collect();
        let mut neighbor_ids = Vec::new();
        for connection in &all {
            let road = road_snapshot(py, &connection.bind(py).borrow().neighbor)?;
            if !neighbor_ids.contains(&road.id()) {
                neighbor_ids.push(road.id());
            }
        }
        let core = ElevationRoadAdjuster::new(domain, &main_road, neighbor_ids)
            .map_err(map_engine_error)?;
        let mut handles = vec![main.clone_ref(py)];
        for connection in all {
            let neighbor = connection.bind(py).borrow().neighbor.clone_ref(py);
            let id = road_snapshot(py, &neighbor)?.id();
            if handles.iter().all(|handle| {
                road_snapshot(py, handle)
                    .map(|road| road.id() != id)
                    .unwrap_or(false)
            }) {
                handles.push(neighbor);
            }
        }
        Ok(Self {
            main,
            predecessor_connections,
            successor_connections,
            core,
            handles,
        })
    }
}

#[pymethods]
impl PyElevationRoadAdjuster {
    #[new]
    #[pyo3(signature = (domain, main, predecessor_connections, successor_connections))]
    fn new(
        py: Python<'_>,
        domain: &str,
        main: &Bound<'_, PyAny>,
        predecessor_connections: &Bound<'_, PyAny>,
        successor_connections: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let main = main
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("main is not of type Road"))?;
        Self::from_connections(
            py,
            domain,
            main,
            extract_connections(predecessor_connections)?,
            extract_connections(successor_connections)?,
        )
    }

    fn adjust_roads(&mut self, py: Python<'_>) -> PyResult<usize> {
        let entries = unique_roads(py, &self.handles)?;
        let mut roads: Vec<_> = entries.iter().map(|(_, road)| road.clone()).collect();
        let adjusted = self
            .core
            .adjust_roads(&mut roads)
            .map_err(map_engine_error)?;
        let updated: Vec<_> = entries
            .into_iter()
            .zip(roads)
            .map(|((handle, _), road)| (handle, road))
            .collect();
        commit_roads(py, &updated)?;
        Ok(adjusted)
    }

    fn check(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        let entries = unique_roads(py, &self.handles)?;
        let roads: Vec<_> = entries.into_iter().map(|(_, road)| road).collect();
        self.core.check(&roads).map_err(map_engine_error)
    }

    fn priority(&self, py: Python<'_>) -> PyResult<Option<i32>> {
        let entries = unique_roads(py, &self.handles)?;
        let roads: Vec<_> = entries.into_iter().map(|(_, road)| road).collect();
        Ok(self.core.priority(&roads))
    }

    #[getter]
    fn main(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn main_road(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn predecessor_connections(&self, py: Python<'_>) -> Vec<Py<PyRoadConnection>> {
        self.predecessor_connections
            .iter()
            .map(|connection| connection.clone_ref(py))
            .collect()
    }

    #[getter]
    fn successor_connections(&self, py: Python<'_>) -> Vec<Py<PyRoadConnection>> {
        self.successor_connections
            .iter()
            .map(|connection| connection.clone_ref(py))
            .collect()
    }
}

#[pyclass(
    name = "RoadmarkRoadAdjuster",
    module = "scenariogeneration.xodr.road_linkers"
)]
pub(crate) struct PyRoadmarkRoadAdjuster {
    main: Py<PyRoad>,
    predecessor_connections: Vec<Py<PyRoadConnection>>,
    successor_connections: Vec<Py<PyRoadConnection>>,
    core: RoadmarkRoadAdjuster,
    handles: Vec<Py<PyRoad>>,
}

impl PyRoadmarkRoadAdjuster {
    fn from_connections(
        py: Python<'_>,
        main: Py<PyRoad>,
        predecessor_connections: Vec<Py<PyRoadConnection>>,
        successor_connections: Vec<Py<PyRoadConnection>>,
    ) -> PyResult<Self> {
        let main_road = road_snapshot(py, &main)?;
        let mut neighbor_ids = Vec::new();
        for connection in predecessor_connections.iter().chain(&successor_connections) {
            let road = road_snapshot(py, &connection.bind(py).borrow().neighbor)?;
            if !neighbor_ids.contains(&road.id()) {
                neighbor_ids.push(road.id());
            }
        }
        let core = RoadmarkRoadAdjuster::new(&main_road, neighbor_ids);
        let mut handles = vec![main.clone_ref(py)];
        let mut seen = HashSet::from([main_road.id()]);
        for connection in predecessor_connections.iter().chain(&successor_connections) {
            let neighbor = connection.bind(py).borrow().neighbor.clone_ref(py);
            if seen.insert(road_snapshot(py, &neighbor)?.id()) {
                handles.push(neighbor);
            }
        }
        Ok(Self {
            main,
            predecessor_connections,
            successor_connections,
            core,
            handles,
        })
    }
}

#[pyclass(name = "RoadBuilder", module = "scenariogeneration.xodr.road_linkers")]
pub(crate) struct PyRoadBuilder {
    roads: Vec<Py<PyRoad>>,
}

impl PyRoadBuilder {
    fn linked_handle(
        py: Python<'_>,
        road: &sg_engine::xodr::Road,
        at_end: bool,
        entries: &[(Py<PyRoad>, sg_engine::xodr::Road)],
    ) -> Option<Py<PyRoad>> {
        let link = side_link(road, at_end)?;
        if link.element_type() != Some(ElementType::Road) {
            return None;
        }
        let id = link.element_id().parse::<i32>().ok()?;
        entries
            .iter()
            .find(|(_, candidate)| candidate.id() == id)
            .map(|(handle, _)| handle.clone_ref(py))
    }

    fn junction_neighbors(
        py: Python<'_>,
        road: &sg_engine::xodr::Road,
        at_end: bool,
        entries: &[(Py<PyRoad>, sg_engine::xodr::Road)],
    ) -> Vec<Py<PyRoad>> {
        let Some(link) = side_link(road, at_end) else {
            return Vec::new();
        };
        if link.element_type() != Some(ElementType::Junction) {
            return Vec::new();
        }
        let direct = if at_end {
            road.succ_direct_junctions()
        } else {
            road.pred_direct_junctions()
        };
        let junction_id = link.element_id();
        let mut neighbors = Vec::new();
        let mut seen = HashSet::new();
        for (handle, candidate) in entries {
            if direct.contains_key(&candidate.id()) && seen.insert(candidate.id()) {
                neighbors.push(handle.clone_ref(py));
            }
        }
        for (handle, candidate) in entries {
            if candidate.road_type() == -1
                || candidate.road_type().to_string() != junction_id
                || !seen.insert(candidate.id())
            {
                continue;
            }
            if is_road_link_to(candidate, false, road.id())
                || is_road_link_to(candidate, true, road.id())
            {
                neighbors.push(handle.clone_ref(py));
            }
        }
        neighbors
    }
}

#[pymethods]
impl PyRoadBuilder {
    #[new]
    fn new(roads: &Bound<'_, PyAny>) -> PyResult<Self> {
        let mut result = Vec::new();
        if let Ok(dict) = roads.cast::<PyDict>() {
            for (_, road) in dict.iter() {
                result
                    .push(road.extract::<Py<PyRoad>>().map_err(|_| {
                        PyTypeError::new_err("roads values must be Road instances")
                    })?);
            }
        } else {
            for road in roads
                .try_iter()
                .map_err(|_| PyTypeError::new_err("roads must be a dict or iterable of Road"))?
            {
                result.push(
                    road?
                        .extract::<Py<PyRoad>>()
                        .map_err(|_| PyTypeError::new_err("road is not of type Road"))?,
                );
            }
        }
        Ok(Self { roads: result })
    }

    #[getter]
    fn roads(&self, py: Python<'_>) -> PyResult<Py<PyDict>> {
        let dict = PyDict::new(py);
        for handle in &self.roads {
            let road = road_snapshot(py, handle)?;
            dict.set_item(road.id().to_string(), handle.clone_ref(py))?;
        }
        Ok(dict.unbind())
    }

    fn create_factories(&self, py: Python<'_>) -> PyResult<Vec<PyBaseAdjusterFactory>> {
        let entries = unique_roads(py, &self.roads)?;
        let mut factories = Vec::new();
        for (handle, road) in &entries {
            let pre = Self::linked_handle(py, road, false, &entries);
            let suc = Self::linked_handle(py, road, true, &entries);
            let pre_junction_neighbors = Self::junction_neighbors(py, road, false, &entries);
            let suc_junction_neighbors = Self::junction_neighbors(py, road, true, &entries);
            factories.push(PyBaseAdjusterFactory {
                main: handle.clone_ref(py),
                pre,
                suc,
                pre_junction_neighbors,
                suc_junction_neighbors,
            });
        }
        Ok(factories)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyOffsetCalculator>()?;
    module.add_class::<PyConnectionLayout>()?;
    module.add_class::<PyBaseAdjusterFactory>()?;
    module.add_class::<PySimpleRoadAdjuster>()?;
    module.add_class::<PyAdjustableData>()?;
    module.add_class::<PyAdjustableRoadAdjuster>()?;
    module.add_class::<PyElevationRoadAdjuster>()?;
    module.add_class::<PyRoadmarkRoadAdjuster>()?;
    module.add_class::<PyRoadBuilder>()?;
    Ok(())
}

pub(crate) fn build_factories_from_roads(
    py: Python<'_>,
    roads: &Bound<'_, PyDict>,
) -> PyResult<Py<PyList>> {
    let builder = PyRoadBuilder::new(roads.as_any())?;
    let factories = builder.create_factories(py)?;
    let values = factories
        .into_iter()
        .map(|factory| Py::new(py, factory))
        .collect::<PyResult<Vec<_>>>()?;
    Ok(PyList::new(py, values)?.unbind())
}

#[pymethods]
impl PyRoadmarkRoadAdjuster {
    #[new]
    #[pyo3(signature = (main_road, predecessor_connections, successor_connections))]
    fn new(
        py: Python<'_>,
        main_road: &Bound<'_, PyAny>,
        predecessor_connections: &Bound<'_, PyAny>,
        successor_connections: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let main = main_road
            .extract::<Py<PyRoad>>()
            .map_err(|_| PyTypeError::new_err("main_road is not of type Road"))?;
        Self::from_connections(
            py,
            main,
            extract_connections(predecessor_connections)?,
            extract_connections(successor_connections)?,
        )
    }

    fn adjust_roads(&mut self, py: Python<'_>) -> PyResult<usize> {
        let entries = unique_roads(py, &self.handles)?;
        let mut roads: Vec<_> = entries.iter().map(|(_, road)| road.clone()).collect();
        let adjusted = self.core.adjust_roads(&mut roads);
        let updated: Vec<_> = entries
            .into_iter()
            .zip(roads)
            .map(|((handle, _), road)| (handle, road))
            .collect();
        commit_roads(py, &updated)?;
        Ok(adjusted)
    }

    fn seed(&mut self, py: Python<'_>) -> PyResult<usize> {
        let entries = unique_roads(py, &self.handles)?;
        let mut roads: Vec<_> = entries.iter().map(|(_, road)| road.clone()).collect();
        let adjusted = self.core.seed(&mut roads);
        let updated: Vec<_> = entries
            .into_iter()
            .zip(roads)
            .map(|((handle, _), road)| (handle, road))
            .collect();
        commit_roads(py, &updated)?;
        Ok(adjusted)
    }

    fn check(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        let entries = unique_roads(py, &self.handles)?;
        let roads: Vec<_> = entries.into_iter().map(|(_, road)| road).collect();
        Ok(self.core.check(&roads))
    }

    fn priority(&self, py: Python<'_>) -> PyResult<Option<i32>> {
        let entries = unique_roads(py, &self.handles)?;
        let roads: Vec<_> = entries.into_iter().map(|(_, road)| road).collect();
        Ok(self.core.priority(&roads))
    }

    #[staticmethod]
    #[pyo3(signature = (lanes, road_length, from_end=false))]
    fn adjust_lanes(lanes: &Bound<'_, PyAny>, road_length: f64, from_end: bool) -> PyResult<()> {
        let lanes = lanes
            .extract::<PyRef<'_, PyLanes>>()
            .map_err(|_| PyTypeError::new_err("lanes is not of type Lanes"))?;
        lanes.with_mut(|lanes| {
            RoadmarkRoadAdjuster::adjust_lanes(lanes, road_length, from_end);
            Ok(())
        })
    }

    #[getter]
    fn main_road(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn predecessor_connections(&self, py: Python<'_>) -> Vec<Py<PyRoadConnection>> {
        self.predecessor_connections
            .iter()
            .map(|connection| connection.clone_ref(py))
            .collect()
    }

    #[getter]
    fn successor_connections(&self, py: Python<'_>) -> Vec<Py<PyRoadConnection>> {
        self.successor_connections
            .iter()
            .map(|connection| connection.clone_ref(py))
            .collect()
    }
}

#[pymethods]
impl PyAdjustableRoadAdjuster {
    fn adjust_roads(&mut self, py: Python<'_>) -> PyResult<usize> {
        let main = road_snapshot(py, &self.main)?;
        if main.planview().is_adjusted() {
            return Ok(0);
        }
        let mut predecessor = None;
        for (index, (handle, _)) in self.predecessor_candidates.iter().enumerate() {
            if road_snapshot(py, handle)?.planview().is_adjusted() {
                predecessor = Some(index);
                break;
            }
        }
        let mut successor = None;
        for (index, (handle, _)) in self.successor_candidates.iter().enumerate() {
            if road_snapshot(py, handle)?.planview().is_adjusted() {
                successor = Some(index);
                break;
            }
        }
        let (Some(predecessor_index), Some(successor_index)) = (predecessor, successor) else {
            return Ok(0);
        };
        self.predecessor_index = predecessor_index;
        self.successor_index = successor_index;
        let predecessor_handle = &self.predecessor_candidates[predecessor_index].0;
        let successor_handle = &self.successor_candidates[successor_index].0;
        let predecessor_road = road_snapshot(py, predecessor_handle)?;
        let successor_road = road_snapshot(py, successor_handle)?;
        let core = CoreAdjustableRoadAdjuster::new(
            &main,
            std::slice::from_ref(&predecessor_road),
            std::slice::from_ref(&successor_road),
        );
        let handles = [
            self.main.clone_ref(py),
            predecessor_handle.clone_ref(py),
            successor_handle.clone_ref(py),
        ];
        let entries = unique_roads(py, &handles)?;
        let mut roads: Vec<_> = entries.iter().map(|(_, road)| road.clone()).collect();
        let mut core = core;
        let _ = core.adjust_roads(&mut roads);
        let main_after = roads.iter().find(|road| road.id() == main.id()).cloned();
        let updated: Vec<_> = entries
            .into_iter()
            .zip(roads)
            .map(|((handle, _), road)| (handle, road))
            .collect();
        commit_roads(py, &updated)?;
        Ok(main_after.is_some_and(|after| after.planview().is_adjusted()) as usize)
    }

    fn check(&self) -> Vec<String> {
        Vec::new()
    }

    #[getter]
    fn main(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn predecessor_data(&self, py: Python<'_>) -> Option<PyAdjustableData> {
        self.data(py, &self.predecessor_candidates, self.predecessor_index)
    }

    #[getter]
    fn successor_data(&self, py: Python<'_>) -> Option<PyAdjustableData> {
        self.data(py, &self.successor_candidates, self.successor_index)
    }
}

#[pymethods]
impl PyBaseAdjusterFactory {
    #[new]
    #[pyo3(signature = (
        main,
        pre=None,
        suc=None,
        pre_junction_neighbors=None,
        suc_junction_neighbors=None
    ))]
    fn new(
        py: Python<'_>,
        main: &Bound<'_, PyAny>,
        pre: Option<&Bound<'_, PyAny>>,
        suc: Option<&Bound<'_, PyAny>>,
        pre_junction_neighbors: Option<&Bound<'_, PyAny>>,
        suc_junction_neighbors: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let main = optional_road(Some(main))?
            .ok_or_else(|| PyTypeError::new_err("main is not of type Road"))?;
        let _ = py;
        Ok(Self {
            main,
            pre: optional_road(pre)?,
            suc: optional_road(suc)?,
            pre_junction_neighbors: road_list(pre_junction_neighbors)?,
            suc_junction_neighbors: road_list(suc_junction_neighbors)?,
        })
    }

    #[getter]
    fn main(&self, py: Python<'_>) -> Py<PyRoad> {
        self.main.clone_ref(py)
    }

    #[getter]
    fn pre(&self, py: Python<'_>) -> Option<Py<PyRoad>> {
        self.pre.as_ref().map(|road| road.clone_ref(py))
    }

    #[getter]
    fn suc(&self, py: Python<'_>) -> Option<Py<PyRoad>> {
        self.suc.as_ref().map(|road| road.clone_ref(py))
    }

    #[getter]
    fn pre_junction_neighbors(&self, py: Python<'_>) -> Vec<Py<PyRoad>> {
        self.pre_junction_neighbors
            .iter()
            .map(|road| road.clone_ref(py))
            .collect()
    }

    #[getter]
    fn suc_junction_neighbors(&self, py: Python<'_>) -> Vec<Py<PyRoad>> {
        self.suc_junction_neighbors
            .iter()
            .map(|road| road.clone_ref(py))
            .collect()
    }

    fn create_road_adjusters(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        let main = road_snapshot(py, &self.main)?;
        if main.is_adjustable_planview() {
            let pre_candidates = self.candidates_for_side(py, false)?;
            let suc_candidates = self.candidates_for_side(py, true)?;
            let junction_links = [main.predecessor(), main.successor()]
                .into_iter()
                .flatten()
                .any(|link| link.element_type() == Some(ElementType::Junction));
            if junction_links
                && let Some(settings) = main.adjustable_planview()
                && settings.left_lane_defs.is_none()
                && settings.right_lane_defs.is_none()
            {
                return Err(undefined_road_network(format!(
                    "Road {} (AdjustablePlanview) connects to a junction, so its lanes can not be taken from its neighbors; define its lanes.",
                    main.id()
                )));
            }
            return Ok(vec![
                Py::new(
                    py,
                    PyAdjustableRoadAdjuster::new(
                        py,
                        self.main.clone_ref(py),
                        pre_candidates,
                        suc_candidates,
                    ),
                )?
                .into_any(),
            ]);
        }
        let pre_connection = road_connection(py, &self.main, &self.pre, &self.suc, false)?;
        let suc_connection = road_connection(py, &self.main, &self.pre, &self.suc, true)?;
        let mut adjusters = Vec::new();
        if main.road_type() != -1 {
            let (Some(pre), Some(suc)) = (&self.pre, &self.suc) else {
                return Err(undefined_road_network(format!(
                    "Cannot determine both predecessor and successor for connecting road {}",
                    main.id()
                )));
            };
            if pre_connection.is_none() || suc_connection.is_none() {
                return Err(undefined_road_network(format!(
                    "Connecting road {} is not linked consistently to its incoming roads.",
                    main.id()
                )));
            }
            adjusters.push(
                Py::new(
                    py,
                    PySimpleRoadAdjuster::new(
                        py,
                        self.main.clone_ref(py),
                        Some(pre.clone_ref(py)),
                        Some(suc.clone_ref(py)),
                        pre_connection,
                        suc_connection,
                    )?,
                )?
                .into_any(),
            );
        } else {
            if self.pre.is_some() || self.suc.is_some() {
                adjusters.push(
                    Py::new(
                        py,
                        PySimpleRoadAdjuster::new(
                            py,
                            self.main.clone_ref(py),
                            self.pre.as_ref().map(|road| road.clone_ref(py)),
                            self.suc.as_ref().map(|road| road.clone_ref(py)),
                            pre_connection,
                            suc_connection,
                        )?,
                    )?
                    .into_any(),
                );
            }
            for connection in self.direct_neighbors(py, false)? {
                adjusters.push(
                    Py::new(
                        py,
                        PySimpleRoadAdjuster::new(
                            py,
                            self.main.clone_ref(py),
                            Some(connection.neighbor.clone_ref(py)),
                            None,
                            Some(connection),
                            None,
                        )?,
                    )?
                    .into_any(),
                );
            }
            for connection in self.direct_neighbors(py, true)? {
                adjusters.push(
                    Py::new(
                        py,
                        PySimpleRoadAdjuster::new(
                            py,
                            self.main.clone_ref(py),
                            None,
                            Some(connection.neighbor.clone_ref(py)),
                            None,
                            Some(connection),
                        )?,
                    )?
                    .into_any(),
                );
            }
        }
        Ok(adjusters)
    }

    fn create_elevation_adjusters(&self, py: Python<'_>) -> PyResult<Vec<PyElevationRoadAdjuster>> {
        self.create_profile_adjusters(py, "elevation")
    }

    fn create_superelevation_adjusters(
        &self,
        py: Python<'_>,
    ) -> PyResult<Vec<PyElevationRoadAdjuster>> {
        self.create_profile_adjusters(py, "superelevation")
    }

    fn create_roadmark_adjusters(&self, py: Python<'_>) -> PyResult<Vec<PyRoadmarkRoadAdjuster>> {
        let pre = wrap_connections(py, self.side_connections(py, false)?)?;
        let suc = wrap_connections(py, self.side_connections(py, true)?)?;
        Ok(vec![PyRoadmarkRoadAdjuster::from_connections(
            py,
            self.main.clone_ref(py),
            pre,
            suc,
        )?])
    }
}

impl PyBaseAdjusterFactory {
    fn create_profile_adjusters(
        &self,
        py: Python<'_>,
        domain: &str,
    ) -> PyResult<Vec<PyElevationRoadAdjuster>> {
        let pre = wrap_connections(py, self.side_connections(py, false)?)?;
        let suc = wrap_connections(py, self.side_connections(py, true)?)?;
        Ok(vec![PyElevationRoadAdjuster::from_connections(
            py,
            domain,
            self.main.clone_ref(py),
            pre,
            suc,
        )?])
    }
}
