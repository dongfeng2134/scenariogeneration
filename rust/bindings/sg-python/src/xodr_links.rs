use std::sync::{Arc, Mutex, MutexGuard};

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyInt, PyList, PyModule, PyString};
use sg_engine::xodr::{
    BoundarySegment, BoundarySegmentJoint, BoundarySegmentLane, Connection, CrossPath,
    CrossPathLaneLink, Junction, JunctionBoundary, JunctionElevationGrid,
    JunctionElevationGridElevation, JunctionGroup, JunctionPredecessorSuccessor,
    JunctionRoadSection, Link, Links, Road, create_lane_links as create_lane_links_core,
    create_lane_links_from_ids as create_lane_links_from_ids_core,
};

use crate::impl_xodr_base_methods;
use crate::impl_xodr_xml_methods;
use crate::map_engine_error;
use crate::xodr_common::{attributes_to_py, write_xml_element, xml_element_to_py};
use crate::xodr_enums::{
    PyContactPoint, PyDirection, PyElementType, PyJunctionType, PyLaneLayer, PyOrientation,
    contact_point_from_any, direction_from_any, element_type_from_any,
    junction_group_type_from_any, junction_type_from_any, lane_layer_from_any,
    orientation_from_any,
};
use crate::xodr_lane::LaneBacking;
use crate::xodr_opendrive::PyRoad;

fn lock_mutex<T>(mutex: &Mutex<T>) -> PyResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE object state is poisoned"))
}

fn optional_enum_from_any<T>(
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

#[pyclass(name = "_Link", module = "scenariogeneration.xodr.links")]
#[derive(Clone)]
pub(crate) struct PyLink {
    pub(crate) inner: Link,
}

#[pymethods]
impl PyLink {
    #[new]
    #[pyo3(signature = (link_type, element_id, element_type=None, contact_point=None, direction=None, layer=None))]
    fn new(
        link_type: String,
        element_id: String,
        element_type: Option<&Bound<'_, PyAny>>,
        contact_point: Option<&Bound<'_, PyAny>>,
        direction: Option<&Bound<'_, PyAny>>,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut link = Link::new(link_type, element_id);
        if let Some(value) = optional_enum_from_any(element_type, element_type_from_any)? {
            link = link.with_element_type(value);
        }
        if let Some(value) = optional_enum_from_any(contact_point, contact_point_from_any)? {
            link = link.with_contact_point(value);
        }
        if let Some(value) = optional_enum_from_any(direction, direction_from_any)? {
            link = link.with_direction(value);
        }
        if let Some(value) = optional_enum_from_any(layer, lane_layer_from_any)? {
            link = link.with_layer(value);
        }
        Ok(Self {
            inner: py_error(link.validate())?,
        })
    }

    #[getter]
    fn link_type(&self) -> &str {
        self.inner.link_type()
    }

    #[getter]
    fn element_id(&self, py: Python<'_>) -> Py<PyAny> {
        if self.inner.element_type().is_some()
            && let Ok(value) = self.inner.element_id().parse::<i32>()
        {
            PyInt::new(py, value).into_any().unbind()
        } else {
            PyString::new(py, self.inner.element_id())
                .into_any()
                .unbind()
        }
    }

    #[getter]
    fn element_type(&self) -> Option<PyElementType> {
        self.inner.element_type().map(PyElementType::from)
    }

    #[getter]
    fn contact_point(&self) -> Option<PyContactPoint> {
        self.inner.contact_point().map(PyContactPoint::from)
    }

    #[getter]
    fn direction(&self) -> Option<PyDirection> {
        self.inner.direction().map(PyDirection::from)
    }

    #[getter]
    fn layer(&self) -> Option<PyLaneLayer> {
        self.inner.layer().map(PyLaneLayer::from)
    }
}

impl_xodr_xml_methods!(
    PyLink,
    Link,
    |inner: &Link| Ok(inner.to_element()),
    |left: &Link, right: &Link| left == right
);
impl_xodr_base_methods!(PyLink);

#[derive(Clone)]
enum LinksSource {
    Owned(Arc<Mutex<Links>>),
    Road(Arc<Mutex<Road>>),
    Lane(LaneBacking),
}

impl LinksSource {
    fn snapshot(&self) -> PyResult<Links> {
        match self {
            Self::Owned(links) => Ok(lock_mutex(links)?.clone()),
            Self::Road(road) => Ok(lock_mutex(road)?.links().clone()),
            Self::Lane(lane) => Ok(lane.snapshot()?.links().clone()),
        }
    }

    fn with_mut<R>(&self, operation: impl FnOnce(&mut Links) -> PyResult<R>) -> PyResult<R> {
        match self {
            Self::Owned(links) => {
                let mut guard = lock_mutex(links)?;
                operation(&mut guard)
            }
            Self::Road(road) => {
                let mut guard = lock_mutex(road)?;
                operation(guard.links_mut())
            }
            Self::Lane(lane) => lane.with_mut(|lane| operation(lane.links_mut())),
        }
    }
}

#[pyclass(name = "_Links", module = "scenariogeneration.xodr.links")]
#[derive(Clone)]
pub(crate) struct PyLinks {
    source: LinksSource,
}

impl PyLinks {
    pub(crate) fn from_road(road: Arc<Mutex<Road>>) -> Self {
        Self {
            source: LinksSource::Road(road),
        }
    }

    pub(crate) fn from_lane(lane: LaneBacking) -> Self {
        Self {
            source: LinksSource::Lane(lane),
        }
    }

    pub(crate) fn from_inner(inner: Links) -> Self {
        Self {
            source: LinksSource::Owned(Arc::new(Mutex::new(inner))),
        }
    }

    fn snapshot(&self) -> PyResult<Links> {
        self.source.snapshot()
    }
}

#[pymethods]
impl PyLinks {
    #[new]
    fn new() -> Self {
        Self::from_inner(Links::new())
    }

    fn add_link<'py>(
        slf: &Bound<'py, Self>,
        link: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let link = link
            .extract::<PyRef<'_, PyLink>>()
            .map_err(|_| PyTypeError::new_err("link input is not of type _Link"))?
            .inner
            .clone();
        slf.borrow().source.with_mut(|links| {
            links.add_link(link);
            Ok(())
        })?;
        Ok(slf.clone())
    }

    #[getter]
    fn links(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .snapshot()?
            .links()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyLink { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    fn get_predecessor_contact_point(&self) -> PyResult<Option<PyContactPoint>> {
        Ok(self
            .snapshot()?
            .get_predecessor_contact_point()
            .map(PyContactPoint::from))
    }

    fn get_successor_contact_point(&self) -> PyResult<Option<PyContactPoint>> {
        Ok(self
            .snapshot()?
            .get_successor_contact_point()
            .map(PyContactPoint::from))
    }

    fn get_predecessor_type(&self) -> PyResult<Option<PyElementType>> {
        Ok(self
            .snapshot()?
            .get_predecessor_type()
            .map(PyElementType::from))
    }

    fn get_successor_type(&self) -> PyResult<Option<PyElementType>> {
        Ok(self
            .snapshot()?
            .get_successor_type()
            .map(PyElementType::from))
    }

    fn get_predecessor_id(&self) -> PyResult<Option<String>> {
        Ok(self.snapshot()?.get_predecessor_id().map(str::to_owned))
    }

    fn get_successor_id(&self) -> PyResult<Option<String>> {
        Ok(self.snapshot()?.get_successor_id().map(str::to_owned))
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.snapshot()?.to_element())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        attributes_to_py(py, self.snapshot()?.to_element().attributes())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(&self.snapshot()?.to_element(), &filename, prettyprint)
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
        self.source.with_mut(|links| {
            links.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }
}

#[pyclass(name = "Connection", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyConnection {
    pub(crate) inner: Connection,
}

#[pymethods]
impl PyConnection {
    #[new]
    #[pyo3(signature = (incoming_road, connecting_road, contact_point, id=None))]
    fn new(
        incoming_road: i32,
        connecting_road: i32,
        contact_point: &Bound<'_, PyAny>,
        id: Option<i32>,
    ) -> PyResult<Self> {
        let contact_point = contact_point_from_any(contact_point)?;
        let mut connection = Connection::new(incoming_road, connecting_road, contact_point);
        if let Some(id) = id {
            connection.set_id_if_missing(id);
        }
        Ok(Self { inner: connection })
    }

    #[pyo3(signature = (in_lane, out_lane, *, from_layer=None, to_layer=None))]
    fn add_lanelink<'py>(
        slf: &Bound<'py, Self>,
        in_lane: i32,
        out_lane: i32,
        from_layer: Option<&Bound<'_, PyAny>>,
        to_layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let from_layer = optional_enum_from_any(from_layer, lane_layer_from_any)?;
        let to_layer = optional_enum_from_any(to_layer, lane_layer_from_any)?;
        if from_layer.is_none() && to_layer.is_none() {
            slf.borrow_mut().inner.add_lanelink(in_lane, out_lane);
        } else {
            slf.borrow_mut()
                .inner
                .add_lanelink_layered(in_lane, out_lane, from_layer, to_layer);
        }
        Ok(slf.clone())
    }

    #[pyo3(signature = (junctiontype=None))]
    fn get_element<'py>(
        &self,
        py: Python<'py>,
        junctiontype: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let junction_type = match junctiontype.filter(|value| !value.is_none()) {
            Some(value) => junction_type_from_any(value)?,
            None => sg_engine::xodr::JunctionType::Default,
        };
        xml_element_to_py(py, &self.inner.to_element(junction_type))
    }

    #[pyo3(signature = (junctiontype=None))]
    fn get_attributes<'py>(
        &self,
        py: Python<'py>,
        junctiontype: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        let junction_type = match junctiontype.filter(|value| !value.is_none()) {
            Some(value) => junction_type_from_any(value)?,
            None => sg_engine::xodr::JunctionType::Default,
        };
        attributes_to_py(py, &self.inner.attributes(junction_type))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn incoming_road(&self) -> i32 {
        self.inner.incoming_road()
    }

    #[getter]
    fn connecting_road(&self) -> i32 {
        self.inner.connecting_road()
    }

    #[getter]
    fn contact_point(&self) -> PyContactPoint {
        PyContactPoint::from(self.inner.contact_point())
    }

    #[getter]
    fn id(&self) -> Option<i32> {
        self.inner.id()
    }

    #[getter]
    fn links(&self) -> Vec<(i32, i32)> {
        self.inner
            .links()
            .iter()
            .map(|link| (link.from_lane(), link.to_lane()))
            .collect()
    }
}

impl_xodr_base_methods!(PyConnection);

#[pyclass(name = "Junction", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyJunction {
    pub(crate) inner: Junction,
}

#[pymethods]
impl PyJunction {
    #[new]
    #[pyo3(signature = (name, id, junction_type=None, orientation=None, sstart=None, send=None, mainroad=None))]
    fn new(
        name: String,
        id: i32,
        junction_type: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
        sstart: Option<f64>,
        send: Option<f64>,
        mainroad: Option<i32>,
    ) -> PyResult<Self> {
        let junction_type = match junction_type.filter(|value| !value.is_none()) {
            Some(value) => junction_type_from_any(value)?,
            None => sg_engine::xodr::JunctionType::Default,
        };
        let orientation = optional_enum_from_any(orientation, orientation_from_any)?;
        Ok(Self {
            inner: py_error(Junction::new(
                name,
                id,
                junction_type,
                orientation,
                sstart,
                send,
                mainroad,
            ))?,
        })
    }

    fn add_connection<'py>(
        slf: &Bound<'py, Self>,
        connection: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let connection = connection
            .extract::<PyRef<'_, PyConnection>>()
            .map_err(|_| PyTypeError::new_err("connection is not of type Connection"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_connection(connection);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
        attributes_to_py(py, &self.inner.attributes())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(&self.inner.to_element(), &filename, prettyprint)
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
    fn id(&self) -> i32 {
        self.inner.id()
    }

    #[getter]
    fn junction_type(&self) -> PyJunctionType {
        PyJunctionType::from(self.inner.junction_type())
    }

    #[getter]
    fn orientation(&self) -> Option<PyOrientation> {
        self.inner.orientation().map(PyOrientation::from)
    }
}

#[pymethods]
impl PyJunction {
    fn add_cross_path<'py>(
        slf: &Bound<'py, Self>,
        cross_path: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let cross_path = cross_path
            .extract::<PyRef<'_, PyCrossPath>>()
            .map_err(|_| PyTypeError::new_err("cross_path is not of type CrossPath"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_cross_path(cross_path);
        Ok(slf.clone())
    }

    fn set_boundary<'py>(
        slf: &Bound<'py, Self>,
        boundary: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let boundary = boundary
            .extract::<PyRef<'_, PyJunctionBoundary>>()
            .map_err(|_| PyTypeError::new_err("boundary is not of type JunctionBoundary"))?
            .inner
            .clone();
        slf.borrow_mut().inner.set_boundary(boundary);
        Ok(slf.clone())
    }

    fn set_elevation_grid<'py>(
        slf: &Bound<'py, Self>,
        grid: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let grid = grid
            .extract::<PyRef<'_, PyJunctionElevationGrid>>()
            .map_err(|_| PyTypeError::new_err("grid is not of type JunctionElevationGrid"))?
            .inner
            .clone();
        slf.borrow_mut().inner.set_elevation_grid(grid);
        Ok(slf.clone())
    }

    fn add_road_section<'py>(
        slf: &Bound<'py, Self>,
        section: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let section = section
            .extract::<PyRef<'_, PyJunctionRoadSection>>()
            .map_err(|_| PyTypeError::new_err("section is not of type JunctionRoadSection"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_road_section(section);
        Ok(slf.clone())
    }

    #[getter]
    fn connections(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .inner
            .connections()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyConnection { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }
}

impl_xodr_base_methods!(PyJunction);

#[pyclass(name = "JunctionGroup", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyJunctionGroup {
    pub(crate) inner: JunctionGroup,
}

#[pymethods]
impl PyJunctionGroup {
    #[new]
    #[pyo3(signature = (name, group_id, junction_type=None))]
    fn new(
        name: String,
        group_id: i32,
        junction_type: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let junction_type = match junction_type.filter(|value| !value.is_none()) {
            Some(value) => junction_group_type_from_any(value)?,
            None => sg_engine::xodr::JunctionGroupType::Roundabout,
        };
        Ok(Self {
            inner: JunctionGroup::new(name, group_id, junction_type),
        })
    }

    fn add_junction<'py>(slf: &Bound<'py, Self>, junction_id: i32) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_junction(junction_id);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyJunctionGroup,
    JunctionGroup,
    |inner: &JunctionGroup| Ok(inner.to_element()),
    |left: &JunctionGroup, right: &JunctionGroup| left == right
);
impl_xodr_base_methods!(PyJunctionGroup);

#[pyclass(name = "CrossPathLaneLink", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossPathLaneLink {
    pub(crate) inner: CrossPathLaneLink,
}

#[pymethods]
impl PyCrossPathLaneLink {
    #[new]
    #[pyo3(signature = (from_lane=None, to_lane=None, s=None))]
    fn new(
        from_lane: Option<i32>,
        to_lane: Option<i32>,
        s: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let s = match s.filter(|value| !value.is_none()) {
            Some(value) => Some(value.str()?.extract::<String>()?),
            None => None,
        };
        Ok(Self {
            inner: CrossPathLaneLink::new(from_lane, to_lane, s),
        })
    }

    #[pyo3(signature = (element_name="startLaneLink"))]
    fn get_element<'py>(&self, py: Python<'py>, element_name: &str) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element(element_name))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "CrossPath", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrossPath {
    pub(crate) inner: CrossPath,
}

#[pymethods]
impl PyCrossPath {
    #[new]
    #[pyo3(signature = (start_lane_link, end_lane_link, crossing_road=None, id=None, road_at_start=None, road_at_end=None))]
    fn new(
        start_lane_link: &Bound<'_, PyAny>,
        end_lane_link: &Bound<'_, PyAny>,
        crossing_road: Option<String>,
        id: Option<String>,
        road_at_start: Option<String>,
        road_at_end: Option<String>,
    ) -> PyResult<Self> {
        let start = start_lane_link
            .extract::<PyRef<'_, PyCrossPathLaneLink>>()
            .map_err(|_| PyTypeError::new_err("start_lane_link is not of type CrossPathLaneLink"))?
            .inner
            .clone();
        let end = end_lane_link
            .extract::<PyRef<'_, PyCrossPathLaneLink>>()
            .map_err(|_| PyTypeError::new_err("end_lane_link is not of type CrossPathLaneLink"))?
            .inner
            .clone();
        Ok(Self {
            inner: CrossPath::new(start, end, crossing_road, id, road_at_start, road_at_end),
        })
    }
}

impl_xodr_xml_methods!(
    PyCrossPath,
    CrossPath,
    |inner: &CrossPath| Ok(inner.to_element()),
    |left: &CrossPath, right: &CrossPath| left == right
);

#[pyclass(name = "BoundarySegmentLane", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyBoundarySegmentLane {
    pub(crate) inner: BoundarySegmentLane,
}

#[pymethods]
impl PyBoundarySegmentLane {
    #[new]
    fn new(road_id: String, boundary_lane: i32, s_start: String, s_end: String) -> Self {
        Self {
            inner: BoundarySegmentLane::new(
                Some(road_id),
                Some(boundary_lane),
                Some(s_start),
                Some(s_end),
            ),
        }
    }
}

#[pyclass(name = "BoundarySegmentJoint", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyBoundarySegmentJoint {
    pub(crate) inner: BoundarySegmentJoint,
}

#[pymethods]
impl PyBoundarySegmentJoint {
    #[new]
    fn new(
        road_id: String,
        contact_point: String,
        joint_lane_start: i32,
        joint_lane_end: i32,
        transition_length: f64,
    ) -> Self {
        Self {
            inner: BoundarySegmentJoint::new(
                Some(road_id),
                Some(contact_point),
                Some(joint_lane_start),
                Some(joint_lane_end),
                Some(transition_length),
            ),
        }
    }
}

#[pyclass(name = "JunctionBoundary", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyJunctionBoundary {
    pub(crate) inner: JunctionBoundary,
}

#[pymethods]
impl PyJunctionBoundary {
    #[new]
    fn new() -> Self {
        Self {
            inner: JunctionBoundary::new(),
        }
    }

    fn add_segment<'py>(
        slf: &Bound<'py, Self>,
        segment: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        if let Ok(segment) = segment.extract::<PyRef<'_, PyBoundarySegmentLane>>() {
            slf.borrow_mut()
                .inner
                .add_segment(BoundarySegment::Lane(segment.inner.clone()));
        } else if let Ok(segment) = segment.extract::<PyRef<'_, PyBoundarySegmentJoint>>() {
            slf.borrow_mut()
                .inner
                .add_segment(BoundarySegment::Joint(segment.inner.clone()));
        } else {
            return Err(PyTypeError::new_err(
                "segment is not a valid boundary segment",
            ));
        }
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyJunctionBoundary,
    JunctionBoundary,
    |inner: &JunctionBoundary| Ok(inner.to_element()),
    |left: &JunctionBoundary, right: &JunctionBoundary| left == right
);

#[pyclass(
    name = "JunctionElevationGridElevation",
    module = "scenariogeneration.xodr"
)]
#[derive(Clone)]
pub(crate) struct PyJunctionElevationGridElevation {
    pub(crate) inner: JunctionElevationGridElevation,
}

#[pymethods]
impl PyJunctionElevationGridElevation {
    #[new]
    #[pyo3(signature = (center=None, left=None, right=None))]
    fn new(center: Option<String>, left: Option<String>, right: Option<String>) -> Self {
        Self {
            inner: JunctionElevationGridElevation::new(center, left, right),
        }
    }
}

impl_xodr_xml_methods!(
    PyJunctionElevationGridElevation,
    JunctionElevationGridElevation,
    |inner: &JunctionElevationGridElevation| Ok(inner.to_element()),
    |left: &JunctionElevationGridElevation, right: &JunctionElevationGridElevation| left == right
);

#[pyclass(name = "JunctionElevationGrid", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyJunctionElevationGrid {
    pub(crate) inner: JunctionElevationGrid,
}

#[pymethods]
impl PyJunctionElevationGrid {
    #[new]
    #[pyo3(signature = (grid_spacing=None, s_start=None))]
    fn new(grid_spacing: Option<String>, s_start: Option<String>) -> Self {
        Self {
            inner: JunctionElevationGrid::new(grid_spacing, s_start),
        }
    }

    fn add_elevation<'py>(
        slf: &Bound<'py, Self>,
        elevation: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let elevation = elevation
            .extract::<PyRef<'_, PyJunctionElevationGridElevation>>()
            .map_err(|_| {
                PyTypeError::new_err("elevation is not of type JunctionElevationGridElevation")
            })?
            .inner
            .clone();
        slf.borrow_mut().inner.add_elevation(elevation);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyJunctionElevationGrid,
    JunctionElevationGrid,
    |inner: &JunctionElevationGrid| Ok(inner.to_element()),
    |left: &JunctionElevationGrid, right: &JunctionElevationGrid| left == right
);

#[pyclass(name = "JunctionRoadSection", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyJunctionRoadSection {
    pub(crate) inner: JunctionRoadSection,
}

#[pymethods]
impl PyJunctionRoadSection {
    #[new]
    #[pyo3(signature = (road_id=None, id=None, s_start=None, s_end=None))]
    fn new(
        road_id: Option<String>,
        id: Option<String>,
        s_start: Option<f64>,
        s_end: Option<f64>,
    ) -> Self {
        Self {
            inner: JunctionRoadSection::new(road_id, id, s_start, s_end),
        }
    }
}

impl_xodr_xml_methods!(
    PyJunctionRoadSection,
    JunctionRoadSection,
    |inner: &JunctionRoadSection| Ok(inner.to_element()),
    |left: &JunctionRoadSection, right: &JunctionRoadSection| left == right
);

#[pyclass(
    name = "JunctionPredecessorSuccessor",
    module = "scenariogeneration.xodr"
)]
#[derive(Clone)]
pub(crate) struct PyJunctionPredecessorSuccessor {
    pub(crate) inner: JunctionPredecessorSuccessor,
}

#[pymethods]
impl PyJunctionPredecessorSuccessor {
    #[new]
    #[pyo3(signature = (element_id, element_s, element_type="road", element_dir=None))]
    fn new(
        element_id: String,
        element_s: f64,
        element_type: &str,
        element_dir: Option<String>,
    ) -> Self {
        Self {
            inner: JunctionPredecessorSuccessor::new(
                element_id,
                element_s,
                element_type.to_owned(),
                element_dir,
            ),
        }
    }

    #[pyo3(signature = (element_name="predecessor"))]
    fn get_element<'py>(&self, py: Python<'py>, element_name: &str) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element(element_name))
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLink>()?;
    module.add_class::<PyLinks>()?;
    module.add_class::<PyConnection>()?;
    module.add_class::<PyJunction>()?;
    module.add_class::<PyJunctionGroup>()?;
    module.add_class::<PyCrossPathLaneLink>()?;
    module.add_class::<PyCrossPath>()?;
    module.add_class::<PyBoundarySegmentLane>()?;
    module.add_class::<PyBoundarySegmentJoint>()?;
    module.add_class::<PyJunctionBoundary>()?;
    module.add_class::<PyJunctionElevationGridElevation>()?;
    module.add_class::<PyJunctionElevationGrid>()?;
    module.add_class::<PyJunctionRoadSection>()?;
    module.add_class::<PyJunctionPredecessorSuccessor>()?;
    module.add_function(wrap_pyfunction!(create_lane_links, module)?)?;
    module.add_function(wrap_pyfunction!(create_lane_links_from_ids, module)?)?;
    Ok(())
}

#[pyfunction]
fn create_lane_links(
    py: Python<'_>,
    road1: &Bound<'_, PyAny>,
    road2: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let first = road1
        .extract::<PyRef<'_, PyRoad>>()
        .map_err(|_| PyTypeError::new_err("road1 is not of type Road"))?;
    let second = road2
        .extract::<PyRef<'_, PyRoad>>()
        .map_err(|_| PyTypeError::new_err("road2 is not of type Road"))?;
    let mut first_road = first.snapshot(py)?;
    let mut second_road = second.snapshot(py)?;
    py_error(create_lane_links_core(&mut first_road, &mut second_road))?;
    *lock_mutex(&first.inner)? = first_road;
    *lock_mutex(&second.inner)? = second_road;
    Ok(())
}

#[pyfunction]
fn create_lane_links_from_ids(
    py: Python<'_>,
    road1: &Bound<'_, PyAny>,
    road2: &Bound<'_, PyAny>,
    road1_lane_ids: Vec<i32>,
    road2_lane_ids: Vec<i32>,
) -> PyResult<()> {
    let first = road1
        .extract::<PyRef<'_, PyRoad>>()
        .map_err(|_| PyTypeError::new_err("road1 is not of type Road"))?;
    let second = road2
        .extract::<PyRef<'_, PyRoad>>()
        .map_err(|_| PyTypeError::new_err("road2 is not of type Road"))?;
    let mut first_road = first.snapshot(py)?;
    let mut second_road = second.snapshot(py)?;
    py_error(create_lane_links_from_ids_core(
        &mut first_road,
        &mut second_road,
        &road1_lane_ids,
        &road2_lane_ids,
    ))?;
    *lock_mutex(&first.inner)? = first_road;
    *lock_mutex(&second.inner)? = second_road;
    Ok(())
}
