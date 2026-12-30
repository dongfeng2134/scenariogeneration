use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyModule;
use sg_engine::xosc::{
    CatalogLoader, CatalogObject, OpenScenarioDocument, parse_open_scenario, read_catalog,
    read_parameter_declarations, validate_schema_xml,
};

use crate::xosc_distributions::PyParameterValueDistribution;
use crate::xosc_entities::{PyMiscObject, PyPedestrian};
use crate::xosc_parameters::PyParameterDeclarations;
use crate::xosc_positions::{PyRoute, PyTrajectory};
use crate::xosc_scenario::PyScenario;
use crate::xosc_storyboard::PyManeuver;
use crate::xosc_utilities::{PyCatalogFile, PyEnvironment};
use crate::xosc_vehicles::{PyCatalogReference, PyController, PyVehicle};
use crate::{element_to_xml, map_engine_error};

fn path_string_from_any(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<String>() {
        return Ok(value);
    }
    py.import("os")?
        .call_method1("fspath", (value,))?
        .extract::<String>()
}

fn catalog_reference_from_any(value: &Bound<'_, PyAny>) -> PyResult<PyCatalogReference> {
    value
        .extract::<PyRef<'_, PyCatalogReference>>()
        .map(|value| PyCatalogReference {
            inner: value.inner.clone(),
        })
        .map_err(|_| PyTypeError::new_err("catalog_reference is not of type CatalogReference"))
}

fn catalog_object_to_py(py: Python<'_>, object: CatalogObject) -> PyResult<Py<PyAny>> {
    match object {
        CatalogObject::Vehicle(inner) => Ok(Py::new(py, PyVehicle { inner })?.into_any()),
        CatalogObject::Pedestrian(inner) => Ok(Py::new(py, PyPedestrian { inner })?.into_any()),
        CatalogObject::Controller(inner) => Ok(Py::new(py, PyController { inner })?.into_any()),
        CatalogObject::MiscObject(inner) => Ok(Py::new(py, PyMiscObject { inner })?.into_any()),
        CatalogObject::Environment(inner) => Ok(Py::new(py, PyEnvironment { inner })?.into_any()),
        CatalogObject::Maneuver(inner) => Ok(Py::new(py, PyManeuver { inner })?.into_any()),
        CatalogObject::Trajectory(inner) => Ok(Py::new(py, PyTrajectory { inner })?.into_any()),
        CatalogObject::Route(inner) => Ok(Py::new(py, PyRoute { inner })?.into_any()),
    }
}

#[pyclass(name = "CatalogLoader", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCatalogLoader {
    inner: CatalogLoader,
}

#[pymethods]
impl PyCatalogLoader {
    #[new]
    fn new() -> Self {
        Self {
            inner: CatalogLoader::new(),
        }
    }

    fn load_catalog(
        &mut self,
        py: Python<'_>,
        catalog_reference: &Bound<'_, PyAny>,
        catalog_path: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let catalog_path = path_string_from_any(py, catalog_path)?;
        if let Ok(reference) = catalog_reference.extract::<PyRef<'_, PyCatalogReference>>() {
            self.inner
                .load_catalog_reference(&reference.inner, catalog_path)
                .map_err(map_engine_error)
        } else if let Ok(name) = catalog_reference.extract::<String>() {
            self.inner
                .load_catalog(name, catalog_path)
                .map_err(map_engine_error)
        } else {
            Err(PyTypeError::new_err(
                "catalog_reference must be CatalogReference or str",
            ))
        }
    }

    fn parse(&self, py: Python<'_>, catalog_reference: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let reference = catalog_reference_from_any(catalog_reference)?;
        let object = self
            .inner
            .parse(&reference.inner)
            .map_err(map_engine_error)?;
        catalog_object_to_py(py, object)
    }

    fn read_entry(
        &mut self,
        py: Python<'_>,
        catalog_reference: &Bound<'_, PyAny>,
        catalog_path: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        let catalog_path = path_string_from_any(py, catalog_path)?;
        let reference = catalog_reference_from_any(catalog_reference)?;
        let object = self
            .inner
            .read_entry(&reference.inner, catalog_path)
            .map_err(map_engine_error)?;
        catalog_object_to_py(py, object)
    }
}

#[pyfunction]
#[pyo3(name = "CatalogReader")]
pub(crate) fn catalog_reader(
    py: Python<'_>,
    catalog_reference: &Bound<'_, PyAny>,
    catalog_path: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let catalog_path = path_string_from_any(py, catalog_path)?;
    let reference = catalog_reference_from_any(catalog_reference)?;
    let object = read_catalog(&reference.inner, catalog_path).map_err(map_engine_error)?;
    catalog_object_to_py(py, object)
}

#[pyfunction]
#[pyo3(name = "ParameterDeclarationReader")]
pub(crate) fn parameter_declaration_reader(
    py: Python<'_>,
    file_path: &Bound<'_, PyAny>,
) -> PyResult<PyParameterDeclarations> {
    let file_path = path_string_from_any(py, file_path)?;
    read_parameter_declarations(file_path)
        .map(PyParameterDeclarations::from_inner)
        .map_err(map_engine_error)
}

#[pyfunction]
pub(crate) fn validate_schema(py: Python<'_>, loaded_xosc: &Bound<'_, PyAny>) -> PyResult<bool> {
    let xml = if loaded_xosc.hasattr("getroot")? {
        element_to_xml(&loaded_xosc.call_method0("getroot")?)?
    } else {
        element_to_xml(loaded_xosc)?
    };
    let _ = py;
    validate_schema_xml(&xml).map_err(map_engine_error)
}

#[pyfunction]
#[pyo3(name = "ParseOpenScenario")]
pub(crate) fn parse_open_scenario_file(
    py: Python<'_>,
    file_path: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let file_path = path_string_from_any(py, file_path)?;
    match parse_open_scenario(file_path).map_err(map_engine_error)? {
        OpenScenarioDocument::Scenario(inner) => {
            Ok(Py::new(py, PyScenario::from_inner(inner))?.into_any())
        }
        OpenScenarioDocument::Catalog(inner) => {
            Ok(Py::new(py, PyCatalogFile::from_inner(inner))?.into_any())
        }
        OpenScenarioDocument::ParameterValueDistribution(inner) => {
            Ok(Py::new(py, PyParameterValueDistribution::from_inner(inner))?.into_any())
        }
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCatalogLoader>()?;
    module.add_function(wrap_pyfunction!(catalog_reader, module)?)?;
    module.add_function(wrap_pyfunction!(parameter_declaration_reader, module)?)?;
    module.add_function(wrap_pyfunction!(validate_schema, module)?)?;
    module.add_function(wrap_pyfunction!(parse_open_scenario_file, module)?)?;
    Ok(())
}
