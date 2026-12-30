use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sg_engine::xosc::{
    Clothoid, ClothoidSpline, ClothoidSplineSegment, ControlPoint, GeoPosition, IntegerValue,
    LaneLayerType, LanePosition, Motion, NumericValue, Nurbs, Orientation, Polygon, Polyline,
    Position, RelativeLanePosition, RelativeObjectPosition, RelativeRoadPosition,
    RelativeWorldPosition, RoadCursor, RoadPosition, RoadRange, Route,
    RoutePositionInLaneCoordinates, RoutePositionInRoadCoordinates, RoutePositionOfCurrentEntity,
    RouteRef, RouteStrategy, Trajectory, TrajectoryPosition, TrajectoryRef, TrajectoryShape,
    Waypoint, WorldPosition,
};

use crate::state;
use crate::xosc_entities::numeric_from_any;
use crate::xosc_motion::{PyOrientation, orientation_from_any};
use crate::xosc_parameters::{
    PyParameter, PyParameterDeclarations, attributes_to_dict, emit_warnings,
    enum_fallback_type_error, python_string,
};
use crate::xosc_vehicles::PyCatalogReference;
use crate::{element_to_xml, map_engine_error, xml_to_element};

macro_rules! py_position_enum {
    ($rust:ty, $name:literal, $py:ident, [$(($attr:ident, $member:ident)),+ $(,)?]) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $py {
            inner: $rust,
        }

        #[pymethods]
        impl $py {
            $(
                #[classattr]
                fn $attr() -> Self {
                    Self {
                        inner: <$rust>::$member(),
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

py_position_enum!(
    RouteStrategy,
    "RouteStrategy",
    PyRouteStrategy,
    [(fastest, fastest), (shortest, shortest), (random, random),]
);

#[pymethods]
impl PyRouteStrategy {
    #[classattr]
    #[pyo3(name = "leastIntersections")]
    fn least_intersections() -> Self {
        Self {
            inner: RouteStrategy::least_intersections(),
        }
    }
}

#[pyclass(name = "LaneLayerType", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLaneLayerType {
    pub(crate) inner: LaneLayerType,
}

#[pymethods]
impl PyLaneLayerType {
    #[classattr]
    fn permanent() -> Self {
        Self {
            inner: LaneLayerType::permanent(),
        }
    }

    #[classattr]
    fn temporary() -> Self {
        Self {
            inner: LaneLayerType::temporary(),
        }
    }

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

fn route_strategy_from_any(value: &Bound<'_, PyAny>) -> PyResult<RouteStrategy> {
    if let Ok(value) = value.extract::<PyRef<'_, PyRouteStrategy>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return RouteStrategy::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "RouteStrategy")
}

pub(crate) fn lane_layer_from_any(value: &Bound<'_, PyAny>) -> PyResult<LaneLayerType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyLaneLayerType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return LaneLayerType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "LaneLayerType")
}

fn optional_orientation(value: Option<&Bound<'_, PyAny>>) -> PyResult<Orientation> {
    match value {
        Some(value) => orientation_from_any(value),
        None => Ok(Orientation::default()),
    }
}

fn numeric_to_py(py: Python<'_>, value: &NumericValue) -> PyResult<Py<PyAny>> {
    match value {
        NumericValue::Number(number) => number.into_py_any(py),
        NumericValue::Expression(expression) => expression.clone().into_py_any(py),
        NumericValue::Unset => Ok(py.None()),
    }
}

fn optional_numeric_to_py(py: Python<'_>, value: Option<&NumericValue>) -> PyResult<Py<PyAny>> {
    match value {
        Some(value) => numeric_to_py(py, value),
        None => Ok(py.None()),
    }
}

fn integer_to_py(py: Python<'_>, value: &IntegerValue) -> PyResult<Py<PyAny>> {
    match value {
        IntegerValue::Number(number) => number.into_py_any(py),
        IntegerValue::Expression(expression) => expression.clone().into_py_any(py),
        IntegerValue::Unset => Ok(py.None()),
    }
}

fn string_to_integer_value(py: Python<'_>, value: &str) -> PyResult<Py<PyAny>> {
    IntegerValue::parse(value)
        .map_err(map_engine_error)
        .and_then(|value| integer_to_py(py, &value))
}

fn integer_string_from_any(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<i64>() {
        return Ok(value.to_string());
    }
    if let Ok(value) = value.extract::<String>() {
        return IntegerValue::parse(&value)
            .map(|value| value.python_string())
            .map_err(map_engine_error);
    }
    if let Ok(value) = value.extract::<f64>() {
        return Ok((value.trunc() as i64).to_string());
    }
    Err(PyValueError::new_err(format!(
        "{} is not a valid type of int input to openscenario",
        python_string(value)?
    )))
}

pub(crate) fn position_from_any(value: &Bound<'_, PyAny>) -> PyResult<Position> {
    if let Ok(value) = value.extract::<PyRef<'_, PyWorldPosition>>() {
        return Ok(Position::World(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRelativeWorldPosition>>() {
        return Ok(Position::RelativeWorld(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRelativeObjectPosition>>() {
        return Ok(Position::RelativeObject(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRoadPosition>>() {
        return Ok(Position::Road(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRelativeRoadPosition>>() {
        return Ok(Position::RelativeRoad(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyLanePosition>>() {
        return Ok(Position::Lane(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRelativeLanePosition>>() {
        return Ok(Position::RelativeLane(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyGeoPosition>>() {
        return Ok(Position::Geo(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRoutePositionOfCurrentEntity>>() {
        return Ok(Position::RouteCurrent(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRoutePositionInRoadCoordinates>>() {
        return Ok(Position::RouteRoad(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyRoutePositionInLaneCoordinates>>() {
        return Ok(Position::RouteLane(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyTrajectoryPosition>>() {
        return Ok(Position::Trajectory(value.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "position input is not a valid position",
    ))
}

fn positions_from_iterable(value: &Bound<'_, PyAny>) -> PyResult<Vec<Position>> {
    let mut positions = Vec::new();
    for item in value.try_iter()? {
        positions.push(position_from_any(&item?)?);
    }
    Ok(positions)
}

fn route_ref_from_any(value: &Bound<'_, PyAny>) -> PyResult<RouteRef> {
    if let Ok(route) = value.extract::<PyRef<'_, PyRoute>>() {
        return Ok(RouteRef::route(route.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(RouteRef::catalog_reference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "route input not of type Route or CatalogReference",
    ))
}

fn trajectory_ref_from_any(value: &Bound<'_, PyAny>) -> PyResult<TrajectoryRef> {
    if let Ok(trajectory) = value.extract::<PyRef<'_, PyTrajectory>>() {
        return Ok(TrajectoryRef::trajectory(trajectory.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(TrajectoryRef::catalog_reference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "trajectory input not of type Trajectory or CatalogReference",
    ))
}

#[pyclass(name = "WorldPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyWorldPosition {
    inner: WorldPosition,
}

#[pymethods]
impl PyWorldPosition {
    #[new]
    #[pyo3(signature = (x=None, y=None, z=None, h=None, p=None, r=None))]
    fn new(
        x: Option<&Bound<'_, PyAny>>,
        y: Option<&Bound<'_, PyAny>>,
        z: Option<&Bound<'_, PyAny>>,
        h: Option<&Bound<'_, PyAny>>,
        p: Option<&Bound<'_, PyAny>>,
        r: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: WorldPosition::new(
                x.map(numeric_from_any)
                    .transpose()?
                    .unwrap_or_else(|| NumericValue::number(0.0)),
                y.map(numeric_from_any)
                    .transpose()?
                    .unwrap_or_else(|| NumericValue::number(0.0)),
                z.map(numeric_from_any).transpose()?,
                h.map(numeric_from_any).transpose()?,
                p.map(numeric_from_any).transpose()?,
                r.map(numeric_from_any).transpose()?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        WorldPosition::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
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
    fn x(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.x())
    }
    #[getter]
    fn y(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.y())
    }
    #[getter]
    fn z(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.z())
    }
    #[getter]
    fn h(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.h())
    }
    #[getter]
    fn p(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.p())
    }
    #[getter]
    fn r(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.r())
    }
}

macro_rules! impl_position_xml_and_equality {
    ($py:ty, $core:ty, $element:literal, $attributes:expr) => {
        #[pymethods]
        impl $py {
            fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
                let attributes = ($attributes)(&self.inner)?;
                attributes_to_dict(py, &attributes)
            }

            #[pyo3(signature = (elementname="Position"))]
            fn get_element<'py>(
                &self,
                py: Python<'py>,
                elementname: &str,
            ) -> PyResult<Bound<'py, PyAny>> {
                let xml = self
                    .inner
                    .to_xml(elementname, state::current_version())
                    .map_err(map_engine_error)?;
                xml_to_element(py, &xml)
            }

            #[staticmethod]
            fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
                let xml = element_to_xml(element)?;
                <$core>::parse_xml(&xml)
                    .map(|inner| Self { inner })
                    .map_err(map_engine_error)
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

#[pyclass(name = "RelativeWorldPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeWorldPosition {
    inner: RelativeWorldPosition,
}

#[pymethods]
impl PyRelativeWorldPosition {
    #[new]
    #[pyo3(signature = (entity, dx, dy, dz, orientation=None))]
    fn new(
        entity: String,
        dx: &Bound<'_, PyAny>,
        dy: &Bound<'_, PyAny>,
        dz: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeWorldPosition::new(
                entity,
                numeric_from_any(dx)?,
                numeric_from_any(dy)?,
                numeric_from_any(dz)?,
                optional_orientation(orientation)?,
            ),
        })
    }
}
impl_position_xml_and_equality!(
    PyRelativeWorldPosition,
    RelativeWorldPosition,
    "RelativeWorldPosition",
    |inner: &RelativeWorldPosition| Ok::<_, PyErr>(inner.attributes())
);

#[pymethods]
impl PyRelativeWorldPosition {
    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
    #[getter]
    fn dx(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dx())
    }
    #[getter]
    fn dy(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dy())
    }
    #[getter]
    fn dz(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dz())
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "RelativeObjectPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeObjectPosition {
    inner: RelativeObjectPosition,
}

#[pymethods]
impl PyRelativeObjectPosition {
    #[new]
    #[pyo3(signature = (entity, dx, dy, dz=None, orientation=None))]
    fn new(
        entity: String,
        dx: &Bound<'_, PyAny>,
        dy: &Bound<'_, PyAny>,
        dz: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeObjectPosition::new(
                entity,
                numeric_from_any(dx)?,
                numeric_from_any(dy)?,
                dz.map(numeric_from_any).transpose()?,
                optional_orientation(orientation)?,
            ),
        })
    }
}
impl_position_xml_and_equality!(
    PyRelativeObjectPosition,
    RelativeObjectPosition,
    "RelativeObjectPosition",
    |inner: &RelativeObjectPosition| Ok::<_, PyErr>(inner.attributes())
);

#[pymethods]
impl PyRelativeObjectPosition {
    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
    #[getter]
    fn dx(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dx())
    }
    #[getter]
    fn dy(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dy())
    }
    #[getter]
    fn dz(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.dz())
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "RoadPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRoadPosition {
    inner: RoadPosition,
}

#[pymethods]
impl PyRoadPosition {
    #[new]
    #[pyo3(signature = (s, t, reference_id, orientation=None))]
    fn new(
        s: &Bound<'_, PyAny>,
        t: &Bound<'_, PyAny>,
        reference_id: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RoadPosition::new(
                numeric_from_any(s)?,
                numeric_from_any(t)?,
                integer_string_from_any(reference_id)?,
                optional_orientation(orientation)?,
            ),
        })
    }
}
impl_position_xml_and_equality!(
    PyRoadPosition,
    RoadPosition,
    "RoadPosition",
    |inner: &RoadPosition| Ok::<_, PyErr>(inner.attributes())
);

#[pymethods]
impl PyRoadPosition {
    #[getter]
    fn s(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.s())
    }
    #[getter]
    fn t(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.t())
    }
    #[getter]
    fn id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        string_to_integer_value(py, self.inner.road_id())
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "RelativeRoadPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeRoadPosition {
    inner: RelativeRoadPosition,
}

#[pymethods]
impl PyRelativeRoadPosition {
    #[new]
    #[pyo3(signature = (ds, dt, entity, orientation=None))]
    fn new(
        ds: &Bound<'_, PyAny>,
        dt: &Bound<'_, PyAny>,
        entity: String,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeRoadPosition::new(
                numeric_from_any(ds)?,
                numeric_from_any(dt)?,
                entity,
                optional_orientation(orientation)?,
            ),
        })
    }
}
impl_position_xml_and_equality!(
    PyRelativeRoadPosition,
    RelativeRoadPosition,
    "RelativeRoadPosition",
    |inner: &RelativeRoadPosition| Ok::<_, PyErr>(inner.attributes())
);

#[pymethods]
impl PyRelativeRoadPosition {
    #[getter]
    fn ds(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.ds())
    }
    #[getter]
    fn dt(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.dt())
    }
    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "LanePosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLanePosition {
    inner: LanePosition,
}

#[pymethods]
impl PyLanePosition {
    #[new]
    #[pyo3(signature = (s, offset, lane_id, road_id, orientation=None, *, layer=None))]
    fn new(
        s: &Bound<'_, PyAny>,
        offset: &Bound<'_, PyAny>,
        lane_id: &Bound<'_, PyAny>,
        road_id: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: LanePosition::new(
                numeric_from_any(s)?,
                numeric_from_any(offset)?,
                python_string(lane_id)?,
                python_string(road_id)?,
                optional_orientation(orientation)?,
                layer.map(lane_layer_from_any).transpose()?,
            ),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        LanePosition::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn s(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.s())
    }
    #[getter]
    fn offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.offset())
    }
    #[getter]
    fn lane_id(&self) -> &str {
        self.inner.lane_id()
    }
    #[getter]
    fn road_id(&self) -> &str {
        self.inner.road_id()
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
    #[getter]
    fn layer(&self) -> Option<PyLaneLayerType> {
        self.inner
            .layer()
            .cloned()
            .map(|inner| PyLaneLayerType { inner })
    }
}

#[pyclass(name = "RelativeLanePosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRelativeLanePosition {
    inner: RelativeLanePosition,
}

#[pymethods]
impl PyRelativeLanePosition {
    #[new]
    #[pyo3(signature = (lane_id, entity, offset=None, ds=None, dsLane=None, orientation=None))]
    fn new(
        lane_id: &Bound<'_, PyAny>,
        entity: String,
        offset: Option<&Bound<'_, PyAny>>,
        ds: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        dsLane: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeLanePosition::new(
                integer_string_from_any(lane_id)?,
                entity,
                offset
                    .map(numeric_from_any)
                    .transpose()?
                    .unwrap_or_else(|| NumericValue::number(0.0)),
                ds.map(numeric_from_any).transpose()?,
                dsLane.map(numeric_from_any).transpose()?,
                optional_orientation(orientation)?,
            )
            .map_err(map_engine_error)?,
        })
    }
}
impl_position_xml_and_equality!(
    PyRelativeLanePosition,
    RelativeLanePosition,
    "RelativeLanePosition",
    |inner: &RelativeLanePosition| inner
        .attributes(state::current_version())
        .map_err(map_engine_error)
);

#[pymethods]
impl PyRelativeLanePosition {
    #[getter]
    fn ds(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.ds())
    }
    #[getter]
    #[pyo3(name = "dsLane")]
    fn ds_lane(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.ds_lane())
    }
    #[getter]
    fn lane_id(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        string_to_integer_value(py, self.inner.d_lane())
    }
    #[getter]
    fn offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.offset())
    }
    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
    #[getter]
    fn orient(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "GeoPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyGeoPosition {
    inner: GeoPosition,
}

#[pymethods]
impl PyGeoPosition {
    #[new]
    #[pyo3(signature = (latitude, longitude, height=None, orientation=None, vertical_road_selection=None))]
    fn new(
        latitude: &Bound<'_, PyAny>,
        longitude: &Bound<'_, PyAny>,
        height: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
        vertical_road_selection: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let selection = vertical_road_selection
            .map(integer_string_from_any)
            .transpose()?;
        Ok(Self {
            inner: GeoPosition::new(
                numeric_from_any(latitude)?,
                numeric_from_any(longitude)?,
                height.map(numeric_from_any).transpose()?,
                optional_orientation(orientation)?,
                selection,
            ),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes(state::current_version()))
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        GeoPosition::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.inner.attributes(state::current_version())
            == other.inner.attributes(state::current_version())
            && self.inner.orientation() == other.inner.orientation()
    }

    #[getter]
    fn latitude(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.latitude())
    }
    #[getter]
    fn longitude(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.longitude())
    }
    #[getter]
    fn height(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.height())
    }
    #[getter]
    fn orientation(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
    #[getter]
    fn vertical_road_selection(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.vertical_road_selection() {
            Some(value) => string_to_integer_value(py, value),
            None => Ok(py.None()),
        }
    }
}

pub(crate) fn position_to_py(py: Python<'_>, position: Position) -> PyResult<Py<PyAny>> {
    match position {
        Position::World(inner) => Ok(Py::new(py, PyWorldPosition { inner })?.into_any()),
        Position::RelativeWorld(inner) => {
            Ok(Py::new(py, PyRelativeWorldPosition { inner })?.into_any())
        }
        Position::RelativeObject(inner) => {
            Ok(Py::new(py, PyRelativeObjectPosition { inner })?.into_any())
        }
        Position::Road(inner) => Ok(Py::new(py, PyRoadPosition { inner })?.into_any()),
        Position::RelativeRoad(inner) => {
            Ok(Py::new(py, PyRelativeRoadPosition { inner })?.into_any())
        }
        Position::Lane(inner) => Ok(Py::new(py, PyLanePosition { inner })?.into_any()),
        Position::RelativeLane(inner) => {
            Ok(Py::new(py, PyRelativeLanePosition { inner })?.into_any())
        }
        Position::Geo(inner) => Ok(Py::new(py, PyGeoPosition { inner })?.into_any()),
        Position::RouteCurrent(inner) => {
            Ok(Py::new(py, PyRoutePositionOfCurrentEntity { inner })?.into_any())
        }
        Position::RouteRoad(inner) => {
            Ok(Py::new(py, PyRoutePositionInRoadCoordinates { inner })?.into_any())
        }
        Position::RouteLane(inner) => {
            Ok(Py::new(py, PyRoutePositionInLaneCoordinates { inner })?.into_any())
        }
        Position::Trajectory(inner) => Ok(Py::new(py, PyTrajectoryPosition { inner })?.into_any()),
    }
}

fn route_ref_to_py(py: Python<'_>, reference: &RouteRef) -> PyResult<Py<PyAny>> {
    match reference {
        RouteRef::Route(route) => Ok(Py::new(
            py,
            PyRoute {
                inner: (**route).clone(),
            },
        )?
        .into_any()),
        RouteRef::CatalogReference(catalog) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: catalog.clone(),
            },
        )?
        .into_any()),
    }
}

fn trajectory_ref_to_py(py: Python<'_>, reference: &TrajectoryRef) -> PyResult<Py<PyAny>> {
    match reference {
        TrajectoryRef::Trajectory(trajectory) => Ok(Py::new(
            py,
            PyTrajectory {
                inner: (**trajectory).clone(),
            },
        )?
        .into_any()),
        TrajectoryRef::CatalogReference(catalog) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: catalog.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(
    name = "RoutePositionOfCurrentEntity",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyRoutePositionOfCurrentEntity {
    inner: RoutePositionOfCurrentEntity,
}

#[pymethods]
impl PyRoutePositionOfCurrentEntity {
    #[new]
    #[pyo3(signature = (route_ref, entity, orientation=None))]
    fn new(
        route_ref: &Bound<'_, PyAny>,
        entity: String,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RoutePositionOfCurrentEntity::new(
                route_ref_from_any(route_ref)?,
                entity,
                optional_orientation(orientation)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        RoutePositionOfCurrentEntity::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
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
    fn route_ref(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        route_ref_to_py(py, self.inner.route_ref())
    }
    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
    #[getter]
    fn orientation(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(
    name = "RoutePositionInRoadCoordinates",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyRoutePositionInRoadCoordinates {
    inner: RoutePositionInRoadCoordinates,
}

#[pymethods]
impl PyRoutePositionInRoadCoordinates {
    #[new]
    #[pyo3(signature = (route_ref, s, t, orientation=None))]
    fn new(
        route_ref: &Bound<'_, PyAny>,
        s: &Bound<'_, PyAny>,
        t: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RoutePositionInRoadCoordinates::new(
                route_ref_from_any(route_ref)?,
                numeric_from_any(s)?,
                numeric_from_any(t)?,
                optional_orientation(orientation)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        RoutePositionInRoadCoordinates::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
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
    fn route_ref(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        route_ref_to_py(py, self.inner.route_ref())
    }
    #[getter]
    fn s(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.s())
    }
    #[getter]
    fn t(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.t())
    }
    #[getter]
    fn orientation(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(
    name = "RoutePositionInLaneCoordinates",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyRoutePositionInLaneCoordinates {
    inner: RoutePositionInLaneCoordinates,
}

#[pymethods]
impl PyRoutePositionInLaneCoordinates {
    #[new]
    #[pyo3(signature = (route_ref, s, laneid, offset, orientation=None))]
    fn new(
        route_ref: &Bound<'_, PyAny>,
        s: &Bound<'_, PyAny>,
        laneid: &Bound<'_, PyAny>,
        offset: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let lane_id = integer_string_from_any(laneid)?;
        let lane_id = IntegerValue::parse(&lane_id).map_err(map_engine_error)?;
        Ok(Self {
            inner: RoutePositionInLaneCoordinates::new(
                route_ref_from_any(route_ref)?,
                numeric_from_any(s)?,
                lane_id,
                numeric_from_any(offset)?,
                optional_orientation(orientation)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        RoutePositionInLaneCoordinates::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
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
    fn route_ref(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        route_ref_to_py(py, self.inner.route_ref())
    }
    #[getter]
    fn s(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.s())
    }
    #[getter]
    fn laneid(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        integer_to_py(py, self.inner.lane_id())
    }
    #[getter]
    fn offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.offset())
    }
    #[getter]
    fn orientation(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "TrajectoryPosition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrajectoryPosition {
    inner: TrajectoryPosition,
}

#[pymethods]
impl PyTrajectoryPosition {
    #[new]
    #[pyo3(signature = (trajectory, s, t=None, orientation=None))]
    fn new(
        trajectory: &Bound<'_, PyAny>,
        s: &Bound<'_, PyAny>,
        t: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: TrajectoryPosition::new(
                trajectory_ref_from_any(trajectory)?,
                numeric_from_any(s)?,
                t.map(numeric_from_any).transpose()?,
                optional_orientation(orientation)?,
            ),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    #[pyo3(signature = (elementname="Position"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(elementname, state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TrajectoryPosition::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn trajectory(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        trajectory_ref_to_py(py, self.inner.trajectory_ref())
    }
    #[getter]
    fn s(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.s())
    }
    #[getter]
    fn t(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.t())
    }
    #[getter]
    fn orientation(&self) -> PyOrientation {
        PyOrientation::from_inner(self.inner.orientation().clone())
    }
}

#[pyclass(name = "Motion", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyMotion {
    inner: Motion,
}

#[pymethods]
impl PyMotion {
    #[new]
    #[pyo3(signature = (*, speed_longitudinal=None, acceleration_longitudinal=None))]
    fn new(
        speed_longitudinal: Option<&Bound<'_, PyAny>>,
        acceleration_longitudinal: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Motion::new(
                speed_longitudinal.map(numeric_from_any).transpose()?,
                acceleration_longitudinal
                    .map(numeric_from_any)
                    .transpose()?,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Motion::parse_xml(&xml)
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
    fn speed_longitudinal(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.speed_longitudinal())
    }
    #[getter]
    fn acceleration_longitudinal(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.acceleration_longitudinal())
    }
}

fn shape_from_any(value: &Bound<'_, PyAny>) -> PyResult<TrajectoryShape> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPolyline>>() {
        return Ok(TrajectoryShape::Polyline(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyClothoid>>() {
        return Ok(TrajectoryShape::Clothoid(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyNurbs>>() {
        return Ok(TrajectoryShape::Nurbs(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyClothoidSpline>>() {
        return Ok(TrajectoryShape::ClothoidSpline(value.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "shape input neither of type _TrajectoryShape",
    ))
}

fn shape_to_py(py: Python<'_>, shape: &TrajectoryShape) -> PyResult<Py<PyAny>> {
    match shape {
        TrajectoryShape::Polyline(inner) => Ok(Py::new(
            py,
            PyPolyline {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        TrajectoryShape::Clothoid(inner) => Ok(Py::new(
            py,
            PyClothoid {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        TrajectoryShape::Nurbs(inner) => Ok(Py::new(
            py,
            PyNurbs {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        TrajectoryShape::ClothoidSpline(inner) => Ok(Py::new(
            py,
            PyClothoidSpline {
                inner: inner.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(name = "Polyline", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPolyline {
    inner: Polyline,
}

#[pymethods]
impl PyPolyline {
    #[new]
    #[pyo3(signature = (time, positions, *, motions=None))]
    fn new(
        time: &Bound<'_, PyAny>,
        positions: &Bound<'_, PyAny>,
        motions: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let times = time
            .try_iter()?
            .map(|item| numeric_from_any(&item?))
            .collect::<PyResult<Vec<_>>>()?;
        let positions = positions_from_iterable(positions)?;
        let motions = match motions {
            Some(motions) => {
                let mut parsed = Vec::new();
                for item in motions.try_iter()? {
                    let item = item?;
                    if item.is_none() {
                        parsed.push(None);
                    } else if let Ok(motion) = item.extract::<PyRef<'_, PyMotion>>() {
                        parsed.push(Some(motion.inner.clone()));
                    } else {
                        return Err(PyTypeError::new_err(
                            "motions must contain Motion objects or None",
                        ));
                    }
                }
                Some(parsed)
            }
            None => None,
        };
        Ok(Self {
            inner: Polyline::new(times, positions, motions).map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Polyline::parse_xml(&xml, state::current_version())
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
    fn time(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .times()
            .iter()
            .map(|value| numeric_to_py(py, value))
            .collect()
    }

    #[getter]
    fn positions(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .positions()
            .iter()
            .cloned()
            .map(|position| position_to_py(py, position))
            .collect()
    }

    #[getter]
    fn motions(&self) -> Vec<Option<PyMotion>> {
        self.inner
            .motions()
            .iter()
            .cloned()
            .map(|motion| motion.map(|inner| PyMotion { inner }))
            .collect()
    }
}

#[pyclass(name = "Clothoid", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyClothoid {
    inner: Clothoid,
}

#[pymethods]
impl PyClothoid {
    #[new]
    #[pyo3(signature = (curvature, curvature_change, length, startposition, starttime=None, stoptime=None))]
    fn new(
        curvature: &Bound<'_, PyAny>,
        curvature_change: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
        startposition: &Bound<'_, PyAny>,
        starttime: Option<&Bound<'_, PyAny>>,
        stoptime: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Clothoid::new(
                numeric_from_any(curvature)?,
                numeric_from_any(curvature_change)?,
                numeric_from_any(length)?,
                position_from_any(startposition)?,
                starttime.map(numeric_from_any).transpose()?,
                stoptime.map(numeric_from_any).transpose()?,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Clothoid::parse_xml(&xml, state::current_version())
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
    fn curvature(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.curvature())
    }
    #[getter]
    fn curvature_change(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.curvature_change())
    }
    #[getter]
    fn length(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.length())
    }
    #[getter]
    fn startposition(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.start_position().clone())
    }
    #[getter]
    fn starttime(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.start_time())
    }
    #[getter]
    fn stoptime(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.stop_time())
    }
}

#[pyclass(name = "ControlPoint", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyControlPoint {
    inner: ControlPoint,
}

#[pymethods]
impl PyControlPoint {
    #[new]
    #[pyo3(signature = (position, time=None, weight=None))]
    fn new(
        position: &Bound<'_, PyAny>,
        time: Option<&Bound<'_, PyAny>>,
        weight: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ControlPoint::new(
                position_from_any(position)?,
                time.map(numeric_from_any).transpose()?,
                weight.map(numeric_from_any).transpose()?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ControlPoint::parse_xml(&xml, state::current_version())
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
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }
    #[getter]
    fn time(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.time())
    }
    #[getter]
    fn weight(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.weight())
    }
}

#[pyclass(name = "Nurbs", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyNurbs {
    inner: Nurbs,
}

#[pymethods]
impl PyNurbs {
    #[new]
    fn new(order: i32) -> Self {
        Self {
            inner: Nurbs::new(order),
        }
    }

    fn add_knots<'py>(
        slf: &Bound<'py, Self>,
        knots: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let mut parsed = Vec::new();
        for knot in knots.try_iter()? {
            parsed.push(python_string(&knot?)?);
        }
        slf.borrow_mut().inner.add_knots(parsed);
        Ok(slf.clone())
    }

    fn add_control_point<'py>(
        slf: &Bound<'py, Self>,
        controlpoint: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(point) = controlpoint.extract::<PyRef<'_, PyControlPoint>>() else {
            return Err(PyTypeError::new_err(
                "controlpoint input is not of type ControlPoint",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_control_point(point.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Nurbs::parse_xml(&xml, state::current_version())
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
    fn order(&self) -> i32 {
        self.inner.order()
    }

    #[getter]
    fn controlpoints(&self) -> Vec<PyControlPoint> {
        self.inner
            .control_points()
            .iter()
            .cloned()
            .map(|inner| PyControlPoint { inner })
            .collect()
    }

    #[getter]
    fn knots(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .knots()
            .iter()
            .map(|knot| {
                NumericValue::parse(knot)
                    .map_err(map_engine_error)
                    .and_then(|value| numeric_to_py(py, &value))
            })
            .collect()
    }
}

#[pyclass(name = "Polygon", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPolygon {
    pub(crate) inner: Polygon,
}

#[pymethods]
impl PyPolygon {
    #[new]
    fn new(positions: &Bound<'_, PyAny>) -> PyResult<Self> {
        if !positions.is_instance_of::<PyList>() {
            return Err(PyTypeError::new_err(
                "positions input is not a list of PositionType objects",
            ));
        }
        let parsed = positions_from_iterable(positions).map_err(|_| {
            PyTypeError::new_err("positions input is not a list of PositionType objects")
        })?;
        Ok(Self {
            inner: Polygon::new(parsed).map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Polygon::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn positions(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .positions()
            .iter()
            .cloned()
            .map(|position| position_to_py(py, position))
            .collect()
    }
}

fn road_cursor_from_any(value: &Bound<'_, PyAny>) -> PyResult<RoadCursor> {
    let items: Vec<Bound<'_, PyAny>> = value.try_iter()?.collect::<PyResult<_>>()?;
    if items.len() != 3 {
        return Err(PyTypeError::new_err(
            "road cursor must contain roadid, s, and lanes",
        ));
    }
    let road_id = python_string(&items[0])?;
    let s = match &items[1] {
        value if value.is_none() => "0.0".to_owned(),
        value => numeric_from_any(value)?.python_string(),
    };
    let mut lanes = Vec::new();
    if !items[2].is_none() {
        for lane in items[2].try_iter()? {
            lanes.push(integer_string_from_any(&lane?)?);
        }
    }
    Ok(RoadCursor::new(road_id, s, lanes))
}

#[pyclass(name = "RoadRange", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRoadRange {
    pub(crate) inner: RoadRange,
}

#[pymethods]
impl PyRoadRange {
    #[new]
    #[pyo3(signature = (length=None, roadcursors=None))]
    fn new(
        length: Option<&Bound<'_, PyAny>>,
        roadcursors: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let length = length.map(numeric_from_any).transpose()?;
        let mut cursors = Vec::new();
        if let Some(roadcursors) = roadcursors {
            for cursor in roadcursors.try_iter()? {
                cursors.push(road_cursor_from_any(&cursor?)?);
            }
        }
        Ok(Self {
            inner: RoadRange::new(length, cursors),
        })
    }

    #[pyo3(signature = (roadid, s=None, lanes=None))]
    fn add_cursor<'py>(
        slf: &Bound<'py, Self>,
        roadid: &Bound<'_, PyAny>,
        s: Option<&Bound<'_, PyAny>>,
        lanes: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let mut parsed_lanes = Vec::new();
        if let Some(lanes) = lanes {
            for lane in lanes.try_iter()? {
                parsed_lanes.push(integer_string_from_any(&lane?)?);
            }
        }
        slf.borrow_mut().inner.add_cursor(RoadCursor::new(
            python_string(roadid)?,
            s.map(numeric_from_any)
                .transpose()?
                .unwrap_or_else(|| NumericValue::number(0.0))
                .python_string(),
            parsed_lanes,
        ));
        Ok(slf.clone())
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

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        RoadRange::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn length(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.length())
    }

    #[getter]
    fn roadcursors(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .cursors()
            .iter()
            .map(|cursor| {
                let s = NumericValue::parse(cursor.s()).map_err(map_engine_error)?;
                let s = numeric_to_py(py, &s)?;
                let lanes = cursor
                    .lanes()
                    .iter()
                    .map(|lane| string_to_integer_value(py, lane))
                    .collect::<PyResult<Vec<_>>>()?;
                let lanes = pyo3::types::PyList::new(py, lanes)?;
                let outer = pyo3::types::PyList::new(
                    py,
                    [
                        cursor.road_id().into_bound_py_any(py)?,
                        s.into_bound(py),
                        lanes.into_any(),
                    ],
                )?;
                Ok(outer.into_any().unbind())
            })
            .collect()
    }
}

#[pyclass(name = "ClothoidSplineSegment", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyClothoidSplineSegment {
    inner: ClothoidSplineSegment,
}

#[pymethods]
impl PyClothoidSplineSegment {
    #[new]
    #[pyo3(signature = (curvature_start, curvature_end, length, h_offset=None, time_start=None, position_start=None))]
    fn new(
        curvature_start: &Bound<'_, PyAny>,
        curvature_end: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
        h_offset: Option<&Bound<'_, PyAny>>,
        time_start: Option<&Bound<'_, PyAny>>,
        position_start: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let positions = match position_start {
            Some(value) if !value.is_none() => {
                if !value.is_instance_of::<PyList>() {
                    return Err(PyTypeError::new_err(
                        "position_start elements must be of type _PositionType or None",
                    ));
                }
                positions_from_iterable(value).map_err(|_| {
                    PyTypeError::new_err(
                        "position_start elements must be of type _PositionType or None",
                    )
                })?
            }
            _ => Vec::new(),
        };
        Ok(Self {
            inner: ClothoidSplineSegment::new(
                numeric_from_any(curvature_start)?,
                numeric_from_any(curvature_end)?,
                numeric_from_any(length)?,
                h_offset.map(numeric_from_any).transpose()?,
                time_start.map(numeric_from_any).transpose()?,
                positions,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ClothoidSplineSegment::parse_xml(&xml, state::current_version())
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
    fn curvature_start(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.curvature_start())
    }
    #[getter]
    fn curvature_end(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.curvature_end())
    }
    #[getter]
    fn length(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.length())
    }
    #[getter]
    fn h_offset(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.h_offset())
    }
    #[getter]
    fn time_start(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.time_start())
    }
    #[getter]
    fn position_start(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .position_start()
            .iter()
            .cloned()
            .map(|position| position_to_py(py, position))
            .collect()
    }
}

#[pyclass(name = "ClothoidSpline", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyClothoidSpline {
    inner: ClothoidSpline,
}

#[pymethods]
impl PyClothoidSpline {
    #[new]
    #[pyo3(signature = (segments, time_end=None))]
    fn new(segments: &Bound<'_, PyAny>, time_end: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut parsed = Vec::new();
        for segment in segments.try_iter()? {
            let segment = segment?;
            let Ok(segment) = segment.extract::<PyRef<'_, PyClothoidSplineSegment>>() else {
                return Err(PyTypeError::new_err(
                    "segments must contain ClothoidSplineSegment objects",
                ));
            };
            parsed.push(segment.inner.clone());
        }
        Ok(Self {
            inner: ClothoidSpline::new(parsed, time_end.map(numeric_from_any).transpose()?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ClothoidSpline::parse_xml(&xml, state::current_version())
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
    fn segments(&self) -> Vec<PyClothoidSplineSegment> {
        self.inner
            .segments()
            .iter()
            .cloned()
            .map(|inner| PyClothoidSplineSegment { inner })
            .collect()
    }

    #[getter]
    fn time_end(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        optional_numeric_to_py(py, self.inner.time_end())
    }
}

#[pyclass(name = "Waypoint", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyWaypoint {
    inner: Waypoint,
}

#[pymethods]
impl PyWaypoint {
    #[new]
    fn new(position: &Bound<'_, PyAny>, routestrategy: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Waypoint::new(
                position_from_any(position)
                    .map_err(|_| PyTypeError::new_err("position input not a valid Position"))?,
                route_strategy_from_any(routestrategy)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Waypoint::parse_xml(&xml, state::current_version())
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
    fn position(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        position_to_py(py, self.inner.position().clone())
    }
    #[getter]
    fn routestrategy(&self) -> PyRouteStrategy {
        PyRouteStrategy {
            inner: self.inner.route_strategy().clone(),
        }
    }
}

#[pyclass(name = "Route", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRoute {
    pub(crate) inner: Route,
}

#[pymethods]
impl PyRoute {
    #[new]
    #[pyo3(signature = (name, closed=false))]
    fn new(name: String, closed: bool) -> Self {
        Self {
            inner: Route::new(name, closed),
        }
    }

    fn add_waypoint<'py>(
        slf: &Bound<'py, Self>,
        position: &Bound<'_, PyAny>,
        routestrategy: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_waypoint(
            position_from_any(position)
                .map_err(|_| PyTypeError::new_err("position input not a valid Position"))?,
            route_strategy_from_any(routestrategy)?,
        );
        Ok(slf.clone())
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(parameter) = parameter.extract::<PyRef<'_, PyParameter>>() else {
            return Err(PyTypeError::new_err(
                "input parameter is not of type Parameter",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
        Ok(slf.clone())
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

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Route::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn closed(&self) -> bool {
        self.inner.closed()
    }
    #[getter]
    fn waypoints(&self) -> Vec<PyWaypoint> {
        self.inner
            .waypoints()
            .iter()
            .cloned()
            .map(|inner| PyWaypoint { inner })
            .collect()
    }
    #[getter]
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }
}

#[pyclass(name = "Trajectory", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrajectory {
    pub(crate) inner: Trajectory,
}

#[pymethods]
impl PyTrajectory {
    #[new]
    fn new(name: String, closed: bool) -> Self {
        Self {
            inner: Trajectory::new(name, closed),
        }
    }

    fn add_shape<'py>(
        slf: &Bound<'py, Self>,
        shape: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_shape(shape_from_any(shape)?);
        Ok(slf.clone())
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(parameter) = parameter.extract::<PyRef<'_, PyParameter>>() else {
            return Err(PyTypeError::new_err(
                "input parameter is not of type Parameter",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
        Ok(slf.clone())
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

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Trajectory::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn closed(&self) -> bool {
        self.inner.closed()
    }
    #[getter]
    fn shapes(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.shape() {
            Some(shape) => shape_to_py(py, shape),
            None => Ok(py.None()),
        }
    }
    #[getter]
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRouteStrategy>()?;
    module.add_class::<PyLaneLayerType>()?;
    module.add_class::<PyWorldPosition>()?;
    module.add_class::<PyRelativeWorldPosition>()?;
    module.add_class::<PyRelativeObjectPosition>()?;
    module.add_class::<PyRoadPosition>()?;
    module.add_class::<PyRelativeRoadPosition>()?;
    module.add_class::<PyLanePosition>()?;
    module.add_class::<PyRelativeLanePosition>()?;
    module.add_class::<PyGeoPosition>()?;
    module.add_class::<PyRoutePositionOfCurrentEntity>()?;
    module.add_class::<PyRoutePositionInRoadCoordinates>()?;
    module.add_class::<PyRoutePositionInLaneCoordinates>()?;
    module.add_class::<PyTrajectoryPosition>()?;
    module.add_class::<PyMotion>()?;
    module.add_class::<PyPolyline>()?;
    module.add_class::<PyClothoid>()?;
    module.add_class::<PyControlPoint>()?;
    module.add_class::<PyNurbs>()?;
    module.add_class::<PyPolygon>()?;
    module.add_class::<PyRoadRange>()?;
    module.add_class::<PyClothoidSplineSegment>()?;
    module.add_class::<PyClothoidSpline>()?;
    module.add_class::<PyWaypoint>()?;
    module.add_class::<PyRoute>()?;
    module.add_class::<PyTrajectory>()?;
    Ok(())
}

#[pyclass(name = "_PositionFactory", module = "scenariogeneration.xosc.position")]
struct PyPositionFactory;

#[pymethods]
impl PyPositionFactory {
    #[staticmethod]
    fn parse_position(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        let position =
            Position::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?;
        position_to_py(py, position)
    }
}

#[pyclass(name = "_ShapeFactory", module = "scenariogeneration.xosc.position")]
struct PyShapeFactory;

#[pymethods]
impl PyShapeFactory {
    #[staticmethod]
    fn parse_shape(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        let shape =
            TrajectoryShape::parse_xml(&xml, state::current_version()).map_err(map_engine_error)?;
        shape_to_py(py, &shape)
    }
}

pub(crate) fn register_module(module: &Bound<'_, PyModule>) -> PyResult<()> {
    register(module)?;
    module.add_class::<PyPositionFactory>()?;
    module.add_class::<PyShapeFactory>()?;
    Ok(())
}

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
    PyRouteStrategy,
    PyLaneLayerType,
    PyWorldPosition,
    PyRelativeWorldPosition,
    PyRelativeObjectPosition,
    PyRoadPosition,
    PyRelativeRoadPosition,
    PyLanePosition,
    PyRelativeLanePosition,
    PyGeoPosition,
    PyRoutePositionOfCurrentEntity,
    PyRoutePositionInRoadCoordinates,
    PyRoutePositionInLaneCoordinates,
    PyTrajectoryPosition,
    PyMotion,
    PyPolyline,
    PyClothoid,
    PyControlPoint,
    PyNurbs,
    PyPolygon,
    PyRoadRange,
    PyClothoidSplineSegment,
    PyClothoidSpline,
    PyWaypoint,
    PyRoute,
    PyTrajectory,
);
