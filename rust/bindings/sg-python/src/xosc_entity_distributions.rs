use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyList;
use sg_engine::xosc::{
    DistributionController, DistributionEntity, EntityDistribution, NumericValue,
    TrafficDistribution,
};

use crate::state;
use crate::xosc_entities::{PyPedestrian, numeric_from_any};
use crate::xosc_parameters::emit_warnings;
use crate::xosc_vehicles::{PyCatalogReference, PyController, PyVehicle};
use crate::{PyProperties, element_to_xml, map_engine_error, xml_to_element};

fn entity_from_any(value: &Bound<'_, PyAny>) -> PyResult<DistributionEntity> {
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(DistributionEntity::CatalogReference(
            reference.inner.clone(),
        ));
    }
    if let Ok(vehicle) = value.extract::<PyRef<'_, PyVehicle>>() {
        return Ok(DistributionEntity::Vehicle(Box::new(vehicle.inner.clone())));
    }
    if let Ok(pedestrian) = value.extract::<PyRef<'_, PyPedestrian>>() {
        return Ok(DistributionEntity::Pedestrian(Box::new(
            pedestrian.inner.clone(),
        )));
    }
    Err(PyTypeError::new_err(
        "entityobject must be of type CatalogReference, Vehicle, or Pedestrian",
    ))
}

fn controller_from_any(value: &Bound<'_, PyAny>) -> PyResult<DistributionController> {
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(DistributionController::CatalogReference(
            reference.inner.clone(),
        ));
    }
    if let Ok(controller) = value.extract::<PyRef<'_, PyController>>() {
        return Ok(DistributionController::Controller(controller.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "controller input is not of type CatalogReference or Controller",
    ))
}

fn entity_to_py(py: Python<'_>, entity: &DistributionEntity) -> PyResult<Py<PyAny>> {
    match entity {
        DistributionEntity::CatalogReference(inner) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        DistributionEntity::Vehicle(inner) => Ok(Py::new(
            py,
            PyVehicle {
                inner: (**inner).clone(),
            },
        )?
        .into_any()),
        DistributionEntity::Pedestrian(inner) => Ok(Py::new(
            py,
            PyPedestrian {
                inner: (**inner).clone(),
            },
        )?
        .into_any()),
    }
}

fn controller_to_py(py: Python<'_>, controller: &DistributionController) -> PyResult<Py<PyAny>> {
    match controller {
        DistributionController::CatalogReference(inner) => Ok(Py::new(
            py,
            PyCatalogReference {
                inner: inner.clone(),
            },
        )?
        .into_any()),
        DistributionController::Controller(inner) => Ok(Py::new(
            py,
            PyController {
                inner: inner.clone(),
            },
        )?
        .into_any()),
    }
}

#[pyclass(name = "EntityDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEntityDistribution {
    inner: EntityDistribution,
}

#[pymethods]
impl PyEntityDistribution {
    #[new]
    fn new() -> Self {
        Self {
            inner: EntityDistribution::new(),
        }
    }

    #[pyo3(signature = (weight, entityobject, controller=None))]
    fn add_entity_distribution_entry(
        &mut self,
        weight: &Bound<'_, PyAny>,
        entityobject: &Bound<'_, PyAny>,
        controller: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let weight = numeric_from_any(weight)?;
        if let NumericValue::Number(value) = &weight
            && *value < 0.0
        {
            return Err(PyValueError::new_err("Weight must be a non-negative value"));
        }
        let entity = entity_from_any(entityobject)?;
        let mut controllers = Vec::new();
        if let Some(controller) = controller
            && !controller.is_none()
        {
            if controller.is_instance_of::<PyList>() {
                for item in controller.try_iter()? {
                    let item = item?;
                    if !item.is_none() {
                        controllers.push(controller_from_any(&item)?);
                    }
                }
            } else {
                controllers.push(controller_from_any(controller)?);
            }
        }
        self.inner
            .add_entry(weight, entity, controllers)
            .map_err(map_engine_error)?;
        Ok(())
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
        EntityDistribution::parse_xml(&xml, state::current_version())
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
    fn entity_distribution_entries(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .entries()
            .iter()
            .map(|entry| {
                let weight = entry.weight();
                let weight = match weight {
                    NumericValue::Number(value) => value.into_py_any(py)?,
                    NumericValue::Expression(value) => value.clone().into_py_any(py)?,
                    NumericValue::Unset => py.None(),
                };
                let entity = entity_to_py(py, entry.entity_object())?;
                let controllers = entry
                    .controllers()
                    .iter()
                    .map(|controller| controller_to_py(py, controller))
                    .collect::<PyResult<Vec<_>>>()?;
                pyo3::types::PyTuple::new(py, [weight, entity, controllers.into_py_any(py)?])
                    .map(|tuple| tuple.into_any().unbind())
            })
            .collect()
    }
}

#[pyclass(name = "TrafficDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyTrafficDistribution {
    pub(crate) inner: TrafficDistribution,
}

#[pymethods]
impl PyTrafficDistribution {
    #[new]
    fn new() -> Self {
        Self {
            inner: TrafficDistribution::new(),
        }
    }

    #[pyo3(signature = (weight, entity_distribution, properties=None))]
    fn add_traffic_distribution_entry(
        &mut self,
        weight: &Bound<'_, PyAny>,
        entity_distribution: &Bound<'_, PyAny>,
        properties: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        let weight = crate::xosc_parameters::python_string(weight)?;
        if let NumericValue::Number(value) =
            NumericValue::parse(&weight).map_err(map_engine_error)?
            && value < 0.0
        {
            return Err(PyValueError::new_err("Weight must be a non-negative value"));
        }
        let Ok(entity_distribution) =
            entity_distribution.extract::<PyRef<'_, PyEntityDistribution>>()
        else {
            return Err(PyTypeError::new_err(
                "entity_distribution must be of type EntityDistribution",
            ));
        };
        let properties = match properties {
            Some(value) if !value.is_none() => Some(
                value
                    .extract::<PyRef<'_, PyProperties>>()
                    .map_err(|_| {
                        PyTypeError::new_err("properties must be of type Properties or None")
                    })?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        self.inner
            .add_entry(weight, entity_distribution.inner.clone(), properties)
            .map_err(map_engine_error)?;
        Ok(())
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
        TrafficDistribution::parse_xml(&xml, state::current_version())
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
    fn traffic_distribution_entries(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .entries()
            .iter()
            .map(|entry| {
                let weight = entry.weight().into_py_any(py)?;
                let entity = Py::new(
                    py,
                    PyEntityDistribution {
                        inner: entry.entity_distribution().clone(),
                    },
                )?
                .into_any();
                let properties = match entry.properties() {
                    Some(properties) => {
                        Py::new(py, PyProperties::from_inner(properties.clone()))?.into_any()
                    }
                    None => py.None(),
                };
                pyo3::types::PyTuple::new(py, [weight, entity, properties])
                    .map(|tuple| tuple.into_any().unbind())
            })
            .collect()
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyEntityDistribution>()?;
    module.add_class::<PyTrafficDistribution>()?;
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

py_version_methods!(PyEntityDistribution, PyTrafficDistribution);
