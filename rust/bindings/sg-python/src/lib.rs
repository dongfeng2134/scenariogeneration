//! PyO3 front door for `sg-engine`.
//!
//! The initial slice preserves the commonly used `FileHeader` construction,
//! `ElementTree`, and `OpenSCENARIOVersionError` behavior while keeping all
//! domain logic in `sg-engine`.

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};
use sg_engine::xosc::{FileHeader, License, OpenScenarioVersion, Properties};
use sg_engine::{Error, ErrorCode};

create_exception!(
    sg_python,
    OpenSCENARIOVersionError,
    PyException,
    "The requested OpenSCENARIO version does not support the requested feature."
);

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
    inner: Properties,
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
            .to_xml(OpenScenarioVersion::latest())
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
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        FileHeader::parse_xml(&xml)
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
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| {
                self.inner.author() == other.inner.author()
                    && self.inner.description() == other.inner.description()
                    && self.inner.version().minor() == other.inner.version().minor()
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

fn xml_to_element<'py>(py: Python<'py>, xml: &str) -> PyResult<Bound<'py, PyAny>> {
    py.import("xml.etree.ElementTree")?
        .call_method1("fromstring", (xml,))
}

fn element_to_xml(element: &Bound<'_, PyAny>) -> PyResult<String> {
    element
        .py()
        .import("xml.etree.ElementTree")?
        .call_method1("tostring", (element, "unicode"))?
        .extract()
}

fn map_engine_error(error: Error) -> PyErr {
    let message = error.message().to_owned();
    match error.code() {
        ErrorCode::VersionFeature => OpenSCENARIOVersionError::new_err(message),
        ErrorCode::MissingAttribute => PyKeyError::new_err(message),
        ErrorCode::Xml | ErrorCode::InvalidAttribute => PyValueError::new_err(message),
    }
}

#[pymodule]
fn sg_python(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyFileHeader>()?;
    module.add_class::<PyLicense>()?;
    module.add_class::<PyProperties>()?;
    module.add(
        "OpenSCENARIOVersionError",
        module.py().get_type::<OpenSCENARIOVersionError>(),
    )?;

    let xosc = PyModule::new(module.py(), "sg_python.xosc")?;
    xosc.add_class::<PyFileHeader>()?;
    xosc.add_class::<PyLicense>()?;
    xosc.add_class::<PyProperties>()?;
    xosc.add(
        "OpenSCENARIOVersionError",
        module.py().get_type::<OpenSCENARIOVersionError>(),
    )?;
    module.add_submodule(&xosc)?;
    Ok(())
}
