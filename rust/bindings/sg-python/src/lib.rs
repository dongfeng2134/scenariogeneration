//! PyO3 front door for `sg-engine`.
//!
//! The initial slice preserves the commonly used `FileHeader` construction,
//! `ElementTree`, and `OpenSCENARIOVersionError` behavior while keeping all
//! domain logic in `sg-engine`.

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyKeyError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};
use sg_engine::xosc::{FileHeader, License, OpenScenarioVersion, Properties};
use sg_engine::{CompatibilityProfile, Error, ErrorCode, ErrorDetail};

mod state;
mod xosc_entities;
mod xosc_motion;
mod xosc_parameters;
mod xosc_positions;
mod xosc_traffic;
mod xosc_variables;
mod xosc_vehicles;

create_exception!(
    sg_python,
    OpenSCENARIOVersionError,
    PyException,
    "The requested OpenSCENARIO version does not support the requested feature."
);

create_exception!(
    sg_python,
    XMLStructureError,
    PyException,
    "Required XML structure is missing."
);

create_exception!(sg_python, NotEnoughInputArguments, PyException);
create_exception!(sg_python, ToManyOptionalArguments, PyException);
create_exception!(sg_python, NotAValidElement, PyException);
create_exception!(sg_python, NoActionsDefinedError, PyException);
create_exception!(sg_python, NoCatalogFoundError, PyException);

#[pyclass(name = "License", module = "sg_python.xosc")]
struct PyLicense {
    inner: License,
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

#[pyclass(name = "Properties", module = "sg_python.xosc")]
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

#[pyclass(name = "FileHeader", module = "sg_python.xosc")]
struct PyFileHeader {
    inner: FileHeader,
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

#[pymodule]
fn sg_python(module: &Bound<'_, PyModule>) -> PyResult<()> {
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

    let xosc = PyModule::new(module.py(), "sg_python.xosc")?;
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
    module.add_submodule(&xosc)?;
    Ok(())
}
