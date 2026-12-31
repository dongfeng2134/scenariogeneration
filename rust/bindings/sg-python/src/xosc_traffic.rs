use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::{
    ControllerEntry, NumericValue, Phase, TimeReference, TrafficDefinition,
    TrafficSignalController, TrafficSignalState,
};

use crate::state;
use crate::xosc_entities::{numeric_from_any, role_from_any};
use crate::xosc_motion::reference_context_from_any;
use crate::xosc_parameters::{attributes_to_dict, emit_warnings, python_string};
use crate::xosc_vehicles::{PyCatalogReference, PyController, vehicle_category_from_any};
use crate::{element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "TimeReference", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTimeReference {
    pub(crate) inner: TimeReference,
}

#[pymethods]
impl PyTimeReference {
    #[new]
    #[pyo3(signature = (reference_domain=None, scale=None, offset=None))]
    fn new(
        reference_domain: Option<&Bound<'_, PyAny>>,
        scale: Option<&Bound<'_, PyAny>>,
        offset: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let present = usize::from(reference_domain.is_some())
            + usize::from(scale.is_some())
            + usize::from(offset.is_some());
        if present != 0 && present != 3 {
            return Err(PyValueError::new_err("missing inputs for time reference"));
        }
        Ok(Self {
            inner: TimeReference::new(
                reference_domain
                    .map(reference_context_from_any)
                    .transpose()?,
                optional_numeric(scale)?,
                optional_numeric(offset)?,
            )
            .map_err(map_engine_error)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TimeReference::parse_xml(&xml)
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
}

#[pyclass(name = "_TrafficSignalState", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalState {
    inner: TrafficSignalState,
}

#[pymethods]
impl PyTrafficSignalState {
    #[new]
    fn new(signal_id: String, state: String) -> Self {
        Self {
            inner: TrafficSignalState::new(signal_id, state),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TrafficSignalState::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes: Vec<_> = self
            .inner
            .attributes()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Phase", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPhase {
    inner: Phase,
}

#[pymethods]
impl PyPhase {
    #[new]
    #[pyo3(signature = (name, duration, traffic_group_state=None))]
    fn new(
        name: String,
        duration: &Bound<'_, PyAny>,
        traffic_group_state: Option<String>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Phase::new(name, numeric_from_any(duration)?, traffic_group_state),
        })
    }

    fn add_signal_state<'py>(
        slf: &Bound<'py, Self>,
        signal_id: String,
        state: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_signal_state(signal_id, state);
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Phase::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes: Vec<_> = self
            .inner
            .attributes()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        attributes_to_dict(py, &attributes)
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
}

#[pyclass(name = "TrafficSignalController", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficSignalController {
    pub(crate) inner: TrafficSignalController,
}

#[pymethods]
impl PyTrafficSignalController {
    #[new]
    #[pyo3(signature = (name, delay=None, reference=None))]
    fn new(
        name: String,
        delay: Option<&Bound<'_, PyAny>>,
        reference: Option<String>,
    ) -> PyResult<Self> {
        let mut controller = TrafficSignalController::new(name);
        if let Some(delay) = delay {
            controller = controller.with_delay(python_string(delay)?);
        }
        if let Some(reference) = reference {
            controller = controller.with_reference(reference);
        }
        Ok(Self { inner: controller })
    }

    fn add_phase<'py>(
        slf: &Bound<'py, Self>,
        phase: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(phase) = phase.extract::<PyRef<'_, PyPhase>>() else {
            return Err(PyTypeError::new_err("phase input is not of type Phase"));
        };
        slf.borrow_mut().inner.add_phase(phase.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TrafficSignalController::parse_xml(&xml)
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
}

#[pyclass(name = "TrafficDefinition", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficDefinition {
    pub(crate) inner: TrafficDefinition,
}

#[pymethods]
impl PyTrafficDefinition {
    #[new]
    fn new(name: String) -> Self {
        Self {
            inner: TrafficDefinition::new(name),
        }
    }

    fn add_vehicle<'py>(
        slf: &Bound<'py, Self>,
        vehiclecategory: &Bound<'_, PyAny>,
        weight: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let category = vehicle_category_from_any(vehiclecategory)?;
        let weight = python_string(weight)?;
        slf.borrow_mut().inner.add_vehicle(category, weight);
        Ok(slf.clone())
    }

    fn add_controller<'py>(
        slf: &Bound<'py, Self>,
        controller: &Bound<'_, PyAny>,
        weight: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let entry = if let Ok(controller) = controller.extract::<PyRef<'_, PyController>>() {
            ControllerEntry::Controller(controller.inner.clone())
        } else if let Ok(reference) = controller.extract::<PyRef<'_, PyCatalogReference>>() {
            ControllerEntry::CatalogReference(reference.inner.clone())
        } else {
            return Err(PyTypeError::new_err(
                "controller input not of type Controller or CatalogReference",
            ));
        };
        let weight = python_string(weight)?;
        slf.borrow_mut().inner.add_controller(entry, weight);
        Ok(slf.clone())
    }

    fn add_vehicle_role(
        slf: &Bound<'_, Self>,
        vehicle_role: &Bound<'_, PyAny>,
        weight: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let role = role_from_any(vehicle_role)?;
        let weight = numeric_from_any(weight)?;
        slf.borrow_mut().inner.add_vehicle_role(role, weight);
        Ok(())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        TrafficDefinition::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes: Vec<_> = self
            .inner
            .attributes()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        attributes_to_dict(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let rendered = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, rendered.warnings())?;
        xml_to_element(py, rendered.xml())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

fn optional_numeric(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<NumericValue>> {
    value.map(numeric_from_any).transpose()
}

impl_sg_version_methods!(
    PyTimeReference,
    PyTrafficSignalState,
    PyPhase,
    PyTrafficSignalController,
    PyTrafficDefinition,
);
