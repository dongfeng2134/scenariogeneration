use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyModule};
use sg_engine::xodr::{
    Corner, CornerLocal, CornerRoad, CurveLocal, Dependency, Dynamic, GeometryType, Marking,
    ObjectReference, ObjectRepeat, ObjectType, Orientation, Outline, ParkingSpace, Reference,
    RoadObject, RoadObjectKind, RoadSignalKind, Signal, SignalReference, SignalRestrictionType,
    SignalSemantics, Skeleton, SkeletonPolyline, SkeletonVertex, StaticBoard, Tunnel, TunnelType,
    Validity, VertexLocal, VertexRoad,
};

use crate::xodr_enums::{
    PyObjectType, PySignalRestrictionType, access_from_any, dynamic_from_any, fill_type_from_any,
    lane_layer_from_any, lane_type_from_any, orientation_from_any, person_category_from_any,
    road_mark_color_from_any, road_mark_weight_from_any, side_type_from_any,
    signal_lane_semantic_from_any, tunnel_type_from_any, vehicle_category_from_any,
};
use crate::xodr_geometry::{PyArc, PyLine, PyParamPoly3, geometry_type_from_any};
use crate::{impl_xodr_base_methods, impl_xodr_xml_methods, map_engine_error};

fn optional_enum<T>(
    value: Option<&Bound<'_, PyAny>>,
    converter: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Option<T>> {
    match value {
        Some(value) if !value.is_none() => converter(value).map(Some),
        _ => Ok(None),
    }
}

fn optional_string(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<String>> {
    match value {
        Some(value) if !value.is_none() => crate::xosc_parameters::python_string(value).map(Some),
        _ => Ok(None),
    }
}

fn optional_number(value: Option<&Bound<'_, PyAny>>) -> PyResult<(Option<f64>, Option<String>)> {
    match value.filter(|value| !value.is_none()) {
        Some(value) => Ok((Some(value.extract::<f64>()?), Some(stringified(value)?))),
        None => Ok((None, None)),
    }
}

fn stringified(value: &Bound<'_, PyAny>) -> PyResult<String> {
    crate::xosc_parameters::python_string(value)
}

fn enum_sequence<T>(
    value: Option<&Bound<'_, PyAny>>,
    converter: impl Fn(&Bound<'_, PyAny>) -> PyResult<T>,
) -> PyResult<Vec<T>> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(Vec::new());
    };
    let mut values = Vec::new();
    for item in value.try_iter()? {
        values.push(converter(&item?)?);
    }
    Ok(values)
}

fn object_type_name(value: Option<&Bound<'_, PyAny>>, default: ObjectType) -> PyResult<String> {
    match value.filter(|value| !value.is_none()) {
        Some(value) => {
            if let Ok(value) = value.extract::<PyRef<'_, PyObjectType>>() {
                Ok(value.inner.as_str().to_owned())
            } else if let Ok(value) = value.extract::<String>() {
                Ok(value)
            } else {
                Err(PyTypeError::new_err("Type must be an ObjectType or string"))
            }
        }
        None => Ok(default.as_str().to_owned()),
    }
}

fn signal_type_name(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<PyRef<'_, PyObjectType>>() {
        Ok(value.inner.as_str().to_owned())
    } else if let Ok(value) = value.extract::<String>() {
        Ok(value)
    } else {
        Err(PyTypeError::new_err("Type must be an ObjectType or string"))
    }
}

fn curve_geometry_from_any(value: &Bound<'_, PyAny>) -> PyResult<GeometryType> {
    if value.extract::<PyRef<'_, PyLine>>().is_ok()
        || value.extract::<PyRef<'_, PyArc>>().is_ok()
        || value.extract::<PyRef<'_, PyParamPoly3>>().is_ok()
    {
        geometry_type_from_any(value)
    } else {
        Err(PyTypeError::new_err(
            "geometry must be a Line, Arc, or ParamPoly3",
        ))
    }
}

fn skeleton_vertex_from_any(value: &Bound<'_, PyAny>) -> PyResult<SkeletonVertex> {
    if let Ok(value) = value.extract::<PyRef<'_, PyVertexLocal>>() {
        return Ok(value.inner.clone().into());
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyVertexRoad>>() {
        return Ok(value.inner.clone().into());
    }
    Err(PyTypeError::new_err(
        "vertex must be VertexLocal or VertexRoad",
    ))
}

fn corner_from_any(value: &Bound<'_, PyAny>) -> PyResult<Corner> {
    if let Ok(value) = value.extract::<PyRef<'_, PyCornerLocal>>() {
        return Ok(Corner::Local(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyCornerRoad>>() {
        return Ok(Corner::Road(value.inner.clone()));
    }
    Err(PyTypeError::new_err("Not a valid corner."))
}

#[pyclass(name = "Validity", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyValidity {
    pub(crate) inner: Validity,
}

#[pymethods]
impl PyValidity {
    #[new]
    #[pyo3(signature = (fromLane, toLane, *, layer=None))]
    fn new(
        #[expect(non_snake_case)] fromLane: i32,
        #[expect(non_snake_case)] toLane: i32,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Validity::new(fromLane, toLane, optional_enum(layer, lane_layer_from_any)?),
        })
    }
}

impl_xodr_xml_methods!(
    PyValidity,
    Validity,
    |inner: &Validity| Ok(inner.to_element()),
    |left: &Validity, right: &Validity| left == right
);
impl_xodr_base_methods!(PyValidity);

#[pyclass(name = "Dependency", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyDependency {
    pub(crate) inner: Dependency,
}

#[pymethods]
impl PyDependency {
    #[new]
    fn new(id: &Bound<'_, PyAny>, r#type: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Dependency::new(stringified(id)?, stringified(r#type)?),
        })
    }
}

impl_xodr_xml_methods!(
    PyDependency,
    Dependency,
    |inner: &Dependency| Ok(inner.to_element()),
    |left: &Dependency, right: &Dependency| left == right
);
impl_xodr_base_methods!(PyDependency);

#[pyclass(name = "Reference", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyReference {
    pub(crate) inner: Reference,
}

#[pymethods]
impl PyReference {
    #[new]
    #[pyo3(signature = (element_id, element_type, r#type=None))]
    fn new(
        element_id: &Bound<'_, PyAny>,
        element_type: &Bound<'_, PyAny>,
        r#type: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Reference::new(
                stringified(element_id)?,
                stringified(element_type)?,
                optional_string(r#type)?,
            ),
        })
    }
}

impl_xodr_xml_methods!(
    PyReference,
    Reference,
    |inner: &Reference| Ok(inner.to_element()),
    |left: &Reference, right: &Reference| left == right
);
impl_xodr_base_methods!(PyReference);

#[pyclass(name = "SignalSemantics", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySignalSemantics {
    pub(crate) inner: SignalSemantics,
}

#[pymethods]
impl PySignalSemantics {
    #[new]
    fn new() -> Self {
        Self {
            inner: SignalSemantics::new(),
        }
    }

    fn add_lane<'py>(
        slf: &Bound<'py, Self>,
        lane: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let lane = signal_lane_semantic_from_any(lane)?;
        slf.borrow_mut().inner.add_lane(lane);
        Ok(slf.clone())
    }

    #[pyo3(signature = (restriction, *, animal=false, persons=None, vehicles=None))]
    fn add_restriction<'py>(
        slf: &Bound<'py, Self>,
        restriction: &Bound<'_, PyAny>,
        animal: bool,
        persons: Option<&Bound<'_, PyAny>>,
        vehicles: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let restriction = signal_restriction_type_from_any(restriction)?;
        let persons = enum_sequence(persons, person_category_from_any)?;
        let vehicles = enum_sequence(vehicles, vehicle_category_from_any)?;
        slf.borrow_mut()
            .inner
            .add_restriction(restriction, animal, persons, vehicles)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PySignalSemantics,
    SignalSemantics,
    |inner: &SignalSemantics| Ok(inner.to_element()),
    |left: &SignalSemantics, right: &SignalSemantics| left == right
);
impl_xodr_base_methods!(PySignalSemantics);

#[pyclass(name = "StaticBoard", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyStaticBoard {
    pub(crate) inner: StaticBoard,
}

#[pymethods]
impl PyStaticBoard {
    #[new]
    fn new() -> Self {
        Self {
            inner: StaticBoard::new(),
        }
    }

    #[pyo3(signature = (sign, *, v=None, z=None))]
    fn add_sign<'py>(
        slf: &Bound<'py, Self>,
        sign: &Bound<'_, PyAny>,
        v: Option<&Bound<'_, PyAny>>,
        z: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let sign = sign
            .extract::<PyRef<'_, PySignal>>()
            .map_err(|_| PyTypeError::new_err("sign is not of type Signal"))?
            .inner
            .clone();
        let (v, v_text) = optional_number(v)?;
        let (z, z_text) = optional_number(z)?;
        slf.borrow_mut()
            .inner
            .add_sign_text(sign, v_text, z_text)
            .map_err(map_engine_error)?;
        let _ = (v, z);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyStaticBoard,
    StaticBoard,
    |inner: &StaticBoard| inner.to_element(),
    |left: &StaticBoard, right: &StaticBoard| left == right
);
impl_xodr_base_methods!(PyStaticBoard);

#[pyclass(name = "Signal", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySignal {
    pub(crate) inner: Signal,
}

#[pymethods]
impl PySignal {
    #[new]
    #[pyo3(signature = (
        s,
        t,
        country,
        Type,
        subtype="-1",
        countryRevision=None,
        id=None,
        name=None,
        dynamic=None,
        value=None,
        unit=None,
        zOffset=1.5,
        orientation=None,
        hOffset=0.0,
        pitch=0.0,
        roll=0.0,
        height=None,
        width=None,
        length=None,
        *,
        temporary=None,
        invalidated=None
    ))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        s: f64,
        t: f64,
        country: String,
        #[expect(non_snake_case)] Type: &Bound<'_, PyAny>,
        subtype: &str,
        #[expect(non_snake_case)] countryRevision: Option<String>,
        id: Option<&Bound<'_, PyAny>>,
        name: Option<String>,
        dynamic: Option<&Bound<'_, PyAny>>,
        value: Option<&Bound<'_, PyAny>>,
        unit: Option<String>,
        #[expect(non_snake_case)] zOffset: f64,
        orientation: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] hOffset: f64,
        pitch: f64,
        roll: f64,
        height: Option<f64>,
        width: Option<f64>,
        length: Option<f64>,
        temporary: Option<bool>,
        invalidated: Option<bool>,
    ) -> PyResult<Self> {
        let dynamic = optional_enum(dynamic, dynamic_from_any)?.unwrap_or(Dynamic::No);
        let orientation =
            optional_enum(orientation, orientation_from_any)?.unwrap_or(Orientation::Positive);
        let value = match value.filter(|value| !value.is_none()) {
            Some(value) => Some(value.extract::<f64>().or_else(|_| {
                value
                    .extract::<String>()?
                    .parse::<f64>()
                    .map_err(|_| PyTypeError::new_err("value must be a number"))
            })?),
            None => None,
        };
        let id = optional_string(id)?;
        let mut inner = Signal::new(
            s,
            t,
            country,
            signal_type_name(Type)?,
            subtype.to_owned(),
            dynamic,
            id,
        )
        .with_z_offset(zOffset)
        .with_orientation(orientation)
        .with_dimensions(width, height, length)
        .with_pose(pitch, roll, hOffset)
        .with_optional_value(value, unit)
        .with_flags(temporary, invalidated);
        if let Some(name) = name {
            inner = inner.with_name(name);
        }
        if let Some(revision) = countryRevision {
            inner = inner.with_country_revision(revision);
        }
        Ok(Self { inner })
    }

    #[getter]
    fn id(&self) -> Option<String> {
        self.inner.id().map(str::to_owned)
    }

    #[setter]
    fn set_id(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_id(optional_string(Some(value))?);
        Ok(())
    }

    #[getter]
    fn s(&self) -> f64 {
        self.inner
            .attributes()
            .ok()
            .and_then(|attributes| {
                attributes
                    .into_iter()
                    .find(|(name, _)| name == "s")
                    .and_then(|(_, value)| value.parse().ok())
            })
            .unwrap_or_default()
    }

    #[pyo3(signature = (fromLane, toLane, *, layer=None))]
    fn add_validity<'py>(
        slf: &Bound<'py, Self>,
        #[expect(non_snake_case)] fromLane: i32,
        #[expect(non_snake_case)] toLane: i32,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let layer = optional_enum(layer, lane_layer_from_any)?;
        slf.borrow_mut()
            .inner
            .add_validity(fromLane, toLane, layer)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    fn add_static_board<'py>(
        slf: &Bound<'py, Self>,
        board: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let board = board
            .extract::<PyRef<'_, PyStaticBoard>>()
            .map_err(|_| PyTypeError::new_err("board is not of type StaticBoard"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_static_board(board);
        Ok(slf.clone())
    }

    fn set_semantics<'py>(
        slf: &Bound<'py, Self>,
        semantics: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let semantics = semantics
            .extract::<PyRef<'_, PySignalSemantics>>()
            .map_err(|_| PyTypeError::new_err("semantics is not of type SignalSemantics"))?
            .inner
            .clone();
        slf.borrow_mut().inner.set_semantics(semantics);
        Ok(slf.clone())
    }

    fn add_reference<'py>(
        slf: &Bound<'py, Self>,
        reference: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let reference = reference
            .extract::<PyRef<'_, PyReference>>()
            .map_err(|_| PyTypeError::new_err("reference is not of type Reference"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_reference(reference);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PySignal,
    Signal,
    |inner: &Signal| inner.to_element(),
    |left: &Signal, right: &Signal| left == right
);
impl_xodr_base_methods!(PySignal);

#[pyclass(name = "ObjectReference", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyObjectReference {
    pub(crate) inner: ObjectReference,
}

#[pymethods]
impl PyObjectReference {
    #[new]
    #[pyo3(signature = (s, t, id, orientation=None, validLength=None, zOffset=None))]
    fn new(
        s: f64,
        t: f64,
        id: &Bound<'_, PyAny>,
        orientation: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] validLength: Option<f64>,
        #[expect(non_snake_case)] zOffset: Option<f64>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: ObjectReference::new(
                s,
                t,
                stringified(id)?,
                optional_enum(orientation, orientation_from_any)?.unwrap_or(Orientation::None),
                validLength,
                zOffset,
            ),
        })
    }

    #[pyo3(signature = (fromLane, toLane, *, layer=None))]
    fn add_validity<'py>(
        slf: &Bound<'py, Self>,
        #[expect(non_snake_case)] fromLane: i32,
        #[expect(non_snake_case)] toLane: i32,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let layer = optional_enum(layer, lane_layer_from_any)?;
        slf.borrow_mut()
            .inner
            .add_validity(fromLane, toLane, layer)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyObjectReference,
    ObjectReference,
    |inner: &ObjectReference| Ok(inner.to_element()),
    |left: &ObjectReference, right: &ObjectReference| left == right
);
impl_xodr_base_methods!(PyObjectReference);

#[pyclass(name = "SignalReference", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySignalReference {
    pub(crate) inner: SignalReference,
}

#[pymethods]
impl PySignalReference {
    #[new]
    #[pyo3(signature = (s, t, id=None, orientation=None))]
    fn new(
        s: f64,
        t: f64,
        id: Option<&Bound<'_, PyAny>>,
        orientation: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: SignalReference::new(
                s,
                t,
                optional_string(id)?,
                optional_enum(orientation, orientation_from_any)?.unwrap_or(Orientation::Positive),
            ),
        })
    }

    #[getter]
    fn id(&self) -> Option<String> {
        self.inner.id().map(str::to_owned)
    }

    #[setter]
    fn set_id(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_id(optional_string(Some(value))?);
        Ok(())
    }

    #[pyo3(signature = (fromLane, toLane, *, layer=None))]
    fn add_validity<'py>(
        slf: &Bound<'py, Self>,
        #[expect(non_snake_case)] fromLane: i32,
        #[expect(non_snake_case)] toLane: i32,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let layer = optional_enum(layer, lane_layer_from_any)?;
        slf.borrow_mut()
            .inner
            .add_validity(fromLane, toLane, layer)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PySignalReference,
    SignalReference,
    |inner: &SignalReference| Ok(inner.to_element()),
    |left: &SignalReference, right: &SignalReference| left == right
);
impl_xodr_base_methods!(PySignalReference);

#[pyclass(name = "Object", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyRoadObject {
    pub(crate) inner: RoadObject,
}

#[pymethods]
impl PyRoadObject {
    #[new]
    #[pyo3(signature = (
        s,
        t,
        Type=None,
        subtype=None,
        id=None,
        name=None,
        dynamic=None,
        zOffset=0.0,
        orientation=None,
        hdg=0.0,
        pitch=0.0,
        roll=0.0,
        width=None,
        length=None,
        height=None,
        radius=None,
        validLength=None,
        *,
        temporary=None,
        invalidated=None
    ))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        s: f64,
        t: f64,
        #[expect(non_snake_case)] Type: Option<&Bound<'_, PyAny>>,
        subtype: Option<String>,
        id: Option<&Bound<'_, PyAny>>,
        name: Option<String>,
        dynamic: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] zOffset: f64,
        orientation: Option<&Bound<'_, PyAny>>,
        hdg: f64,
        pitch: f64,
        roll: f64,
        width: Option<f64>,
        length: Option<f64>,
        height: Option<f64>,
        radius: Option<f64>,
        #[expect(non_snake_case)] validLength: Option<f64>,
        temporary: Option<bool>,
        invalidated: Option<bool>,
    ) -> PyResult<Self> {
        let mut inner = RoadObject::new(s, t, object_type_name(Type, ObjectType::None)?)
            .with_dynamic(optional_enum(dynamic, dynamic_from_any)?.unwrap_or(Dynamic::No))
            .with_pose(zOffset, hdg, pitch, roll)
            .with_dimensions(width, length, height, radius, validLength)
            .with_flags(temporary, invalidated);
        if let Some(id) = optional_string(id)? {
            inner = inner.with_id(id);
        }
        if let Some(name) = name {
            inner = inner.with_name(name);
        }
        if let Some(subtype) = subtype {
            inner = inner.with_subtype(subtype);
        }
        inner = inner.with_orientation(
            optional_enum(orientation, orientation_from_any)?.unwrap_or(Orientation::None),
        );
        Ok(Self { inner })
    }

    #[getter]
    fn id(&self) -> Option<String> {
        self.inner.id().map(str::to_owned)
    }

    #[setter]
    fn set_id(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_id(optional_string(Some(value))?);
        Ok(())
    }

    #[pyo3(signature = (
        repeatLength,
        repeatDistance,
        sStart=None,
        tStart=None,
        tEnd=None,
        heightStart=None,
        heightEnd=None,
        zOffsetStart=None,
        zOffsetEnd=None,
        widthStart=None,
        widthEnd=None,
        lengthStart=None,
        lengthEnd=None,
        radiusStart=None,
        radiusEnd=None,
        detachFromReferenceLine=None,
        *,
        bT=None,
        cT=None,
        dT=None
    ))]
    #[expect(clippy::too_many_arguments)]
    fn repeat(
        &mut self,
        #[expect(non_snake_case)] repeatLength: &Bound<'_, PyAny>,
        #[expect(non_snake_case)] repeatDistance: &Bound<'_, PyAny>,
        #[expect(non_snake_case)] sStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] tStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] tEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] heightStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] heightEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] zOffsetStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] zOffsetEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] widthStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] widthEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] lengthStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] lengthEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] radiusStart: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] radiusEnd: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] detachFromReferenceLine: Option<bool>,
        #[expect(non_snake_case)] bT: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] cT: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] dT: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let repeat_length = repeatLength.extract::<f64>()?;
        let repeat_distance = repeatDistance.extract::<f64>()?;
        let (s_start, s_start_text) = optional_number(sStart)?;
        let (t_start, t_start_text) = optional_number(tStart)?;
        let (t_end, t_end_text) = optional_number(tEnd)?;
        let (height_start, height_start_text) = optional_number(heightStart)?;
        let (height_end, height_end_text) = optional_number(heightEnd)?;
        let (_z_offset_start, z_offset_start_text) = optional_number(zOffsetStart)?;
        let (_z_offset_end, z_offset_end_text) = optional_number(zOffsetEnd)?;
        let (width_start, width_start_text) = optional_number(widthStart)?;
        let (width_end, width_end_text) = optional_number(widthEnd)?;
        let (length_start, length_start_text) = optional_number(lengthStart)?;
        let (length_end, length_end_text) = optional_number(lengthEnd)?;
        let (radius_start, radius_start_text) = optional_number(radiusStart)?;
        let (radius_end, radius_end_text) = optional_number(radiusEnd)?;
        let (bt, bt_text) = optional_number(bT)?;
        let (ct, ct_text) = optional_number(cT)?;
        let (dt, dt_text) = optional_number(dT)?;

        let mut repeat = ObjectRepeat::new(
            repeat_length,
            repeat_distance,
            self.inner.s(),
            self.inner.t(),
            self.inner.height(),
            self.inner.z_offset(),
        )
        .with_start(s_start, t_start)
        .with_end(t_end)
        .with_heights(height_start, height_end)
        .with_widths(width_start, width_end)
        .with_lengths(length_start, length_end)
        .with_radii(radius_start, radius_end)
        .with_detach(detachFromReferenceLine)
        .with_polynomial(bt, ct, dt)
        .with_attribute("length", stringified(repeatLength)?)
        .with_attribute("distance", stringified(repeatDistance)?);
        for (name, value) in [
            ("s", s_start_text),
            ("tStart", t_start_text),
            ("tEnd", t_end_text),
            ("heightStart", height_start_text),
            ("heightEnd", height_end_text),
            ("zOffsetStart", z_offset_start_text),
            ("zOffsetEnd", z_offset_end_text),
            ("widthStart", width_start_text),
            ("widthEnd", width_end_text),
            ("lengthStart", length_start_text),
            ("lengthEnd", length_end_text),
            ("radiusStart", radius_start_text),
            ("radiusEnd", radius_end_text),
            ("bT", bt_text),
            ("cT", ct_text),
            ("dT", dt_text),
        ] {
            if let Some(value) = value {
                repeat = repeat.with_attribute(name, value);
            }
        }
        self.inner.add_repeat(repeat);
        Ok(())
    }

    #[pyo3(signature = (fromLane, toLane, *, layer=None))]
    fn add_validity<'py>(
        slf: &Bound<'py, Self>,
        #[expect(non_snake_case)] fromLane: i32,
        #[expect(non_snake_case)] toLane: i32,
        layer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let layer = optional_enum(layer, lane_layer_from_any)?;
        slf.borrow_mut()
            .inner
            .add_validity(fromLane, toLane, layer)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    fn add_outline(&mut self, outline: &Bound<'_, PyAny>) -> PyResult<()> {
        let outline = outline
            .extract::<PyRef<'_, PyOutline>>()
            .map_err(|_| PyTypeError::new_err("outline is not of type Outline"))?
            .inner
            .clone();
        self.inner.add_outline(outline);
        Ok(())
    }

    fn add_parking_space(&mut self, parking_space: &Bound<'_, PyAny>) -> PyResult<()> {
        let parking_space = parking_space
            .extract::<PyRef<'_, PyParkingSpace>>()
            .map_err(|_| PyTypeError::new_err("parking_space is not of type ParkingSpace"))?
            .inner
            .clone();
        self.inner.add_parking_space(parking_space);
        Ok(())
    }

    fn add_marking(&mut self, marking: &Bound<'_, PyAny>) -> PyResult<()> {
        let marking = marking
            .extract::<PyRef<'_, PyMarking>>()
            .map_err(|_| PyTypeError::new_err("marking is not of type Marking"))?
            .inner
            .clone();
        self.inner.add_marking(marking);
        Ok(())
    }

    fn set_skeleton<'py>(
        slf: &Bound<'py, Self>,
        skeleton: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let skeleton = skeleton
            .extract::<PyRef<'_, PySkeleton>>()
            .map_err(|_| PyTypeError::new_err("skeleton is not of type Skeleton"))?
            .inner
            .clone();
        slf.borrow_mut().inner.set_skeleton(skeleton);
        Ok(slf.clone())
    }

    #[pyo3(signature = (friction=None, roadMarkColor=None, roughness=None, surface=None))]
    fn add_material(
        &mut self,
        friction: Option<f64>,
        #[expect(non_snake_case)] roadMarkColor: Option<&Bound<'_, PyAny>>,
        roughness: Option<f64>,
        surface: Option<String>,
    ) -> PyResult<()> {
        let color = optional_enum(roadMarkColor, road_mark_color_from_any)?;
        self.inner.add_material(friction, color, roughness, surface);
        Ok(())
    }
}

impl_xodr_xml_methods!(
    PyRoadObject,
    RoadObject,
    |inner: &RoadObject| inner.to_element(),
    |left: &RoadObject, right: &RoadObject| left == right
);
impl_xodr_base_methods!(PyRoadObject);

#[pyclass(name = "Tunnel", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyTunnel {
    pub(crate) inner: Tunnel,
}

#[pymethods]
impl PyTunnel {
    #[new]
    #[pyo3(signature = (s, length, id, name, tunnel_type=None, daylight=0.5, lighting=0.5))]
    fn new(
        s: f64,
        length: f64,
        id: &Bound<'_, PyAny>,
        name: &Bound<'_, PyAny>,
        tunnel_type: Option<&Bound<'_, PyAny>>,
        daylight: f64,
        lighting: f64,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Tunnel::new(
                s,
                length,
                stringified(id)?,
                stringified(name)?,
                optional_enum(tunnel_type, tunnel_type_from_any)?.unwrap_or(TunnelType::Standard),
                daylight,
                lighting,
            ),
        })
    }

    #[getter]
    fn id(&self) -> String {
        self.inner.id().to_owned()
    }

    #[setter]
    fn set_id(&mut self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner.set_id(stringified(value)?);
        Ok(())
    }
}

impl_xodr_xml_methods!(
    PyTunnel,
    Tunnel,
    |inner: &Tunnel| Ok(inner.to_element()),
    |left: &Tunnel, right: &Tunnel| left == right
);
impl_xodr_base_methods!(PyTunnel);

#[pyclass(name = "CornerLocal", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCornerLocal {
    pub(crate) inner: CornerLocal,
}

#[pymethods]
impl PyCornerLocal {
    #[new]
    #[pyo3(signature = (u, v, z, height, id=None))]
    fn new(u: f64, v: f64, z: f64, height: f64, id: Option<i32>) -> Self {
        Self {
            inner: CornerLocal::new(u, v, z, height, id),
        }
    }
}

impl_xodr_xml_methods!(
    PyCornerLocal,
    CornerLocal,
    |inner: &CornerLocal| Ok(inner.to_element()),
    |left: &CornerLocal, right: &CornerLocal| left == right
);
impl_xodr_base_methods!(PyCornerLocal);

#[pyclass(name = "CornerRoad", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCornerRoad {
    pub(crate) inner: CornerRoad,
}

#[pymethods]
impl PyCornerRoad {
    #[new]
    #[pyo3(signature = (s, t, dz, height, id=None))]
    fn new(s: f64, t: f64, dz: f64, height: f64, id: Option<i32>) -> Self {
        Self {
            inner: CornerRoad::new(s, t, dz, height, id),
        }
    }
}

impl_xodr_xml_methods!(
    PyCornerRoad,
    CornerRoad,
    |inner: &CornerRoad| Ok(inner.to_element()),
    |left: &CornerRoad, right: &CornerRoad| left == right
);
impl_xodr_base_methods!(PyCornerRoad);

#[pyclass(name = "CurveLocal", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCurveLocal {
    pub(crate) inner: CurveLocal,
}

#[pymethods]
impl PyCurveLocal {
    #[new]
    #[pyo3(signature = (u, v, z, height, length, hdg, geometry, id=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 constructor mirrors the public Python signature"
    )]
    fn new(
        u: f64,
        v: f64,
        z: f64,
        height: f64,
        length: f64,
        hdg: f64,
        geometry: &Bound<'_, PyAny>,
        id: Option<i32>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: CurveLocal::new(
                u,
                v,
                z,
                height,
                length,
                hdg,
                curve_geometry_from_any(geometry)?,
                id,
            )
            .map_err(map_engine_error)?,
        })
    }
}

impl_xodr_xml_methods!(
    PyCurveLocal,
    CurveLocal,
    |inner: &CurveLocal| Ok(inner.to_element()),
    |left: &CurveLocal, right: &CurveLocal| left == right
);
impl_xodr_base_methods!(PyCurveLocal);

#[pyclass(name = "Outline", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyOutline {
    pub(crate) inner: Outline,
}

#[pymethods]
impl PyOutline {
    #[new]
    #[pyo3(signature = (closed=None, fill_type=None, lane_type=None, outer=None, id=None))]
    fn new(
        closed: Option<bool>,
        fill_type: Option<&Bound<'_, PyAny>>,
        lane_type: Option<&Bound<'_, PyAny>>,
        outer: Option<bool>,
        id: Option<i32>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Outline::new().with_attributes(
                closed,
                optional_enum(fill_type, fill_type_from_any)?,
                optional_enum(lane_type, lane_type_from_any)?,
                outer,
                id,
            ),
        })
    }

    fn add_corner(&mut self, corner: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner
            .add_corner(corner_from_any(corner)?)
            .map_err(map_engine_error)?;
        Ok(())
    }

    fn add_curve<'py>(
        slf: &Bound<'py, Self>,
        curve: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let curve = curve
            .extract::<PyRef<'_, PyCurveLocal>>()
            .map_err(|_| PyTypeError::new_err("curve is not of type CurveLocal"))?
            .inner
            .clone();
        slf.borrow_mut()
            .inner
            .add_curve(curve)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    fn add_marking<'py>(
        slf: &Bound<'py, Self>,
        marking: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let marking = marking
            .extract::<PyRef<'_, PyMarking>>()
            .map_err(|_| PyTypeError::new_err("marking is not of type Marking"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_marking(marking);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PyOutline,
    Outline,
    |inner: &Outline| Ok(inner.to_element()),
    |left: &Outline, right: &Outline| left == right
);
impl_xodr_base_methods!(PyOutline);

#[pyclass(name = "ParkingSpace", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyParkingSpace {
    pub(crate) inner: ParkingSpace,
}

#[pymethods]
impl PyParkingSpace {
    #[new]
    #[pyo3(signature = (access=None, restrictions=None))]
    fn new(access: Option<&Bound<'_, PyAny>>, restrictions: Option<String>) -> PyResult<Self> {
        Ok(Self {
            inner: ParkingSpace::new(optional_enum(access, access_from_any)?, restrictions),
        })
    }
}

impl_xodr_xml_methods!(
    PyParkingSpace,
    ParkingSpace,
    |inner: &ParkingSpace| Ok(inner.to_element()),
    |left: &ParkingSpace, right: &ParkingSpace| left == right
);
impl_xodr_base_methods!(PyParkingSpace);

#[pyclass(name = "Marking", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyMarking {
    pub(crate) inner: Marking,
}

#[pymethods]
impl PyMarking {
    #[new]
    #[pyo3(signature = (
        color,
        lineLength,
        side,
        spaceLength,
        startOffset,
        stopOffset,
        weight=None,
        width=None,
        zOffset=None
    ))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        color: &Bound<'_, PyAny>,
        #[expect(non_snake_case)] lineLength: f64,
        side: &Bound<'_, PyAny>,
        #[expect(non_snake_case)] spaceLength: f64,
        #[expect(non_snake_case)] startOffset: f64,
        #[expect(non_snake_case)] stopOffset: f64,
        weight: Option<&Bound<'_, PyAny>>,
        width: Option<f64>,
        #[expect(non_snake_case)] zOffset: Option<f64>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Marking::new(
                road_mark_color_from_any(color)?,
                lineLength,
                side_type_from_any(side)?,
                spaceLength,
                startOffset,
                stopOffset,
                optional_enum(weight, road_mark_weight_from_any)?,
                width,
                zOffset,
            ),
        })
    }

    #[pyo3(name = "add_cornerReference")]
    fn add_corner_reference(&mut self, #[expect(non_snake_case)] cornerReference: i32) {
        self.inner.add_corner_reference(cornerReference);
    }
}

impl_xodr_xml_methods!(
    PyMarking,
    Marking,
    |inner: &Marking| Ok(inner.to_element()),
    |left: &Marking, right: &Marking| left == right
);
impl_xodr_base_methods!(PyMarking);

#[pyclass(name = "VertexLocal", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyVertexLocal {
    pub(crate) inner: VertexLocal,
}

#[pymethods]
impl PyVertexLocal {
    #[new]
    #[pyo3(signature = (u=None, v=None, z=None, id=None, radius=None, intersection_point=None))]
    fn new(
        u: Option<f64>,
        v: Option<f64>,
        z: Option<f64>,
        id: Option<i32>,
        radius: Option<f64>,
        intersection_point: Option<bool>,
    ) -> Self {
        Self {
            inner: VertexLocal {
                u,
                v,
                z,
                id,
                radius,
                intersection_point,
            },
        }
    }
}

impl_xodr_xml_methods!(
    PyVertexLocal,
    VertexLocal,
    |inner: &VertexLocal| { Ok(SkeletonVertex::from(inner.clone()).to_element()) },
    |left: &VertexLocal, right: &VertexLocal| left == right
);

#[pyclass(name = "VertexRoad", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyVertexRoad {
    pub(crate) inner: VertexRoad,
}

#[pymethods]
impl PyVertexRoad {
    #[new]
    #[pyo3(signature = (s=None, t=None, dz=None, id=None, radius=None, intersection_point=None))]
    fn new(
        s: Option<f64>,
        t: Option<f64>,
        dz: Option<f64>,
        id: Option<i32>,
        radius: Option<f64>,
        intersection_point: Option<bool>,
    ) -> Self {
        Self {
            inner: VertexRoad {
                s,
                t,
                dz,
                id,
                radius,
                intersection_point,
            },
        }
    }
}

impl_xodr_xml_methods!(
    PyVertexRoad,
    VertexRoad,
    |inner: &VertexRoad| { Ok(SkeletonVertex::from(inner.clone()).to_element()) },
    |left: &VertexRoad, right: &VertexRoad| left == right
);

fn skeleton_vertex_to_py(py: Python<'_>, vertex: &SkeletonVertex) -> PyResult<Py<PyAny>> {
    let object = match vertex {
        SkeletonVertex::Local {
            u,
            v,
            z,
            id,
            radius,
            intersection,
        } => Py::new(
            py,
            PyVertexLocal {
                inner: VertexLocal {
                    u: *u,
                    v: *v,
                    z: *z,
                    id: *id,
                    radius: *radius,
                    intersection_point: *intersection,
                },
            },
        )?
        .into_any(),
        SkeletonVertex::Road {
            s,
            t,
            dz,
            id,
            radius,
            intersection,
        } => Py::new(
            py,
            PyVertexRoad {
                inner: VertexRoad {
                    s: *s,
                    t: *t,
                    dz: *dz,
                    id: *id,
                    radius: *radius,
                    intersection_point: *intersection,
                },
            },
        )?
        .into_any(),
    };
    Ok(object)
}

#[pyclass(name = "SkeletonPolyline", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySkeletonPolyline {
    pub(crate) inner: SkeletonPolyline,
}

#[pymethods]
impl PySkeletonPolyline {
    #[new]
    #[pyo3(signature = (id=None))]
    fn new(id: Option<i32>) -> Self {
        Self {
            inner: SkeletonPolyline::new(id),
        }
    }

    #[getter]
    fn vertices(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let vertices = self
            .inner
            .vertices()
            .iter()
            .map(|vertex| skeleton_vertex_to_py(py, vertex))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, vertices)?.into_any().unbind())
    }

    fn add_vertex<'py>(
        slf: &Bound<'py, Self>,
        vertex: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_vertex(skeleton_vertex_from_any(vertex)?)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PySkeletonPolyline,
    SkeletonPolyline,
    |inner: &SkeletonPolyline| inner.to_element(),
    |left: &SkeletonPolyline, right: &SkeletonPolyline| left == right
);
impl_xodr_base_methods!(PySkeletonPolyline);

#[pyclass(name = "Skeleton", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySkeleton {
    pub(crate) inner: Skeleton,
}

#[pymethods]
impl PySkeleton {
    #[new]
    fn new() -> Self {
        Self {
            inner: Skeleton::new(),
        }
    }

    fn add_polyline<'py>(
        slf: &Bound<'py, Self>,
        polyline: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let polyline = polyline
            .extract::<PyRef<'_, PySkeletonPolyline>>()
            .map_err(|_| PyTypeError::new_err("polyline is not of type SkeletonPolyline"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_polyline(polyline);
        Ok(slf.clone())
    }
}

impl_xodr_xml_methods!(
    PySkeleton,
    Skeleton,
    |inner: &Skeleton| inner.to_element(),
    |left: &Skeleton, right: &Skeleton| left == right
);
impl_xodr_base_methods!(PySkeleton);

pub(crate) fn signal_restriction_type_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<SignalRestrictionType> {
    if let Ok(value) = value.extract::<PyRef<'_, PySignalRestrictionType>>() {
        return Ok(value.inner);
    }
    let name = if let Ok(name) = value.getattr("name") {
        name.extract::<String>()?
    } else {
        value.extract::<String>()?
    };
    match name.as_str() {
        "prohibited" => Ok(SignalRestrictionType::Prohibited),
        "supplementaryAllows" => Ok(SignalRestrictionType::SupplementaryAllows),
        "supplementaryProhibits" => Ok(SignalRestrictionType::SupplementaryProhibits),
        _ => Err(PyTypeError::new_err(format!(
            "{name} is not a valid string input for Enumeration type SignalRestrictionType"
        ))),
    }
}

pub(crate) fn road_object_kind_from_any(value: &Bound<'_, PyAny>) -> PyResult<RoadObjectKind> {
    if let Ok(object) = value.extract::<PyRef<'_, PyRoadObject>>() {
        return Ok(RoadObjectKind::Object(object.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyObjectReference>>() {
        return Ok(RoadObjectKind::Reference(reference.inner.clone()));
    }
    if let Ok(tunnel) = value.extract::<PyRef<'_, PyTunnel>>() {
        return Ok(RoadObjectKind::Tunnel(tunnel.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "road_object is not of type Object or ObjectReference",
    ))
}

pub(crate) fn road_signal_kind_from_any(value: &Bound<'_, PyAny>) -> PyResult<RoadSignalKind> {
    if let Ok(signal) = value.extract::<PyRef<'_, PySignal>>() {
        return Ok(RoadSignalKind::Signal(signal.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PySignalReference>>() {
        return Ok(RoadSignalKind::Reference(reference.inner.clone()));
    }
    Err(PyTypeError::new_err("signal is not of type Signal"))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyValidity>()?;
    module.add_class::<PyDependency>()?;
    module.add_class::<PyReference>()?;
    module.add_class::<PySignalSemantics>()?;
    module.add_class::<PyStaticBoard>()?;
    module.add_class::<PySignal>()?;
    module.add_class::<PyObjectReference>()?;
    module.add_class::<PySignalReference>()?;
    module.add_class::<PyRoadObject>()?;
    module.add_class::<PyTunnel>()?;
    module.add_class::<PyCornerLocal>()?;
    module.add_class::<PyCornerRoad>()?;
    module.add_class::<PyCurveLocal>()?;
    module.add_class::<PyOutline>()?;
    module.add_class::<PyParkingSpace>()?;
    module.add_class::<PyMarking>()?;
    module.add_class::<PyVertexLocal>()?;
    module.add_class::<PyVertexRoad>()?;
    module.add_class::<PySkeletonPolyline>()?;
    module.add_class::<PySkeleton>()?;
    Ok(())
}
