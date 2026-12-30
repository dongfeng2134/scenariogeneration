//! PyO3 front door for `sg-engine`.
//!
//! The initial slice preserves the commonly used `FileHeader` construction,
//! `ElementTree`, and `OpenSCENARIOVersionError` behavior while keeping all
//! domain logic in `sg-engine`.

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyKeyError, PyNotImplementedError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyModule};
use sg_engine::xosc::{FileHeader, License, OpenScenarioVersion, Properties};
use sg_engine::{CompatibilityProfile, Error, ErrorCode, ErrorDetail};

#[macro_export]
macro_rules! impl_sg_version_methods {
    ($($py:ty),+ $(,)?) => {
        $(
            #[pymethods]
            impl $py {
                #[pyo3(name = "setVersion", signature = (major=1, minor=4))]
                fn set_version(&self, major: i32, minor: i32) {
                    $crate::state::set_version(major, minor);
                }

                #[pyo3(name = "isVersion", signature = (major=1, minor=4))]
                fn is_version(&self, major: i32, minor: i32) -> bool {
                    let version = $crate::state::current_version();
                    version.major() == major && version.minor() == minor
                }

                #[pyo3(name = "isVersionEqLess", signature = (major=1, minor=4))]
                fn is_version_eq_less(&self, major: i32, minor: i32) -> bool {
                    let version = $crate::state::current_version();
                    major >= version.major() && minor >= version.minor()
                }

                #[pyo3(name = "isVersionEqLarger", signature = (major=1, minor=4))]
                fn is_version_eq_larger(&self, major: i32, minor: i32) -> bool {
                    let version = $crate::state::current_version();
                    major <= version.major() && minor <= version.minor()
                }
            }
        )+
    };
}

mod esmini;
mod python_format;
mod scenario_generator_binding;
mod state;
mod xodr_common;
mod xodr_elevation;
mod xodr_enums;
mod xodr_generators;
mod xodr_geometry;
mod xodr_junction_creator;
mod xodr_lane;
mod xodr_lane_def;
mod xodr_links;
mod xodr_opendrive;
mod xodr_road_linkers;
mod xodr_signals_objects;
mod xodr_utils;
mod xosc_actions;
mod xosc_compat;
mod xosc_distributions;
mod xosc_entities;
mod xosc_entity_distributions;
mod xosc_motion;
mod xosc_parameters;
mod xosc_positions;
mod xosc_reader_binding;
mod xosc_scenario;
mod xosc_storyboard;
mod xosc_traffic;
mod xosc_triggers;
mod xosc_utilities;
mod xosc_variables;
mod xosc_vehicles;

create_exception!(
    scenariogeneration,
    OpenSCENARIOVersionError,
    PyException,
    "The requested OpenSCENARIO version does not support the requested feature."
);

create_exception!(
    scenariogeneration,
    XMLStructureError,
    PyException,
    "Required XML structure is missing."
);

create_exception!(scenariogeneration, NotEnoughInputArguments, PyException);
create_exception!(scenariogeneration, ToManyOptionalArguments, PyException);
create_exception!(scenariogeneration, NotAValidElement, PyException);
create_exception!(scenariogeneration, NoActionsDefinedError, PyException);
create_exception!(scenariogeneration, NoCatalogFoundError, PyException);
create_exception!(scenariogeneration, NotSameAmountOfLanesError, PyException);
create_exception!(scenariogeneration, UndefinedRoadNetwork, PyException);
create_exception!(scenariogeneration, RoadsAndLanesNotAdjusted, PyException);
create_exception!(scenariogeneration, MixOfGeometryAddition, PyException);
create_exception!(scenariogeneration, GeneralIssueInputArguments, PyException);
create_exception!(scenariogeneration, IdAlreadyExists, PyException);
create_exception!(scenariogeneration, RemovedFunctionality, PyException);
create_exception!(scenariogeneration, MixingDrivingDirection, PyException);

#[pyclass(name = "License", module = "scenariogeneration.xosc")]
struct PyLicense {
    pub(crate) inner: License,
}

#[pymethods]
impl PyLicense {
    #[new]
    #[pyo3(signature = (name, resource=None, spdxId=None))]
    fn new(
        name: String,
        resource: Option<String>,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        spdxId: Option<String>,
    ) -> Self {
        let mut license = License::new(name);
        if let Some(resource) = resource {
            license = license.with_resource(resource);
        }
        if let Some(spdx_id) = spdxId {
            license = license.with_spdx_id(spdx_id);
        }
        Self { inner: license }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        License::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = PyDict::new(py);
        for (name, value) in self.inner.attributes() {
            attributes.set_item(name, value)?;
        }
        Ok(attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if state::current_version() == OpenScenarioVersion::new(1, 0) {
            return Err(OpenSCENARIOVersionError::new_err(
                "License was introduced in OpenSCENARIO V1.1",
            ));
        }
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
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
    fn resource(&self) -> Option<&str> {
        self.inner.resource()
    }

    #[getter]
    #[pyo3(name = "spdxId")]
    fn spdx_id(&self) -> Option<&str> {
        self.inner.spdx_id()
    }
}

#[pyclass(name = "Properties", module = "scenariogeneration.xosc")]
struct PyProperties {
    pub(crate) inner: Properties,
}

impl PyProperties {
    pub(crate) fn from_inner(inner: Properties) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyProperties {
    #[new]
    fn new() -> Self {
        Self {
            inner: Properties::new(),
        }
    }

    fn add_file<'py>(slf: &Bound<'py, Self>, filename: String) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_file(filename);
        Ok(slf.clone())
    }

    fn add_property<'py>(
        slf: &Bound<'py, Self>,
        name: String,
        value: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_property(name, value);
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Properties::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?
        {
            Some(xml) => Ok(Some(xml_to_element(py, &xml)?)),
            None => Ok(None),
        }
    }

    #[getter]
    fn files(&self) -> Vec<String> {
        self.inner.files().to_vec()
    }

    #[getter]
    fn properties(&self) -> Vec<(String, String)> {
        self.inner
            .properties()
            .iter()
            .map(|property| (property.name().to_owned(), property.value().to_owned()))
            .collect()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "FileHeader", module = "scenariogeneration.xosc")]
struct PyFileHeader {
    pub(crate) inner: FileHeader,
}

impl PyFileHeader {
    pub(crate) fn from_inner(inner: FileHeader) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyFileHeader {
    #[new]
    #[pyo3(signature = (author, description, revMinor=4, license=None, creation_date=None, properties=None))]
    fn new(
        author: String,
        description: String,
        #[expect(non_snake_case, reason = "preserve the public Python keyword argument")]
        revMinor: i32,
        license: Option<&Bound<'_, PyAny>>,
        creation_date: Option<&Bound<'_, PyAny>>,
        properties: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        state::set_version(1, revMinor);
        let mut header =
            FileHeader::new(author, description, OpenScenarioVersion::new(1, revMinor));

        if let Some(license) = license {
            header = header.with_license(license.extract::<PyRef<'_, PyLicense>>()?.inner.clone());
        }

        if let Some(creation_date) = creation_date {
            let value = creation_date
                .call_method0("isoformat")?
                .extract::<String>()?;
            header = header.with_creation_date(value);
        }

        if let Some(properties) = properties {
            header = header.with_properties(
                properties
                    .extract::<PyRef<'_, PyProperties>>()?
                    .inner
                    .clone(),
            );
        }

        Ok(Self { inner: header })
    }

    #[staticmethod]
    #[pyo3(signature = (element, compatibility="current"))]
    fn parse(element: &Bound<'_, PyAny>, compatibility: &str) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        let profile = match compatibility {
            "current" => CompatibilityProfile::Current,
            "legacy" | "legacy_python_0_16" => CompatibilityProfile::LegacyPython016,
            value => {
                return Err(PyValueError::new_err(format!(
                    "unknown compatibility profile `{value}`"
                )));
            }
        };
        FileHeader::parse_xml_with_profile(&xml, profile)
            .map(|inner| {
                state::set_version(inner.version().major(), inner.version().minor());
                Self { inner }
            })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let mut header = self.inner.clone();
        header.set_version(state::current_version());
        let attributes = PyDict::new(py);
        for (name, value) in header.attributes() {
            attributes.set_item(name, value)?;
        }
        Ok(attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let mut header = self.inner.clone();
        header.set_version(state::current_version());
        let xml = header.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| {
                self.inner.author() == other.inner.author()
                    && self.inner.description() == other.inner.description()
                    && self.inner.properties() == other.inner.properties()
            })
            .unwrap_or(false)
    }

    #[getter]
    fn author(&self) -> &str {
        self.inner.author()
    }

    #[getter]
    fn description(&self) -> &str {
        self.inner.description()
    }
}

impl_sg_version_methods!(PyLicense, PyProperties, PyFileHeader);

pub(crate) fn xml_to_element<'py>(py: Python<'py>, xml: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import("xml.etree.ElementTree")?
        .call_method1("fromstring", (xml,))
}

pub(crate) fn element_to_xml(element: &Bound<'_, PyAny>) -> PyResult<String> {
    element
        .py()
        .import("xml.etree.ElementTree")?
        .call_method1("tostring", (element, "unicode"))?
        .extract()
}

pub(crate) fn map_engine_error(error: Error) -> PyErr {
    let message = error.message().to_owned();
    match error.code() {
        ErrorCode::VersionFeature => OpenSCENARIOVersionError::new_err(message),
        ErrorCode::MissingAttribute => match error.detail() {
            Some(ErrorDetail::MissingAttribute { name }) => PyKeyError::new_err(name.clone()),
            _ => PyKeyError::new_err(message),
        },
        ErrorCode::InvalidEnum => match error.detail() {
            Some(ErrorDetail::InvalidEnum { enum_name, value }) => PyValueError::new_err(format!(
                "{value} is not a valid string input for Enumeration type \
                 <class 'scenariogeneration.xosc.enumerations.{enum_name}'>"
            )),
            _ => PyValueError::new_err(message),
        },
        ErrorCode::InvalidAttribute => match error.detail() {
            Some(ErrorDetail::InvalidFloat { value }) => PyValueError::new_err(format!(
                "{value} is not a valid type of float input to openscenario, \
                     if a string is used as a float value (parameter or expression), \
                     it should have a $ as the first char.."
            )),
            _ => PyValueError::new_err(message),
        },
        ErrorCode::Validation => match error.detail() {
            Some(ErrorDetail::NamedException { class_name }) => match class_name.as_str() {
                "NotEnoughInputArguments" => NotEnoughInputArguments::new_err(message),
                "ToManyOptionalArguments" => ToManyOptionalArguments::new_err(message),
                "NotAValidElement" => NotAValidElement::new_err(message),
                "NoActionsDefinedError" => NoActionsDefinedError::new_err(message),
                "NoCatalogFoundError" => NoCatalogFoundError::new_err(message),
                "NotSameAmountOfLanesError" => NotSameAmountOfLanesError::new_err(message),
                "UndefinedRoadNetwork" => UndefinedRoadNetwork::new_err(message),
                "RoadsAndLanesNotAdjusted" => RoadsAndLanesNotAdjusted::new_err(message),
                "MixOfGeometryAddition" => MixOfGeometryAddition::new_err(message),
                "GeneralIssueInputArguments" => GeneralIssueInputArguments::new_err(message),
                "IdAlreadyExists" => IdAlreadyExists::new_err(message),
                "RemovedFunctionality" => RemovedFunctionality::new_err(message),
                "MixingDrivingDirection" => MixingDrivingDirection::new_err(message),
                "IndexError" => pyo3::exceptions::PyIndexError::new_err(message),
                "NotImplementedError" => PyNotImplementedError::new_err(message),
                "TypeError" => PyTypeError::new_err(message),
                "KeyError" => PyKeyError::new_err(message),
                _ => PyValueError::new_err(message),
            },
            _ => PyValueError::new_err(message),
        },
        ErrorCode::Xml => PyValueError::new_err(message),
        ErrorCode::XmlStructure => XMLStructureError::new_err(message),
    }
}

pub(crate) fn new_submodule<'py>(
    parent: &Bound<'py, PyModule>,
    name: &str,
) -> PyResult<Bound<'py, PyModule>> {
    let parent_name: String = parent.getattr("__name__")?.extract()?;
    let child = PyModule::new(parent.py(), &format!("{parent_name}.{name}"))?;
    child.setattr("__package__", parent_name)?;
    Ok(child)
}

pub(crate) fn attach_submodule(
    parent: &Bound<'_, PyModule>,
    name: &str,
    child: &Bound<'_, PyModule>,
) -> PyResult<()> {
    parent.setattr(name, child)?;
    let full_name: String = child.getattr("__name__")?.extract()?;
    parent
        .py()
        .import("sys")?
        .getattr("modules")?
        .set_item(full_name, child)?;
    Ok(())
}

#[pymodule(name = "scenariogeneration")]
fn scenariogeneration(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.setattr("__package__", "scenariogeneration")?;
    module.setattr("__path__", PyList::empty(module.py()))?;
    python_format::register(module)?;
    esmini::register(module)?;
    scenario_generator_binding::register(module)?;
    xosc_compat::register(module)?;
    let helpers = new_submodule(module, "helpers")?;
    python_format::register(&helpers)?;
    attach_submodule(module, "helpers", &helpers)?;
    let esmini_runner = new_submodule(module, "esmini_runner")?;
    esmini::register(&esmini_runner)?;
    attach_submodule(module, "esmini_runner", &esmini_runner)?;
    module.add_class::<PyFileHeader>()?;
    module.add_class::<PyLicense>()?;
    module.add_class::<PyProperties>()?;
    module.add_class::<xosc_parameters::PyVersionBase>()?;
    module.add_class::<xosc_parameters::PyParameterType>()?;
    module.add_class::<xosc_parameters::PyRule>()?;
    module.add_class::<xosc_parameters::PyValueConstraint>()?;
    module.add_class::<xosc_parameters::PyValueConstraintGroup>()?;
    module.add_class::<xosc_parameters::PyParameter>()?;
    module.add_class::<xosc_parameters::PyParameterDeclarations>()?;
    module.add_class::<xosc_variables::PyVariable>()?;
    module.add_class::<xosc_variables::PyVariableDeclarations>()?;
    module.add_class::<xosc_entities::PyAxle>()?;
    module.add_class::<xosc_entities::PyAxles>()?;
    module.add_class::<xosc_entities::PyObjectType>()?;
    module.add_class::<xosc_entities::PyEntityRef>()?;
    module.add_class::<xosc_entities::PyEntity>()?;
    module.add_class::<xosc_entities::PyCenter>()?;
    module.add_class::<xosc_entities::PyDimensions>()?;
    module.add_class::<xosc_entities::PyBoundingBox>()?;
    module.add_class::<xosc_motion::PyDynamicsDimension>()?;
    module.add_class::<xosc_motion::PyDynamicsShapes>()?;
    module.add_class::<xosc_motion::PyFollowingMode>()?;
    module.add_class::<xosc_motion::PyReferenceContext>()?;
    module.add_class::<xosc_motion::PyOrientation>()?;
    module.add_class::<xosc_motion::PyTransitionDynamics>()?;
    module.add_class::<xosc_traffic::PyTimeReference>()?;
    module.add_class::<xosc_traffic::PyTrafficSignalState>()?;
    module.add_class::<xosc_traffic::PyPhase>()?;
    module.add_class::<xosc_traffic::PyTrafficSignalController>()?;
    module.add_class::<xosc_traffic::PyTrafficDefinition>()?;
    xosc_positions::register(module)?;
    xosc_distributions::register_public(module)?;
    xosc_entity_distributions::register(module)?;
    xosc_triggers::register(module)?;
    xosc_utilities::register(module)?;
    xosc_actions::register_enumerations(module)?;
    xosc_storyboard::register(module)?;
    xosc_scenario::register(module)?;
    xosc_reader_binding::register(module)?;
    module.add_class::<xosc_entities::PyRole>()?;
    module.add_class::<xosc_entities::PyPedestrianCategory>()?;
    module.add_class::<xosc_entities::PyMiscObjectCategory>()?;
    module.add_class::<xosc_entities::PyPedestrian>()?;
    module.add_class::<xosc_entities::PyMiscObject>()?;
    module.add_class::<xosc_vehicles::PyVehicleCategory>()?;
    module.add_class::<xosc_vehicles::PyControllerType>()?;
    module.add_class::<xosc_vehicles::PyDynamicsConstraints>()?;
    module.add_class::<xosc_vehicles::PyHitchCoupler>()?;
    module.add_class::<xosc_vehicles::PyParameterAssignment>()?;
    module.add_class::<xosc_vehicles::PyCatalogReference>()?;
    module.add_class::<xosc_vehicles::PyController>()?;
    module.add_class::<xosc_vehicles::PyExternalObjectReference>()?;
    module.add_class::<xosc_vehicles::PyVehicle>()?;
    module.add_class::<xosc_vehicles::PyScenarioObject>()?;
    module.add_class::<xosc_vehicles::PyEntities>()?;
    module.add_class::<xosc_vehicles::PyCatalog>()?;
    module.add(
        "OpenSCENARIOVersionError",
        module.py().get_type::<OpenSCENARIOVersionError>(),
    )?;
    module.add(
        "XMLStructureError",
        module.py().get_type::<XMLStructureError>(),
    )?;
    module.add(
        "NotEnoughInputArguments",
        module.py().get_type::<NotEnoughInputArguments>(),
    )?;
    module.add(
        "ToManyOptionalArguments",
        module.py().get_type::<ToManyOptionalArguments>(),
    )?;
    module.add(
        "NotAValidElement",
        module.py().get_type::<NotAValidElement>(),
    )?;
    module.add(
        "NoActionsDefinedError",
        module.py().get_type::<NoActionsDefinedError>(),
    )?;
    module.add(
        "NoCatalogFoundError",
        module.py().get_type::<NoCatalogFoundError>(),
    )?;

    let xosc = new_submodule(module, "xosc")?;
    xosc.setattr("__path__", PyList::empty(module.py()))?;
    xosc.add_class::<PyFileHeader>()?;
    xosc.add_class::<PyLicense>()?;
    xosc.add_class::<PyProperties>()?;
    xosc.add_class::<xosc_parameters::PyVersionBase>()?;
    xosc.add_class::<xosc_parameters::PyParameterType>()?;
    xosc.add_class::<xosc_parameters::PyRule>()?;
    xosc.add_class::<xosc_parameters::PyValueConstraint>()?;
    xosc.add_class::<xosc_parameters::PyValueConstraintGroup>()?;
    xosc.add_class::<xosc_parameters::PyParameter>()?;
    xosc.add_class::<xosc_parameters::PyParameterDeclarations>()?;
    xosc.add_class::<xosc_variables::PyVariable>()?;
    xosc.add_class::<xosc_variables::PyVariableDeclarations>()?;
    xosc.add_class::<xosc_entities::PyAxle>()?;
    xosc.add_class::<xosc_entities::PyAxles>()?;
    xosc.add_class::<xosc_entities::PyObjectType>()?;
    xosc.add_class::<xosc_entities::PyEntityRef>()?;
    xosc.add_class::<xosc_entities::PyEntity>()?;
    xosc.add_class::<xosc_entities::PyCenter>()?;
    xosc.add_class::<xosc_entities::PyDimensions>()?;
    xosc.add_class::<xosc_entities::PyBoundingBox>()?;
    xosc.add_class::<xosc_motion::PyDynamicsDimension>()?;
    xosc.add_class::<xosc_motion::PyDynamicsShapes>()?;
    xosc.add_class::<xosc_motion::PyFollowingMode>()?;
    xosc.add_class::<xosc_motion::PyReferenceContext>()?;
    xosc.add_class::<xosc_motion::PyOrientation>()?;
    xosc.add_class::<xosc_motion::PyTransitionDynamics>()?;
    xosc.add_class::<xosc_traffic::PyTimeReference>()?;
    xosc.add_class::<xosc_traffic::PyTrafficSignalState>()?;
    xosc.add_class::<xosc_traffic::PyPhase>()?;
    xosc.add_class::<xosc_traffic::PyTrafficSignalController>()?;
    xosc.add_class::<xosc_traffic::PyTrafficDefinition>()?;
    xosc_positions::register(&xosc)?;
    xosc_distributions::register_public(&xosc)?;
    xosc_entity_distributions::register(&xosc)?;
    xosc_triggers::register(&xosc)?;
    xosc_utilities::register(&xosc)?;
    xosc_actions::register(&xosc)?;
    xosc_storyboard::register(&xosc)?;
    xosc_scenario::register(&xosc)?;
    xosc_reader_binding::register(&xosc)?;
    xosc_compat::register(&xosc)?;
    let utils = xosc.getattr("utils")?.cast::<PyModule>()?.clone();
    xosc_compat::register(&utils)?;
    utils.add_class::<xosc_parameters::PyValueConstraint>()?;
    utils.add_class::<xosc_parameters::PyValueConstraintGroup>()?;
    utils.add_class::<xosc_parameters::PyParameter>()?;
    utils.add_class::<xosc_parameters::PyParameterDeclarations>()?;
    utils.add_class::<xosc_variables::PyVariable>()?;
    utils.add_class::<xosc_variables::PyVariableDeclarations>()?;
    utils.add_class::<xosc_entities::PyBoundingBox>()?;
    utils.add_class::<xosc_entities::PyCenter>()?;
    utils.add_class::<xosc_entities::PyDimensions>()?;
    utils.add_class::<xosc_entities::PyEntityRef>()?;
    utils.add_class::<xosc_motion::PyOrientation>()?;
    utils.add_class::<xosc_motion::PyTransitionDynamics>()?;
    utils.add_class::<xosc_traffic::PyTimeReference>()?;
    utils.add_class::<xosc_traffic::PyTrafficSignalState>()?;
    utils.add_class::<xosc_traffic::PyPhase>()?;
    utils.add_class::<xosc_traffic::PyTrafficSignalController>()?;
    utils.add_class::<xosc_traffic::PyTrafficDefinition>()?;
    utils.add_class::<xosc_vehicles::PyDynamicsConstraints>()?;
    utils.add_class::<xosc_vehicles::PyHitchCoupler>()?;
    utils.add_class::<xosc_vehicles::PyParameterAssignment>()?;
    utils.add_class::<xosc_vehicles::PyCatalogReference>()?;
    utils.add_class::<xosc_vehicles::PyController>()?;
    utils.add_class::<xosc_vehicles::PyCatalog>()?;
    utils.add_class::<PyLicense>()?;
    utils.add_class::<PyFileHeader>()?;
    utils.add_class::<PyProperties>()?;
    utils.add(
        "_TrafficSignalState",
        module.py().get_type::<xosc_traffic::PyTrafficSignalState>(),
    )?;
    xosc.add_class::<xosc_entities::PyRole>()?;
    xosc.add_class::<xosc_entities::PyPedestrianCategory>()?;
    xosc.add_class::<xosc_entities::PyMiscObjectCategory>()?;
    xosc.add_class::<xosc_entities::PyPedestrian>()?;
    xosc.add_class::<xosc_entities::PyMiscObject>()?;
    xosc.add_class::<xosc_vehicles::PyVehicleCategory>()?;
    xosc.add_class::<xosc_vehicles::PyControllerType>()?;
    xosc.add_class::<xosc_vehicles::PyDynamicsConstraints>()?;
    xosc.add_class::<xosc_vehicles::PyHitchCoupler>()?;
    xosc.add_class::<xosc_vehicles::PyParameterAssignment>()?;
    xosc.add_class::<xosc_vehicles::PyCatalogReference>()?;
    xosc.add_class::<xosc_vehicles::PyController>()?;
    xosc.add_class::<xosc_vehicles::PyExternalObjectReference>()?;
    xosc.add_class::<xosc_vehicles::PyVehicle>()?;
    xosc.add_class::<xosc_vehicles::PyScenarioObject>()?;
    xosc.add_class::<xosc_vehicles::PyEntities>()?;
    xosc.add_class::<xosc_vehicles::PyCatalog>()?;
    xosc.add(
        "OpenSCENARIOVersionError",
        module.py().get_type::<OpenSCENARIOVersionError>(),
    )?;
    xosc.add(
        "XMLStructureError",
        module.py().get_type::<XMLStructureError>(),
    )?;
    xosc.add(
        "NotEnoughInputArguments",
        module.py().get_type::<NotEnoughInputArguments>(),
    )?;
    xosc.add(
        "ToManyOptionalArguments",
        module.py().get_type::<ToManyOptionalArguments>(),
    )?;
    xosc.add(
        "NotAValidElement",
        module.py().get_type::<NotAValidElement>(),
    )?;
    xosc.add(
        "NoActionsDefinedError",
        module.py().get_type::<NoActionsDefinedError>(),
    )?;
    xosc.add(
        "NoCatalogFoundError",
        module.py().get_type::<NoCatalogFoundError>(),
    )?;
    let parameters = new_submodule(&xosc, "parameters")?;
    parameters.add_class::<xosc_parameters::PyVersionBase>()?;
    xosc_distributions::register_parameters(&parameters)?;
    attach_submodule(&xosc, "parameters", &parameters)?;
    let exceptions = new_submodule(&xosc, "exceptions")?;
    exceptions.add(
        "OpenSCENARIOVersionError",
        module.py().get_type::<OpenSCENARIOVersionError>(),
    )?;
    exceptions.add(
        "XMLStructureError",
        module.py().get_type::<XMLStructureError>(),
    )?;
    exceptions.add(
        "NotEnoughInputArguments",
        module.py().get_type::<NotEnoughInputArguments>(),
    )?;
    exceptions.add(
        "ToManyOptionalArguments",
        module.py().get_type::<ToManyOptionalArguments>(),
    )?;
    exceptions.add(
        "NotAValidElement",
        module.py().get_type::<NotAValidElement>(),
    )?;
    exceptions.add(
        "NoActionsDefinedError",
        module.py().get_type::<NoActionsDefinedError>(),
    )?;
    exceptions.add(
        "NoCatalogFoundError",
        module.py().get_type::<NoCatalogFoundError>(),
    )?;
    attach_submodule(&xosc, "exceptions", &exceptions)?;
    let position = new_submodule(&xosc, "position")?;
    xosc_positions::register_module(&position)?;
    attach_submodule(&xosc, "position", &position)?;
    let enumerations = new_submodule(&xosc, "enumerations")?;
    enumerations.add("_MINOR_VERSION", 4i32)?;
    xosc_compat::register_enumerations(&enumerations)?;
    enumerations.add_class::<xosc_parameters::PyVersionBase>()?;
    enumerations.add_class::<xosc_parameters::PyParameterType>()?;
    enumerations.add_class::<xosc_parameters::PyRule>()?;
    enumerations.add_class::<xosc_entities::PyObjectType>()?;
    enumerations.add_class::<xosc_entities::PyRole>()?;
    enumerations.add_class::<xosc_entities::PyPedestrianCategory>()?;
    enumerations.add_class::<xosc_entities::PyMiscObjectCategory>()?;
    enumerations.add_class::<xosc_vehicles::PyVehicleCategory>()?;
    enumerations.add_class::<xosc_vehicles::PyControllerType>()?;
    enumerations.add_class::<xosc_motion::PyDynamicsDimension>()?;
    enumerations.add_class::<xosc_motion::PyDynamicsShapes>()?;
    enumerations.add_class::<xosc_motion::PyFollowingMode>()?;
    enumerations.add_class::<xosc_motion::PyReferenceContext>()?;
    enumerations.add_class::<xosc_positions::PyRouteStrategy>()?;
    enumerations.add_class::<xosc_positions::PyLaneLayerType>()?;
    enumerations.add_class::<xosc_triggers::PyConditionEdge>()?;
    enumerations.add_class::<xosc_triggers::PyTriggeringEntitiesRule>()?;
    enumerations.add_class::<xosc_triggers::PyRelativeDistanceType>()?;
    enumerations.add_class::<xosc_triggers::PyRoutingAlgorithm>()?;
    enumerations.add_class::<xosc_triggers::PyDirectionalDimension>()?;
    enumerations.add_class::<xosc_triggers::PyAngleType>()?;
    enumerations.add_class::<xosc_triggers::PyStoryboardElementType>()?;
    enumerations.add_class::<xosc_triggers::PyStoryboardElementState>()?;
    enumerations.add_class::<xosc_triggers::PyPriority>()?;
    enumerations.add_class::<xosc_triggers::PyCoordinateSystem>()?;
    xosc_actions::register_enumerations(&enumerations)?;
    attach_submodule(&xosc, "enumerations", &enumerations)?;
    let triggers = new_submodule(&xosc, "triggers")?;
    triggers.add_class::<xosc_parameters::PyVersionBase>()?;
    xosc_triggers::register_triggers(&triggers)?;
    attach_submodule(&xosc, "triggers", &triggers)?;
    let storyboard = new_submodule(&xosc, "storyboard")?;
    storyboard.add_class::<xosc_parameters::PyVersionBase>()?;
    xosc_storyboard::register_storyboard(&storyboard)?;
    attach_submodule(&xosc, "storyboard", &storyboard)?;
    let scenario = new_submodule(&xosc, "scenario")?;
    scenario.add_class::<xosc_parameters::PyVersionBase>()?;
    xosc_scenario::register(&scenario)?;
    attach_submodule(&xosc, "scenario", &scenario)?;
    let reader = new_submodule(&xosc, "xosc_reader")?;
    xosc_reader_binding::register(&reader)?;
    attach_submodule(&xosc, "xosc_reader", &reader)?;
    attach_submodule(module, "xosc", &xosc)?;
    let scenario_generator = new_submodule(module, "scenario_generator")?;
    scenario_generator_binding::register(&scenario_generator)?;
    attach_submodule(module, "scenario_generator", &scenario_generator)?;
    let xodr = new_submodule(module, "xodr")?;
    xodr.setattr("__path__", PyList::empty(module.py()))?;
    xodr.add(
        "NotSameAmountOfLanesError",
        module.py().get_type::<NotSameAmountOfLanesError>(),
    )?;
    xodr.add(
        "NotEnoughInputArguments",
        module.py().get_type::<NotEnoughInputArguments>(),
    )?;
    xodr.add(
        "ToManyOptionalArguments",
        module.py().get_type::<ToManyOptionalArguments>(),
    )?;
    xodr.add(
        "UndefinedRoadNetwork",
        module.py().get_type::<UndefinedRoadNetwork>(),
    )?;
    xodr.add(
        "RoadsAndLanesNotAdjusted",
        module.py().get_type::<RoadsAndLanesNotAdjusted>(),
    )?;
    xodr.add(
        "MixOfGeometryAddition",
        module.py().get_type::<MixOfGeometryAddition>(),
    )?;
    xodr.add(
        "GeneralIssueInputArguments",
        module.py().get_type::<GeneralIssueInputArguments>(),
    )?;
    xodr.add("IdAlreadyExists", module.py().get_type::<IdAlreadyExists>())?;
    xodr.add(
        "RemovedFunctionality",
        module.py().get_type::<RemovedFunctionality>(),
    )?;
    xodr.add(
        "MixingDrivingDirection",
        module.py().get_type::<MixingDrivingDirection>(),
    )?;
    xodr_enums::register(&xodr)?;
    xodr_utils::register(&xodr)?;
    xodr_geometry::register(&xodr)?;
    xodr_junction_creator::register(&xodr)?;
    xodr_lane::register(&xodr)?;
    xodr_lane_def::register(&xodr)?;
    xodr_elevation::register(&xodr)?;
    xodr_generators::register(&xodr)?;
    xodr_links::register(&xodr)?;
    xodr_road_linkers::register(&xodr)?;
    let xodr_junction_creator = new_submodule(&xodr, "junction_creator")?;
    xodr_junction_creator::register(&xodr_junction_creator)?;
    attach_submodule(&xodr, "junction_creator", &xodr_junction_creator)?;
    xodr_opendrive::register(&xodr)?;
    xodr_signals_objects::register(&xodr)?;
    let xodr_enumerations = new_submodule(&xodr, "enumerations")?;
    xodr_enums::register(&xodr_enumerations)?;
    attach_submodule(&xodr, "enumerations", &xodr_enumerations)?;
    let xodr_geometry = new_submodule(&xodr, "geometry")?;
    xodr_geometry::register(&xodr_geometry)?;
    attach_submodule(&xodr, "geometry", &xodr_geometry)?;
    let xodr_utils = new_submodule(&xodr, "utils")?;
    xodr_utils::register(&xodr_utils)?;
    attach_submodule(&xodr, "utils", &xodr_utils)?;
    let xodr_lane = new_submodule(&xodr, "lane")?;
    xodr_lane::register(&xodr_lane)?;
    attach_submodule(&xodr, "lane", &xodr_lane)?;
    let xodr_lane_def = new_submodule(&xodr, "lane_def")?;
    xodr_lane_def::register(&xodr_lane_def)?;
    attach_submodule(&xodr, "lane_def", &xodr_lane_def)?;
    let xodr_elevation = new_submodule(&xodr, "elevation")?;
    xodr_elevation::register(&xodr_elevation)?;
    attach_submodule(&xodr, "elevation", &xodr_elevation)?;
    let xodr_generators = new_submodule(&xodr, "generators")?;
    xodr_generators::register(&xodr_generators)?;
    attach_submodule(&xodr, "generators", &xodr_generators)?;
    let xodr_links = new_submodule(&xodr, "links")?;
    xodr_links::register(&xodr_links)?;
    xodr_lane::register_lane_linker(&xodr_links)?;
    attach_submodule(&xodr, "links", &xodr_links)?;
    let xodr_road_linkers = new_submodule(&xodr, "road_linkers")?;
    xodr_road_linkers::register(&xodr_road_linkers)?;
    attach_submodule(&xodr, "road_linkers", &xodr_road_linkers)?;
    let xodr_opendrive = new_submodule(&xodr, "opendrive")?;
    xodr_opendrive::register(&xodr_opendrive)?;
    attach_submodule(&xodr, "opendrive", &xodr_opendrive)?;
    let xodr_signals_objects = new_submodule(&xodr, "signals_objects")?;
    xodr_signals_objects::register(&xodr_signals_objects)?;
    attach_submodule(&xodr, "signals_objects", &xodr_signals_objects)?;
    let xodr_exceptions = new_submodule(&xodr, "exceptions")?;
    xodr_exceptions.add(
        "NotEnoughInputArguments",
        module.py().get_type::<NotEnoughInputArguments>(),
    )?;
    xodr_exceptions.add(
        "ToManyOptionalArguments",
        module.py().get_type::<ToManyOptionalArguments>(),
    )?;
    xodr_exceptions.add(
        "NotAValidElement",
        module.py().get_type::<NotAValidElement>(),
    )?;
    xodr_exceptions.add(
        "NotSameAmountOfLanesError",
        module.py().get_type::<NotSameAmountOfLanesError>(),
    )?;
    xodr_exceptions.add(
        "UndefinedRoadNetwork",
        module.py().get_type::<UndefinedRoadNetwork>(),
    )?;
    xodr_exceptions.add(
        "RoadsAndLanesNotAdjusted",
        module.py().get_type::<RoadsAndLanesNotAdjusted>(),
    )?;
    xodr_exceptions.add(
        "MixOfGeometryAddition",
        module.py().get_type::<MixOfGeometryAddition>(),
    )?;
    xodr_exceptions.add(
        "GeneralIssueInputArguments",
        module.py().get_type::<GeneralIssueInputArguments>(),
    )?;
    xodr_exceptions.add("IdAlreadyExists", module.py().get_type::<IdAlreadyExists>())?;
    xodr_exceptions.add(
        "RemovedFunctionality",
        module.py().get_type::<RemovedFunctionality>(),
    )?;
    xodr_exceptions.add(
        "MixingDrivingDirection",
        module.py().get_type::<MixingDrivingDirection>(),
    )?;
    attach_submodule(&xodr, "exceptions", &xodr_exceptions)?;
    attach_submodule(module, "xodr", &xodr)?;
    Ok(())
}
