use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use sg_engine::xosc::{FileHeader, OpenScenarioVersion, RoadNetwork, Scenario};

use crate::state;
use crate::xosc_parameters::{PyParameterDeclarations, emit_warnings};
use crate::xosc_positions::position_from_any;
use crate::xosc_storyboard::{PyStoryBoard, storyboard_equals};
use crate::xosc_traffic::PyTrafficSignalController;
use crate::xosc_utilities::PyMonitorDeclarations;
use crate::xosc_variables::PyVariableDeclarations;
use crate::xosc_vehicles::{PyCatalog, PyEntities};
use crate::{
    OpenSCENARIOVersionError, PyFileHeader, PyLicense, PyProperties, element_to_xml,
    map_engine_error, xml_to_element,
};

#[pyclass(name = "RoadNetwork", module = "scenariogeneration.xosc.scenario")]
#[derive(Clone)]
pub(crate) struct PyRoadNetwork {
    pub(crate) inner: RoadNetwork,
}

impl PyRoadNetwork {
    pub(crate) fn from_inner(inner: RoadNetwork) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyRoadNetwork {
    #[new]
    #[pyo3(signature = (roadfile=None, scenegraph=None))]
    fn new(roadfile: Option<String>, scenegraph: Option<String>) -> Self {
        Self {
            inner: RoadNetwork::new(roadfile, scenegraph),
        }
    }

    fn add_traffic_signal_controller<'py>(
        slf: &Bound<'py, Self>,
        traffic_signal_controller: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(controller) =
            traffic_signal_controller.extract::<PyRef<'_, PyTrafficSignalController>>()
        else {
            return Err(PyTypeError::new_err(
                "traffic_signal_controller input is not of type TrafficSignalController",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_traffic_signal_controller(controller.inner.clone());
        Ok(slf.clone())
    }

    fn add_used_area_position<'py>(
        slf: &Bound<'py, Self>,
        position: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let position = position_from_any(position)
            .map_err(|_| PyTypeError::new_err("position input is not a valid position Type"))?;
        slf.borrow_mut().inner.add_used_area_position(position);
        Ok(slf.clone())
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
        RoadNetwork::parse_xml(&xml, state::current_version())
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

#[pyclass(name = "Scenario", module = "scenariogeneration.xosc.scenario")]
#[derive(Clone)]
pub(crate) struct PyScenario {
    pub(crate) inner: Scenario,
}

impl PyScenario {
    pub(crate) fn from_inner(inner: Scenario) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyScenario {
    #[new]
    #[pyo3(signature = (name, author, parameters, entities, storyboard, roadnetwork, catalog, osc_minor_version=4, license=None, creation_date=None, header_properties=None, variable_declaration=None, monitor_declarations=None))]
    #[expect(clippy::too_many_arguments)]
    fn new(
        name: String,
        author: String,
        parameters: &Bound<'_, PyAny>,
        entities: &Bound<'_, PyAny>,
        storyboard: &Bound<'_, PyAny>,
        roadnetwork: &Bound<'_, PyAny>,
        catalog: &Bound<'_, PyAny>,
        osc_minor_version: i32,
        license: Option<&Bound<'_, PyAny>>,
        creation_date: Option<&Bound<'_, PyAny>>,
        header_properties: Option<&Bound<'_, PyAny>>,
        variable_declaration: Option<&Bound<'_, PyAny>>,
        monitor_declarations: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        if osc_minor_version > 4 {
            return Err(OpenSCENARIOVersionError::new_err(format!(
                "OpenSCENARIO V1.{osc_minor_version} is not supported. Max supported version is V1.4."
            )));
        }
        let parameters = parameters
            .extract::<PyRef<'_, PyParameterDeclarations>>()
            .map_err(|_| {
                PyTypeError::new_err("parameters input is not of type ParameterDeclarations")
            })?
            .inner
            .clone();
        let entities = entities
            .extract::<PyRef<'_, PyEntities>>()
            .map_err(|_| PyTypeError::new_err("entities input is not of type Entities"))?
            .inner
            .clone();
        let storyboard = storyboard
            .extract::<PyRef<'_, PyStoryBoard>>()
            .map_err(|_| PyTypeError::new_err("storyboard input is not of type StoryBoard"))?
            .inner
            .clone();
        let roadnetwork = roadnetwork
            .extract::<PyRef<'_, PyRoadNetwork>>()
            .map_err(|_| PyTypeError::new_err("roadnetwork input is not of type RoadNetwork"))?
            .inner
            .clone();
        let catalog = catalog
            .extract::<PyRef<'_, PyCatalog>>()
            .map_err(|_| PyTypeError::new_err("catalog input is not of type StorCatalogyBoard"))?
            .inner
            .clone();
        let version = OpenScenarioVersion::new(1, osc_minor_version);
        state::set_version(1, osc_minor_version);
        let mut header = FileHeader::new(author, name, version);
        if let Some(license) = license {
            let license = license
                .extract::<PyRef<'_, PyLicense>>()
                .map_err(|_| PyTypeError::new_err("license is not of type License"))?;
            header = header.with_license(license.inner.clone());
        }
        if let Some(creation_date) = creation_date {
            let value = creation_date
                .call_method0("isoformat")?
                .extract::<String>()?;
            header = header.with_creation_date(value);
        }
        if let Some(properties) = header_properties {
            let properties = properties
                .extract::<PyRef<'_, PyProperties>>()
                .map_err(|_| PyTypeError::new_err("header_properties is not of type Properties"))?;
            header = header.with_properties(properties.inner.clone());
        }
        let variable_declaration = match variable_declaration.filter(|value| !value.is_none()) {
            Some(value) => Some(
                value
                    .extract::<PyRef<'_, PyVariableDeclarations>>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "variable_declaration input is not of type VariableDeclarations",
                        )
                    })?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        let monitor_declarations = match monitor_declarations.filter(|value| !value.is_none()) {
            Some(value) => Some(
                value
                    .extract::<PyRef<'_, PyMonitorDeclarations>>()
                    .map_err(|_| {
                        PyTypeError::new_err(
                            "monitor_declarations input is not of type MonitorDeclaration",
                        )
                    })?
                    .inner
                    .clone(),
            ),
            None => None,
        };
        Ok(Self {
            inner: Scenario::new(
                header,
                parameters,
                entities,
                storyboard,
                roadnetwork,
                catalog,
                variable_declaration,
                monitor_declarations,
            )
            .map_err(map_engine_error)?,
        })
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
        Scenario::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    #[pyo3(signature = (filename, prettyprint=true, encoding="utf-8"))]
    fn write_xml(
        &self,
        py: Python<'_>,
        filename: String,
        prettyprint: bool,
        encoding: &str,
    ) -> PyResult<()> {
        if !encoding.eq_ignore_ascii_case("utf-8") && !encoding.eq_ignore_ascii_case("utf8") {
            return Err(PyValueError::new_err(
                "only utf-8 encoding is supported by the Rust implementation",
            ));
        }
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        sg_engine::format::write_xml(&xml, filename, prettyprint, true).map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        let version = state::current_version();
        self.inner.header().author() == other.inner.header().author()
            && self.inner.header().description() == other.inner.header().description()
            && self.inner.header().properties() == other.inner.header().properties()
            && self.inner.parameters() == other.inner.parameters()
            && self.inner.entities() == other.inner.entities()
            && self.inner.road_network() == other.inner.road_network()
            && self.inner.catalog() == other.inner.catalog()
            && self.inner.variable_declarations() == other.inner.variable_declarations()
            && self.inner.monitor_declarations() == other.inner.monitor_declarations()
            && storyboard_equals(self.inner.storyboard(), other.inner.storyboard(), version)
    }

    #[getter]
    fn header(&self) -> PyFileHeader {
        PyFileHeader::from_inner(self.inner.header().clone())
    }

    #[getter]
    fn version_major(&self) -> i32 {
        self.inner.header().version().major()
    }

    #[getter]
    fn version_minor(&self) -> i32 {
        self.inner.header().version().minor()
    }

    #[getter]
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }
    #[getter]
    fn entities(&self) -> PyEntities {
        PyEntities::from_inner(self.inner.entities().clone())
    }
    #[getter]
    fn storyboard(&self) -> PyStoryBoard {
        PyStoryBoard::from_inner(self.inner.storyboard().clone())
    }
    #[getter]
    fn roadnetwork(&self) -> PyRoadNetwork {
        PyRoadNetwork::from_inner(self.inner.road_network().clone())
    }
    #[getter]
    fn catalog(&self) -> PyCatalog {
        PyCatalog::from_inner(self.inner.catalog().clone())
    }
    #[getter]
    fn variable_declaration(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.variable_declarations() {
            Some(value) => {
                Ok(Py::new(py, PyVariableDeclarations::from_inner(value.clone()))?.into_any())
            }
            None => Ok(py.None()),
        }
    }
    #[getter]
    fn monitor_declarations(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.monitor_declarations() {
            Some(value) => Ok(Py::new(
                py,
                PyMonitorDeclarations {
                    inner: value.clone(),
                },
            )?
            .into_any()),
            None => Ok(py.None()),
        }
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRoadNetwork>()?;
    module.add_class::<PyScenario>()?;
    Ok(())
}

impl_sg_version_methods!(PyRoadNetwork, PyScenario);
