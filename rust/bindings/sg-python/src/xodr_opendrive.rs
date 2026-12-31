use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use pyo3::basic::CompareOp;
use pyo3::exceptions::{PyKeyError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyInt, PyList, PyModule};
use sg_engine::xodr::{
    Crg, DefaultRegulations, Header, Junction, License, OpenDrive, Road, RoadObjectKind,
    RoadRegulation, RoadSide, RoadSignalKind, RoadTypeEntry, RoadsideObjectOptions,
    SignalRegulation, TrafficRule, XodrBase,
};

use crate::IdAlreadyExists;
use crate::impl_xodr_base_methods;
use crate::impl_xodr_xml_methods;
use crate::map_engine_error;
use crate::xodr_common::{attributes_to_py, write_xml_element, xml_element_to_py};
use crate::xodr_elevation::{PyElevationProfile, PyLateralProfile};
use crate::xodr_enums::{
    PyTrafficRule, contact_point_from_any, crg_mode_from_any, crg_purpose_from_any,
    direction_from_any, element_type_from_any, road_type_from_any, traffic_rule_from_any,
};
use crate::xodr_geometry::{PyAdjustablePlanview, PyPlanView};
use crate::xodr_junction_creator::{PyCommonJunctionCreator, PyDirectJunctionCreator};
use crate::xodr_lane::PyLanes;
use crate::xodr_links::{PyJunction, PyLink, PyLinks};
use crate::xodr_road_linkers::build_factories_from_roads;
use crate::xodr_signals_objects::{
    PyRoadObject, PySignal, PySignalReference, PyTunnel, road_object_kind_from_any,
    road_signal_kind_from_any,
};
use crate::xodr_utils::{PyDataQuality, PyUserData};

fn lock_mutex<T>(mutex: &Mutex<T>) -> PyResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|_| PyRuntimeError::new_err("OpenDRIVE object state is poisoned"))
}

fn py_error<T>(result: Result<T, sg_engine::Error>) -> PyResult<T> {
    result.map_err(map_engine_error)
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

fn emit_warnings(py: Python<'_>, warnings: &[String]) -> PyResult<()> {
    if warnings.is_empty() {
        return Ok(());
    }
    let warnings_module = py.import("warnings")?;
    for warning in warnings {
        warnings_module.call_method1("warn", (warning,))?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum RoadMapKind {
    LaneOffsetPred,
    LaneOffsetSuc,
    DirectPred,
    DirectSuc,
}

#[pyclass(name = "_RoadMap", module = "scenariogeneration.xodr.opendrive")]
pub(crate) struct PyRoadMap {
    road: Arc<Mutex<Road>>,
    kind: RoadMapKind,
}

impl PyRoadMap {
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        let inner = lock_mutex(&self.road)?;
        match self.kind {
            RoadMapKind::LaneOffsetPred => {
                for (key, value) in inner.lane_offsets_predecessor() {
                    dict.set_item(key, *value)?;
                }
            }
            RoadMapKind::LaneOffsetSuc => {
                for (key, value) in inner.lane_offsets_successor() {
                    dict.set_item(key, *value)?;
                }
            }
            RoadMapKind::DirectPred => {
                for (key, value) in inner.pred_direct_junctions() {
                    dict.set_item(*key, *value)?;
                }
            }
            RoadMapKind::DirectSuc => {
                for (key, value) in inner.succ_direct_junctions() {
                    dict.set_item(*key, *value)?;
                }
            }
        }
        Ok(dict)
    }

    fn key_string(&self, key: &Bound<'_, PyAny>) -> PyResult<String> {
        match self.kind {
            RoadMapKind::LaneOffsetPred | RoadMapKind::LaneOffsetSuc => {
                crate::xosc_parameters::python_string(key)
            }
            _ => key.extract::<i32>().map(|value| value.to_string()),
        }
    }
}

#[pymethods]
impl PyRoadMap {
    fn __len__(&self) -> PyResult<usize> {
        let inner = lock_mutex(&self.road)?;
        Ok(match self.kind {
            RoadMapKind::LaneOffsetPred => inner.lane_offsets_predecessor().len(),
            RoadMapKind::LaneOffsetSuc => inner.lane_offsets_successor().len(),
            RoadMapKind::DirectPred => inner.pred_direct_junctions().len(),
            RoadMapKind::DirectSuc => inner.succ_direct_junctions().len(),
        })
    }

    fn __getitem__(&self, key: &Bound<'_, PyAny>) -> PyResult<i32> {
        let key = self.key_string(key)?;
        let inner = lock_mutex(&self.road)?;
        let value = match self.kind {
            RoadMapKind::LaneOffsetPred => inner.lane_offsets_predecessor().get(&key).copied(),
            RoadMapKind::LaneOffsetSuc => inner.lane_offsets_successor().get(&key).copied(),
            RoadMapKind::DirectPred => key
                .parse::<i32>()
                .ok()
                .and_then(|key| inner.pred_direct_junction_offset(key)),
            RoadMapKind::DirectSuc => key
                .parse::<i32>()
                .ok()
                .and_then(|key| inner.succ_direct_junction_offset(key)),
        };
        value.ok_or_else(|| PyKeyError::new_err(key))
    }

    fn __setitem__(&self, key: &Bound<'_, PyAny>, value: i32) -> PyResult<()> {
        let key = self.key_string(key)?;
        let mut inner = lock_mutex(&self.road)?;
        match self.kind {
            RoadMapKind::LaneOffsetPred => {
                let road_id = key
                    .parse::<i32>()
                    .map_err(|_| PyTypeError::new_err("lane offset keys must be road ids"))?;
                inner.set_lane_offset_predecessor(road_id, value);
            }
            RoadMapKind::LaneOffsetSuc => {
                let road_id = key
                    .parse::<i32>()
                    .map_err(|_| PyTypeError::new_err("lane offset keys must be road ids"))?;
                inner.set_lane_offset_successor(road_id, value);
            }
            RoadMapKind::DirectPred => {
                inner.set_pred_direct_junction_offset(
                    key.parse::<i32>()
                        .map_err(|_| PyTypeError::new_err("direct junction keys must be ints"))?,
                    value,
                );
            }
            RoadMapKind::DirectSuc => {
                inner.set_succ_direct_junction_offset(
                    key.parse::<i32>()
                        .map_err(|_| PyTypeError::new_err("direct junction keys must be ints"))?,
                    value,
                );
            }
        }
        Ok(())
    }

    fn __delitem__(&self, key: &Bound<'_, PyAny>) -> PyResult<()> {
        let key = self.key_string(key)?;
        let mut inner = lock_mutex(&self.road)?;
        match self.kind {
            RoadMapKind::LaneOffsetPred => inner.remove_lane_offset_predecessor(&key),
            RoadMapKind::LaneOffsetSuc => inner.remove_lane_offset_successor(&key),
            RoadMapKind::DirectPred => inner.remove_pred_direct_junction(
                key.parse::<i32>().map_err(|_| PyKeyError::new_err(key))?,
            ),
            RoadMapKind::DirectSuc => inner.remove_succ_direct_junction(
                key.parse::<i32>().map_err(|_| PyKeyError::new_err(key))?,
            ),
        }
        Ok(())
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.to_dict(py)?.call_method0("__iter__")
    }

    fn keys<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        Ok(self.to_dict(py)?.call_method0("keys")?.unbind())
    }

    fn values<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        let dict = self.to_dict(py)?;
        let values = PyList::empty(py);
        for (_, value) in dict.iter() {
            values.append(value)?;
        }
        Ok(values.into_any().unbind())
    }

    fn items<'py>(&self, py: Python<'py>) -> PyResult<Py<PyAny>> {
        Ok(self.to_dict(py)?.call_method0("items")?.unbind())
    }

    #[pyo3(signature = (key, default=None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        key: &Bound<'_, PyAny>,
        default: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        match self.__getitem__(key) {
            Ok(value) => Ok(PyInt::new(py, value).into_any().unbind()),
            Err(_) => Ok(default
                .map(|value| value.clone().unbind())
                .unwrap_or_else(|| py.None())),
        }
    }

    fn __contains__(&self, key: &Bound<'_, PyAny>) -> bool {
        self.__getitem__(key).is_ok()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = other.py();
        self.to_dict(py)?
            .as_any()
            .rich_compare(other, CompareOp::Eq)?
            .is_truthy()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.to_dict(py)?.repr()?.extract()
    }
}

#[pyclass(name = "License", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyLicense {
    pub(crate) inner: License,
}

#[pymethods]
impl PyLicense {
    #[new]
    #[pyo3(signature = (name=None, resource=None, spdxid=None, text=None))]
    fn new(
        name: Option<String>,
        resource: Option<String>,
        spdxid: Option<String>,
        text: Option<String>,
    ) -> Self {
        Self {
            inner: License::new(name, resource, spdxid, text),
        }
    }
}

impl_xodr_xml_methods!(
    PyLicense,
    License,
    |inner: &License| Ok(inner.to_element()),
    |left: &License, right: &License| left == right
);
impl_xodr_base_methods!(PyLicense);

#[pyclass(name = "_Header", module = "scenariogeneration.xodr.opendrive")]
#[derive(Clone)]
pub(crate) struct PyHeader {
    pub(crate) inner: Header,
}

#[pymethods]
impl PyHeader {
    #[new]
    #[pyo3(signature = (name, revMajor, revMinor, geo_reference=None, license=None, default_regulations=None))]
    fn new(
        name: String,
        #[expect(non_snake_case)] revMajor: &str,
        #[expect(non_snake_case)] revMinor: &str,
        geo_reference: Option<String>,
        license: Option<&Bound<'_, PyAny>>,
        default_regulations: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let license = match license.filter(|value| !value.is_none()) {
            Some(value) => Some(
                value
                    .extract::<PyRef<'_, PyLicense>>()
                    .map_err(|_| PyTypeError::new_err("license is not of type License"))?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        let regulations = match default_regulations.filter(|value| !value.is_none()) {
            Some(value) => Some(
                value
                    .extract::<PyRef<'_, PyDefaultRegulations>>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "default_regulations is not of type DefaultRegulations",
                        )
                    })?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        let mut header = Header::new(name, revMajor, revMinor, geo_reference);
        if let Some(license) = license {
            header = header.with_license(license);
        }
        if let Some(regulations) = regulations {
            header = header.with_default_regulations(regulations);
        }
        Ok(Self { inner: header })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_py(py, &self.inner.attributes())
    }

    #[getter]
    fn license(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.license() {
            Some(value) => Ok(Py::new(
                py,
                PyLicense {
                    inner: value.clone(),
                },
            )?
            .into_any()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn default_regulations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.default_regulations() {
            Some(value) => Ok(Py::new(
                py,
                PyDefaultRegulations {
                    inner: value.clone(),
                },
            )?
            .into_any()),
            None => Ok(py.None()),
        }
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
    #[pyo3(name = "revMajor")]
    fn rev_major(&self) -> &str {
        self.inner.rev_major()
    }

    #[getter]
    #[pyo3(name = "revMinor")]
    fn rev_minor(&self) -> &str {
        self.inner.rev_minor()
    }

    #[getter]
    fn geo_reference(&self) -> Option<&str> {
        self.inner.geo_reference()
    }
}

#[pyclass(name = "Regulation", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyRegulation {
    pub(crate) inner: sg_engine::xodr::Regulation,
}

#[pymethods]
impl PyRegulation {
    #[new]
    fn new() -> Self {
        Self {
            inner: sg_engine::xodr::Regulation::new(),
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

impl_xodr_base_methods!(PyRegulation);

#[pyclass(name = "RoadRegulation", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyRoadRegulation {
    pub(crate) inner: RoadRegulation,
}

#[pymethods]
impl PyRoadRegulation {
    #[new]
    #[pyo3(signature = (road_type=None))]
    fn new(road_type: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            inner: RoadRegulation::new(optional_enum_from_any(road_type, road_type_from_any)?),
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }
}

impl_xodr_base_methods!(PyRoadRegulation);

#[pyclass(name = "SignalRegulation", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PySignalRegulation {
    pub(crate) inner: SignalRegulation,
}

#[pymethods]
impl PySignalRegulation {
    #[new]
    #[pyo3(signature = (signal_type=None, subtype=None))]
    fn new(signal_type: Option<String>, subtype: Option<String>) -> Self {
        Self {
            inner: SignalRegulation::new(signal_type, subtype),
        }
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }
}

impl_xodr_base_methods!(PySignalRegulation);

#[pyclass(name = "DefaultRegulations", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyDefaultRegulations {
    pub(crate) inner: DefaultRegulations,
}

#[pymethods]
impl PyDefaultRegulations {
    #[new]
    fn new() -> Self {
        Self {
            inner: DefaultRegulations::new(),
        }
    }

    fn add_road_regulation<'py>(
        slf: &Bound<'py, Self>,
        regulation: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let regulation = regulation
            .extract::<PyRef<'_, PyRoadRegulation>>()
            .map_err(|_| PyTypeError::new_err("regulation is not of type RoadRegulation"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_road_regulation(regulation);
        Ok(slf.clone())
    }

    fn add_signal_regulation<'py>(
        slf: &Bound<'py, Self>,
        regulation: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let regulation = regulation
            .extract::<PyRef<'_, PySignalRegulation>>()
            .map_err(|_| PyTypeError::new_err("regulation is not of type SignalRegulation"))?
            .inner
            .clone();
        slf.borrow_mut().inner.add_signal_regulation(regulation);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "CRG", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyCrg {
    pub(crate) inner: Crg,
}

#[pymethods]
impl PyCrg {
    #[new]
    #[pyo3(signature = (file, s_start, s_end, orientation, mode, purpose=None, s_offset=None, t_offset=None, x_offset=None, y_offset=None, z_offset=None, z_scale=None, h_offset=None))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        file: String,
        s_start: &Bound<'_, PyAny>,
        s_end: &Bound<'_, PyAny>,
        orientation: &Bound<'_, PyAny>,
        mode: &Bound<'_, PyAny>,
        purpose: Option<&Bound<'_, PyAny>>,
        s_offset: Option<&Bound<'_, PyAny>>,
        t_offset: Option<&Bound<'_, PyAny>>,
        x_offset: Option<&Bound<'_, PyAny>>,
        y_offset: Option<&Bound<'_, PyAny>>,
        z_offset: Option<&Bound<'_, PyAny>>,
        z_scale: Option<&Bound<'_, PyAny>>,
        h_offset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let numeric = |value: &Bound<'_, PyAny>| -> PyResult<(f64, String)> {
            Ok((
                value.extract::<f64>()?,
                crate::xosc_parameters::python_string(value)?,
            ))
        };
        let (s_start_value, s_start_text) = numeric(s_start)?;
        let (s_end_value, s_end_text) = numeric(s_end)?;
        let optional = |value: Option<&Bound<'_, PyAny>>| -> PyResult<Option<(f64, String)>> {
            match value.filter(|value| !value.is_none()) {
                Some(value) => numeric(value).map(Some),
                None => Ok(None),
            }
        };
        let s_offset = optional(s_offset)?;
        let t_offset = optional(t_offset)?;
        let x_offset = optional(x_offset)?;
        let y_offset = optional(y_offset)?;
        let z_offset = optional(z_offset)?;
        let z_scale = optional(z_scale)?;
        let h_offset = optional(h_offset)?;
        let mut inner = py_error(Crg::new(
            file,
            s_start_value,
            s_end_value,
            direction_from_any(orientation)?,
            crg_mode_from_any(mode)?,
            optional_enum_from_any(purpose, crg_purpose_from_any)?,
            s_offset.as_ref().map(|(value, _)| *value),
            t_offset.as_ref().map(|(value, _)| *value),
            x_offset.as_ref().map(|(value, _)| *value),
            y_offset.as_ref().map(|(value, _)| *value),
            z_offset.as_ref().map(|(value, _)| *value),
            z_scale.as_ref().map(|(value, _)| *value),
            h_offset.as_ref().map(|(value, _)| *value),
        ))?;
        for (name, value) in [
            ("sStart", Some(s_start_text)),
            ("sEnd", Some(s_end_text)),
            ("sOffset", s_offset.map(|(_, text)| text)),
            ("tOffset", t_offset.map(|(_, text)| text)),
            ("xOffset", x_offset.map(|(_, text)| text)),
            ("yOffset", y_offset.map(|(_, text)| text)),
            ("zOffset", z_offset.map(|(_, text)| text)),
            ("zScale", z_scale.map(|(_, text)| text)),
            ("hOffset", h_offset.map(|(_, text)| text)),
        ] {
            if let Some(value) = value {
                inner = inner.with_attribute_text(name, value);
            }
        }
        Ok(Self { inner })
    }
}

impl_xodr_xml_methods!(
    PyCrg,
    Crg,
    |inner: &Crg| Ok(inner.to_element()),
    |left: &Crg, right: &Crg| left == right
);
impl_xodr_base_methods!(PyCrg);

#[pyclass(name = "_Type", module = "scenariogeneration.xodr.opendrive")]
#[derive(Clone)]
pub(crate) struct PyRoadTypeEntry {
    pub(crate) inner: RoadTypeEntry,
}

fn road_type_entry_from_args(
    road_type: &Bound<'_, PyAny>,
    s: f64,
    country: Option<String>,
    speed: Option<&Bound<'_, PyAny>>,
    speed_unit: &str,
) -> PyResult<RoadTypeEntry> {
    let mut entry = RoadTypeEntry::new(road_type_from_any(road_type)?, s, country);
    if let Some(speed) = speed.filter(|value| !value.is_none()) {
        if let Ok(value) = speed.extract::<f64>() {
            entry = py_error(entry.with_speed(value, speed_unit))?;
        } else if let Ok(value) = speed.extract::<String>() {
            entry = py_error(entry.with_speed_text(value, speed_unit))?;
        } else {
            return Err(PyTypeError::new_err(
                "speed must be numerical, 'no limit', or 'undefined'",
            ));
        }
    } else if speed_unit != "m/s" {
        return Err(PyValueError::new_err(format!(
            "speed_unit can only be m/s, mph, or km/h, not: {speed_unit}"
        )));
    }
    Ok(entry)
}

#[pymethods]
impl PyRoadTypeEntry {
    #[new]
    #[pyo3(signature = (road_type, s=0.0, country=None, speed=None, speed_unit="m/s"))]
    fn new(
        road_type: &Bound<'_, PyAny>,
        s: f64,
        country: Option<String>,
        speed: Option<&Bound<'_, PyAny>>,
        speed_unit: &str,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: road_type_entry_from_args(road_type, s, country, speed, speed_unit)?,
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_py(py, &self.inner.attributes())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

impl_xodr_base_methods!(PyRoadTypeEntry);

#[pyclass(name = "Road", module = "scenariogeneration.xodr")]
pub(crate) struct PyRoad {
    pub(crate) inner: Arc<Mutex<Road>>,
    revision: Arc<AtomicU64>,
    live_objects: Vec<(usize, Py<PyAny>)>,
    live_signals: Vec<(usize, Py<PyAny>)>,
}

impl PyRoad {
    pub(crate) fn from_inner(inner: Road) -> Self {
        Self::from_inner_with_length_text(inner, None)
    }

    pub(crate) fn from_inner_with_length_text(
        mut inner: Road,
        length_text: Option<String>,
    ) -> Self {
        inner.set_length_text(length_text);
        Self {
            inner: Arc::new(Mutex::new(inner)),
            revision: Arc::new(AtomicU64::new(0)),
            live_objects: Vec::new(),
            live_signals: Vec::new(),
        }
    }

    pub(crate) fn snapshot(&self, py: Python<'_>) -> PyResult<Road> {
        self.sync_live(py)?;
        Ok(lock_mutex(&self.inner)?.clone())
    }

    fn sync_live(&self, py: Python<'_>) -> PyResult<()> {
        let mut road = lock_mutex(&self.inner)?;
        let mut changed = false;
        for (index, value) in &self.live_objects {
            let kind = road_object_kind_from_any(value.bind(py))?;
            let slot = road.objects_mut().get_mut(*index).ok_or_else(|| {
                PyRuntimeError::new_err("OpenDRIVE road object backing index is no longer valid")
            })?;
            if *slot != kind {
                *slot = kind;
                changed = true;
            }
        }
        for (index, value) in &self.live_signals {
            let kind = road_signal_kind_from_any(value.bind(py))?;
            let slot = road.signals_mut().get_mut(*index).ok_or_else(|| {
                PyRuntimeError::new_err("OpenDRIVE road signal backing index is no longer valid")
            })?;
            if *slot != kind {
                *slot = kind;
                changed = true;
            }
        }
        if changed {
            self.revision.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }

    fn with_mut<R>(&self, operation: impl FnOnce(&mut Road) -> PyResult<R>) -> PyResult<R> {
        let mut guard = lock_mutex(&self.inner)?;
        let result = operation(&mut guard);
        self.revision.fetch_add(1, Ordering::Relaxed);
        result
    }

    fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }
}

#[pymethods]
impl PyRoad {
    #[new]
    #[pyo3(signature = (road_id, planview, lanes, road_type=-1, name=None, rule=None))]
    fn new(
        road_id: i32,
        planview: &Bound<'_, PyAny>,
        lanes: &Bound<'_, PyAny>,
        road_type: i32,
        name: Option<String>,
        rule: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let lanes = lanes
            .extract::<PyRef<'_, PyLanes>>()
            .map_err(|_| PyTypeError::new_err("lanes input is not of type Lanes"))?
            .snapshot()?;
        let rule = match rule.filter(|value| !value.is_none()) {
            Some(value) => traffic_rule_from_any(value)?,
            None => TrafficRule::Rht,
        };
        let inner = if let Ok(planview) = planview.extract::<PyRef<'_, PyPlanView>>() {
            Road::new(road_id, planview.snapshot()?, lanes, road_type, name, rule)
        } else if let Ok(planview) = planview.extract::<PyRef<'_, PyAdjustablePlanview>>() {
            Road::with_adjustable_planview(
                road_id,
                planview.inner.clone(),
                lanes,
                road_type,
                name,
                rule,
            )
        } else {
            return Err(PyTypeError::new_err(
                "planview input is not of type PlanView or AdjustablePlanview",
            ));
        };
        Ok(Self::from_inner(inner))
    }

    #[getter]
    fn id(&self) -> PyResult<i32> {
        Ok(lock_mutex(&self.inner)?.id())
    }

    #[getter]
    fn planview(&self) -> PyPlanView {
        PyPlanView::from_road(self.inner.clone())
    }

    #[getter]
    fn lanes(&self) -> PyLanes {
        PyLanes::from_road(self.inner.clone())
    }

    #[getter]
    fn elevationprofile(&self) -> PyElevationProfile {
        PyElevationProfile::from_road(self.inner.clone())
    }

    #[getter]
    fn lateralprofile(&self) -> PyLateralProfile {
        PyLateralProfile::from_road(self.inner.clone())
    }

    #[getter]
    fn links(&self) -> PyLinks {
        PyLinks::from_road(self.inner.clone())
    }

    #[getter]
    fn rule(&self) -> PyResult<PyTrafficRule> {
        Ok(PyTrafficRule::from(lock_mutex(&self.inner)?.rule()))
    }

    #[getter]
    fn road_type(&self) -> PyResult<i32> {
        Ok(lock_mutex(&self.inner)?.road_type())
    }

    #[getter]
    fn name(&self) -> PyResult<Option<String>> {
        Ok(lock_mutex(&self.inner)?.name().map(str::to_owned))
    }

    #[getter]
    fn successor(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match lock_mutex(&self.inner)?.successor().cloned() {
            Some(inner) => Ok(Py::new(py, PyLink { inner })?.into_any()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn predecessor(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match lock_mutex(&self.inner)?.predecessor().cloned() {
            Some(inner) => Ok(Py::new(py, PyLink { inner })?.into_any()),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn lane_offset_pred(&self) -> PyRoadMap {
        PyRoadMap {
            road: self.inner.clone(),
            kind: RoadMapKind::LaneOffsetPred,
        }
    }

    #[getter]
    fn lane_offset_suc(&self) -> PyRoadMap {
        PyRoadMap {
            road: self.inner.clone(),
            kind: RoadMapKind::LaneOffsetSuc,
        }
    }

    #[getter]
    fn pred_direct_junction(&self) -> PyRoadMap {
        PyRoadMap {
            road: self.inner.clone(),
            kind: RoadMapKind::DirectPred,
        }
    }

    #[getter]
    fn succ_direct_junction(&self) -> PyRoadMap {
        PyRoadMap {
            road: self.inner.clone(),
            kind: RoadMapKind::DirectSuc,
        }
    }

    #[pyo3(signature = (element_type, element_id, contact_point=None, lane_offset=0))]
    fn add_successor(
        &self,
        element_type: &Bound<'_, PyAny>,
        element_id: &Bound<'_, PyAny>,
        contact_point: Option<&Bound<'_, PyAny>>,
        lane_offset: i32,
    ) -> PyResult<()> {
        let element_type = element_type_from_any(element_type)?;
        let element_id = element_id.str()?.extract::<String>()?;
        let contact_point = optional_enum_from_any(contact_point, contact_point_from_any)?;
        self.with_mut(|road| {
            py_error(road.add_successor(element_type, element_id, contact_point, lane_offset))
                .map(|_| ())
        })
    }

    #[pyo3(signature = (element_type, element_id, contact_point=None, lane_offset=0))]
    fn add_predecessor(
        &self,
        element_type: &Bound<'_, PyAny>,
        element_id: &Bound<'_, PyAny>,
        contact_point: Option<&Bound<'_, PyAny>>,
        lane_offset: i32,
    ) -> PyResult<()> {
        let element_type = element_type_from_any(element_type)?;
        let element_id = element_id.str()?.extract::<String>()?;
        let contact_point = optional_enum_from_any(contact_point, contact_point_from_any)?;
        self.with_mut(|road| {
            py_error(road.add_predecessor(element_type, element_id, contact_point, lane_offset))
                .map(|_| ())
        })
    }

    fn add_neighbor(
        &self,
        element_type: &Bound<'_, PyAny>,
        element_id: &Bound<'_, PyAny>,
        direction: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let element_type = element_type_from_any(element_type)?;
        let element_id = element_id.str()?.extract::<String>()?;
        let direction = direction_from_any(direction)?;
        self.with_mut(|road| {
            py_error(road.add_neighbor(element_type, element_id, direction)).map(|_| ())
        })
    }

    fn add_elevation(&self, s: f64, a: f64, b: f64, c: f64, d: f64) -> PyResult<()> {
        self.with_mut(|road| {
            road.add_elevation(s, a, b, c, d);
            Ok(())
        })
    }

    fn add_superelevation(&self, s: f64, a: f64, b: f64, c: f64, d: f64) -> PyResult<()> {
        self.with_mut(|road| py_error(road.add_superelevation(s, a, b, c, d)).map(|_| ()))
    }

    fn add_shape(&self, s: f64, t: f64, a: f64, b: f64, c: f64, d: f64) -> PyResult<()> {
        self.with_mut(|road| py_error(road.add_shape(s, t, a, b, c, d)).map(|_| ()))
    }

    fn add_crg(&self, crg: &Bound<'_, PyAny>) -> PyResult<()> {
        let crg = crg
            .extract::<PyRef<'_, PyCrg>>()
            .map_err(|_| PyTypeError::new_err("crg is not of type CRG"))?
            .inner
            .clone();
        self.with_mut(|road| {
            road.add_crg(crg);
            Ok(())
        })
    }

    fn add_temporary_lanes(&self, lanes: &Bound<'_, PyAny>) -> PyResult<()> {
        let lanes = lanes
            .extract::<PyRef<'_, PyLanes>>()
            .map_err(|_| PyTypeError::new_err("lanes is not of type Lanes"))?
            .snapshot()?;
        self.with_mut(|road| py_error(road.add_temporary_lanes(lanes)).map(|_| ()))
    }

    fn add_object<'py>(
        slf: &Bound<'py, Self>,
        road_object: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let items: Vec<Bound<'_, PyAny>> = if let Ok(list) = road_object.cast::<PyList>() {
            list.iter().collect()
        } else {
            vec![road_object.clone()]
        };
        let kinds = items
            .iter()
            .map(road_object_kind_from_any)
            .collect::<PyResult<Vec<_>>>()?;
        let py = slf.py();
        let mut pyroad = slf.borrow_mut();
        pyroad.sync_live(py)?;
        for (item, kind) in items.iter().zip(kinds) {
            let assigned_id = {
                let mut road = lock_mutex(&pyroad.inner)?;
                road.add_object(kind.clone());
                match road.objects().last() {
                    Some(RoadObjectKind::Object(object)) => object.id().map(str::to_owned),
                    _ => None,
                }
            };
            if let Some(id) = assigned_id
                && let Ok(mut object) = item.extract::<PyRefMut<'_, PyRoadObject>>()
            {
                object.inner.set_id(Some(id));
            }
            let index = lock_mutex(&pyroad.inner)?.objects().len() - 1;
            pyroad.live_objects.push((index, item.clone().unbind()));
        }
        Ok(slf.clone())
    }

    fn add_tunnel<'py>(
        slf: &Bound<'py, Self>,
        tunnel: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let items: Vec<Bound<'_, PyAny>> = if let Ok(list) = tunnel.cast::<PyList>() {
            list.iter().collect()
        } else {
            vec![tunnel.clone()]
        };
        for item in &items {
            item.extract::<PyRef<'_, PyTunnel>>()
                .map_err(|_| PyTypeError::new_err("tunnel is not of type Tunnel"))?;
        }
        let py = slf.py();
        let mut pyroad = slf.borrow_mut();
        pyroad.sync_live(py)?;
        for item in &items {
            let tunnel = item
                .extract::<PyRef<'_, PyTunnel>>()
                .map_err(|_| PyTypeError::new_err("tunnel is not of type Tunnel"))?
                .inner
                .clone();
            let index = {
                let mut road = lock_mutex(&pyroad.inner)?;
                road.add_tunnel(tunnel);
                road.objects().len() - 1
            };
            pyroad.live_objects.push((index, item.clone().unbind()));
        }
        Ok(slf.clone())
    }

    #[pyo3(signature = (
        road_object_prototype,
        repeatDistance,
        sOffset=0.0,
        tOffset=0.0,
        side=None,
        widthStart=None,
        widthEnd=None,
        lengthStart=None,
        lengthEnd=None,
        radiusStart=None,
        radiusEnd=None
    ))]
    #[expect(clippy::too_many_arguments)]
    fn add_object_roadside<'py>(
        slf: &Bound<'py, Self>,
        road_object_prototype: &Bound<'_, PyAny>,
        #[expect(non_snake_case)] repeatDistance: f64,
        #[expect(non_snake_case)] sOffset: f64,
        #[expect(non_snake_case)] tOffset: f64,
        side: Option<&Bound<'_, PyAny>>,
        #[expect(non_snake_case)] widthStart: Option<f64>,
        #[expect(non_snake_case)] widthEnd: Option<f64>,
        #[expect(non_snake_case)] lengthStart: Option<f64>,
        #[expect(non_snake_case)] lengthEnd: Option<f64>,
        #[expect(non_snake_case)] radiusStart: Option<f64>,
        #[expect(non_snake_case)] radiusEnd: Option<f64>,
    ) -> PyResult<Bound<'py, Self>> {
        let prototype = road_object_prototype
            .extract::<PyRef<'_, PyRoadObject>>()
            .map_err(|_| PyTypeError::new_err("road_object_prototype is not of type Object"))?
            .inner
            .clone();
        let side = optional_enum_from_any(side, crate::xodr_enums::road_side_from_any)?
            .unwrap_or(RoadSide::Both);
        let mut options = RoadsideObjectOptions::new(repeatDistance);
        options.s_offset = sOffset;
        options.t_offset = tOffset;
        options.side = side;
        options.width_start = widthStart;
        options.width_end = widthEnd;
        options.length_start = lengthStart;
        options.length_end = lengthEnd;
        options.radius_start = radiusStart;
        options.radius_end = radiusEnd;
        let py = slf.py();
        let pyroad = slf.borrow();
        pyroad.sync_live(py)?;
        let mut road = lock_mutex(&pyroad.inner)?;
        py_error(road.add_object_roadside_with_options(prototype, options))?;
        Ok(slf.clone())
    }

    fn add_signal<'py>(
        slf: &Bound<'py, Self>,
        signal: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let (items, is_list): (Vec<Bound<'_, PyAny>>, bool) =
            if let Ok(list) = signal.cast::<PyList>() {
                (list.iter().collect(), true)
            } else {
                (vec![signal.clone()], false)
            };
        let kinds = items
            .iter()
            .map(|item| {
                road_signal_kind_from_any(item).map_err(|error| {
                    if is_list {
                        PyTypeError::new_err("signal contains elements that are not of type Signal")
                    } else {
                        error
                    }
                })
            })
            .collect::<PyResult<Vec<_>>>()?;
        let py = slf.py();
        let mut pyroad = slf.borrow_mut();
        pyroad.sync_live(py)?;
        for (item, kind) in items.iter().zip(kinds) {
            let assigned_id = {
                let mut road = lock_mutex(&pyroad.inner)?;
                road.add_signal(kind.clone());
                match road.signals().last() {
                    Some(RoadSignalKind::Signal(signal)) => signal.id().map(str::to_owned),
                    Some(RoadSignalKind::Reference(reference)) => reference.id().map(str::to_owned),
                    None => None,
                }
            };
            if let Some(id) = assigned_id {
                if let Ok(mut signal) = item.extract::<PyRefMut<'_, PySignal>>() {
                    signal.inner.set_id(Some(id));
                } else if let Ok(mut reference) = item.extract::<PyRefMut<'_, PySignalReference>>()
                {
                    reference.inner.set_id(Some(id));
                }
            }
            let index = lock_mutex(&pyroad.inner)?.signals().len() - 1;
            pyroad.live_signals.push((index, item.clone().unbind()));
        }
        Ok(slf.clone())
    }

    #[pyo3(signature = (road_type, s=0.0, country=None, speed=None, speed_unit="m/s"))]
    fn add_type(
        &self,
        road_type: &Bound<'_, PyAny>,
        s: f64,
        country: Option<String>,
        speed: Option<&Bound<'_, PyAny>>,
        speed_unit: &str,
    ) -> PyResult<()> {
        let entry = road_type_entry_from_args(road_type, s, country, speed, speed_unit)?;
        self.with_mut(|road| {
            road.add_type(entry);
            Ok(())
        })
    }

    #[pyo3(signature = (domain="planview"))]
    fn is_adjusted(&self, domain: &str) -> PyResult<bool> {
        py_error(lock_mutex(&self.inner)?.is_adjusted(domain))
    }

    fn get_end_point(&self) -> PyResult<(f64, f64, f64)> {
        Ok(lock_mutex(&self.inner)?.get_end_point())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = py_error(self.snapshot(py)?.to_element())?;
        xml_element_to_py(py, &element)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self.snapshot(py)?.attributes();
        attributes_to_py(py, &attributes)
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(
        &self,
        py: Python<'_>,
        filename: &Bound<'_, PyAny>,
        prettyprint: bool,
    ) -> PyResult<()> {
        let filename = crate::xodr_common::path_from_any(filename)?;
        let element = py_error(self.snapshot(py)?.to_element())?;
        write_xml_element(&element, &filename, prettyprint)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.snapshot(other.py())
            .ok()
            .zip(other.snapshot(other.py()).ok())
            .map(|(left, right)| left == right)
            .unwrap_or(false)
    }

    fn add_userdata(&self, userdata: &Bound<'_, PyAny>) -> PyResult<()> {
        let userdata = userdata
            .extract::<PyRef<'_, PyUserData>>()
            .map_err(|_| PyTypeError::new_err("userdata is not of type UserData."))?;
        self.with_mut(|road| {
            road.base_mut().add_userdata(userdata.inner.clone());
            Ok(())
        })
    }

    fn add_dataquality(&self, dataquality: &Bound<'_, PyAny>) -> PyResult<()> {
        let dataquality = dataquality
            .extract::<PyRef<'_, PyDataQuality>>()
            .map_err(|_| PyTypeError::new_err("dataquality is not of type DataQuality."))?;
        self.with_mut(|road| {
            road.base_mut().add_dataquality(dataquality.inner.clone());
            Ok(())
        })
    }
}

#[pyclass(name = "OpenDrive", module = "scenariogeneration.xodr")]
pub(crate) struct PyOpenDrive {
    name: String,
    header: Header,
    roads: Py<PyDict>,
    junctions: Vec<Junction>,
    base: XodrBase,
    warnings: Vec<String>,
    adjuster_factories: Option<Py<PyList>>,
    state_revision: u64,
    snapshot_cache: Mutex<Option<CachedOpenDrive>>,
}

#[derive(Debug)]
struct CachedOpenDrive {
    state_revision: u64,
    roads: Vec<(usize, u64)>,
    core: OpenDrive,
}

impl PyOpenDrive {
    fn mark_structure_changed(&mut self) {
        self.state_revision = self.state_revision.wrapping_add(1);
        self.adjuster_factories = None;
    }

    fn push_junction(&mut self, junction: Junction) -> PyResult<()> {
        if self
            .junctions
            .iter()
            .any(|existing| existing.id() == junction.id())
        {
            return Err(IdAlreadyExists::new_err(format!(
                "Junction with id {} has already been added. ",
                junction.id()
            )));
        }
        self.junctions.push(junction);
        Ok(())
    }

    fn road_fingerprint(&self, py: Python<'_>) -> PyResult<Vec<(usize, u64)>> {
        let mut fingerprint = Vec::new();
        for (_, value) in self.roads.bind(py).iter() {
            let road = value
                .extract::<PyRef<'_, PyRoad>>()
                .map_err(|_| PyTypeError::new_err("roads values must be Road instances"))?;
            fingerprint.push((value.as_ptr() as usize, road.revision()));
        }
        Ok(fingerprint)
    }

    fn build_snapshot(&self, py: Python<'_>) -> PyResult<(Vec<(usize, u64)>, OpenDrive)> {
        let mut core = OpenDrive::new(
            self.name.clone(),
            self.header.rev_major().to_owned(),
            self.header.rev_minor().to_owned(),
            self.header.geo_reference().map(str::to_owned),
        );
        *core.header_mut() = self.header.clone();
        *core.base_mut() = self.base.clone();
        let mut fingerprint = Vec::new();
        for (_, value) in self.roads.bind(py).iter() {
            let road = value
                .extract::<PyRef<'_, PyRoad>>()
                .map_err(|_| PyTypeError::new_err("roads values must be Road instances"))?;
            let road_snapshot = road.snapshot(py)?;
            fingerprint.push((value.as_ptr() as usize, road.revision()));
            py_error(core.add_road(road_snapshot))?;
        }
        for junction in &self.junctions {
            py_error(core.add_junction(junction.clone()))?;
        }
        Ok((fingerprint, core))
    }

    fn snapshot(&self, py: Python<'_>) -> PyResult<OpenDrive> {
        Ok(self.build_snapshot(py)?.1)
    }

    fn with_cached_snapshot<R>(
        &self,
        py: Python<'_>,
        operation: impl FnOnce(&OpenDrive) -> PyResult<R>,
    ) -> PyResult<R> {
        let fingerprint = self.road_fingerprint(py)?;
        let mut cache = lock_mutex(&self.snapshot_cache)?;
        let current = cache.as_ref().is_some_and(|cached| {
            cached.state_revision == self.state_revision && cached.roads == fingerprint
        });
        if !current {
            let (roads, core) = self.build_snapshot(py)?;
            *cache = Some(CachedOpenDrive {
                state_revision: self.state_revision,
                roads,
                core,
            });
        }
        let Some(cached) = cache.as_ref() else {
            return Err(PyRuntimeError::new_err(
                "OpenDRIVE snapshot cache was not populated",
            ));
        };
        operation(&cached.core)
    }

    fn sync_roads(&self, py: Python<'_>, core: &OpenDrive) -> PyResult<()> {
        for (_, value) in self.roads.bind(py).iter() {
            let road = value
                .extract::<PyRef<'_, PyRoad>>()
                .map_err(|_| PyTypeError::new_err("roads values must be Road instances"))?;
            let id = lock_mutex(&road.inner)?.id();
            if let Some(updated) = core.road(id) {
                *lock_mutex(&road.inner)? = updated.clone();
                road.revision.fetch_add(1, Ordering::Relaxed);
            }
        }
        Ok(())
    }
}

#[pymethods]
impl PyOpenDrive {
    #[new]
    #[pyo3(signature = (name, revMajor="1", revMinor="9", geo_reference=None))]
    fn new(
        py: Python<'_>,
        name: String,
        #[expect(non_snake_case)] revMajor: &str,
        #[expect(non_snake_case)] revMinor: &str,
        geo_reference: Option<String>,
    ) -> Self {
        let header = Header::new(
            name.clone(),
            revMajor.to_owned(),
            revMinor.to_owned(),
            geo_reference,
        );
        Self {
            name,
            header,
            roads: PyDict::new(py).unbind(),
            junctions: Vec::new(),
            base: XodrBase::new(),
            warnings: Vec::new(),
            adjuster_factories: None,
            state_revision: 0,
            snapshot_cache: Mutex::new(None),
        }
    }

    #[getter]
    fn name(&self) -> &str {
        &self.name
    }

    #[getter]
    fn roads(&self, py: Python<'_>) -> Py<PyDict> {
        self.roads.clone_ref(py)
    }

    #[setter]
    fn set_roads(&mut self, value: &Bound<'_, PyDict>) {
        self.roads = value.clone().unbind();
        self.mark_structure_changed();
    }

    #[getter]
    fn junctions(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self
            .junctions
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyJunction { inner }))
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyList::new(py, values)?.into_any().unbind())
    }

    fn add_road<'py>(
        slf: &Bound<'py, Self>,
        road: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let road_ref = road
            .extract::<PyRef<'_, PyRoad>>()
            .map_err(|_| PyTypeError::new_err("input road is not of type Road"))?;
        let id = lock_mutex(&road_ref.inner)?.id();
        let dict = slf.borrow().roads.clone_ref(slf.py());
        let key = id.to_string();
        if dict.bind(slf.py()).contains(&key)? {
            return Err(IdAlreadyExists::new_err(format!(
                "Road id {id} has already been added. "
            )));
        }
        dict.bind(slf.py()).set_item(key, road.clone())?;
        slf.borrow_mut().mark_structure_changed();
        Ok(slf.clone())
    }

    fn add_junction<'py>(
        slf: &Bound<'py, Self>,
        junction: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let junction = junction
            .extract::<PyRef<'_, PyJunction>>()
            .map_err(|_| PyTypeError::new_err("junction is not of type Junction"))?
            .inner
            .clone();
        let mut this = slf.borrow_mut();
        this.push_junction(junction)?;
        this.mark_structure_changed();
        Ok(slf.clone())
    }

    fn add_junction_creator<'py>(
        slf: &Bound<'py, Self>,
        creator: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        if let Ok(creator) = creator.extract::<PyRef<'_, PyDirectJunctionCreator>>() {
            let mut this = slf.borrow_mut();
            this.push_junction(creator.inner.junction().clone())?;
            this.mark_structure_changed();
            return Ok(slf.clone());
        }
        if let Ok(mut creator) = creator.extract::<PyRefMut<'_, PyCommonJunctionCreator>>() {
            let connecting = creator.connecting_handles(slf.py())?;
            let junction = creator.inner.junction().clone();
            let dict = slf.borrow().roads.clone_ref(slf.py());
            for pyroad in connecting {
                let key = lock_mutex(&pyroad.bind(slf.py()).borrow().inner)?
                    .id()
                    .to_string();
                if dict.bind(slf.py()).contains(&key)? {
                    return Err(IdAlreadyExists::new_err(format!(
                        "Road id {} has already been added. ",
                        key
                    )));
                }
                dict.bind(slf.py()).set_item(key, pyroad)?;
            }
            slf.borrow_mut().push_junction(junction)?;
            slf.borrow_mut().mark_structure_changed();
            return Ok(slf.clone());
        }
        Err(PyTypeError::new_err(
            "junction_creator must be CommonJunctionCreator or DirectJunctionCreator",
        ))
    }

    fn adjust_roads_and_lanes(&mut self, py: Python<'_>) -> PyResult<()> {
        let mut core = self.snapshot(py)?;
        py_error(core.adjust_roads_and_lanes())?;
        self.sync_roads(py, &core)?;
        self.warnings = core.warnings().to_vec();
        emit_warnings(py, &self.warnings)?;
        Ok(())
    }

    fn adjust_elevations(&mut self, py: Python<'_>) -> PyResult<()> {
        let mut core = self.snapshot(py)?;
        py_error(core.adjust_elevations())?;
        self.sync_roads(py, &core)?;
        self.warnings = core.warnings().to_vec();
        emit_warnings(py, &self.warnings)?;
        Ok(())
    }

    fn adjust_roadmarks(&mut self, py: Python<'_>) -> PyResult<()> {
        let mut core = self.snapshot(py)?;
        py_error(core.adjust_roadmarks())?;
        self.sync_roads(py, &core)?;
        self.warnings = core.warnings().to_vec();
        emit_warnings(py, &self.warnings)
    }

    fn adjust_startpoints(&mut self, py: Python<'_>) -> PyResult<()> {
        let mut core = self.snapshot(py)?;
        py_error(core.adjust_startpoints())?;
        self.sync_roads(py, &core)?;
        self.warnings = core.warnings().to_vec();
        emit_warnings(py, &self.warnings)
    }

    fn _get_adjuster_factories(&mut self, py: Python<'_>) -> PyResult<Py<PyList>> {
        if let Some(factories) = &self.adjuster_factories {
            return Ok(factories.clone_ref(py));
        }
        let factories = build_factories_from_roads(py, self.roads.bind(py))?;
        self.adjuster_factories = Some(factories.clone_ref(py));
        Ok(factories)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let element = self.with_cached_snapshot(py, |core| py_error(core.to_element()))?;
        xml_element_to_py(py, &element)
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(
        &self,
        py: Python<'_>,
        filename: &Bound<'_, PyAny>,
        prettyprint: bool,
    ) -> PyResult<()> {
        let filename = crate::xodr_common::path_from_any(filename)?;
        self.with_cached_snapshot(py, |core| {
            write_xml_element(&py_error(core.to_element())?, &filename, prettyprint)
        })
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> PyResult<bool> {
        let py = other.py();
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return Ok(false);
        };
        Ok(self.snapshot(py)? == other.snapshot(py)?)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRoadMap>()?;
    module.add_class::<PyLicense>()?;
    module.add_class::<PyHeader>()?;
    module.add_class::<PyRegulation>()?;
    module.add_class::<PyRoadRegulation>()?;
    module.add_class::<PySignalRegulation>()?;
    module.add_class::<PyDefaultRegulations>()?;
    module.add_class::<PyCrg>()?;
    module.add_class::<PyRoadTypeEntry>()?;
    module.add_class::<PyRoad>()?;
    module.add_class::<PyOpenDrive>()?;
    Ok(())
}
