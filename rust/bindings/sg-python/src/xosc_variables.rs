use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::{Variable, VariableDeclarations};

use crate::state;
use crate::xosc_parameters::{
    attributes_to_dict, emit_warnings, parameter_type_from_any, python_string,
};
use crate::{element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "Variable", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVariable {
    inner: Variable,
}

#[pymethods]
impl PyVariable {
    #[new]
    fn new(
        name: String,
        variable_type: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let variable_type = parameter_type_from_any(variable_type)?;
        let value = python_string(value)?;
        Ok(Self {
            inner: Variable::new(name, variable_type, value),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Variable::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let rendered = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, rendered.warnings())?;
        attributes_to_dict(py, rendered.attributes())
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

    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }
}

#[pyclass(name = "VariableDeclarations", module = "scenariogeneration.xosc")]
pub(crate) struct PyVariableDeclarations {
    pub(crate) inner: VariableDeclarations,
}

impl PyVariableDeclarations {
    pub(crate) fn from_inner(inner: VariableDeclarations) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyVariableDeclarations {
    #[new]
    fn new() -> Self {
        Self {
            inner: VariableDeclarations::new(),
        }
    }

    fn add_variable<'py>(
        slf: &Bound<'py, Self>,
        variable: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(variable) = variable.extract::<PyRef<'_, PyVariable>>() else {
            return Err(PyTypeError::new_err(
                "variable input is not of type Variable",
            ));
        };
        slf.borrow_mut().inner.add_variable(variable.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        VariableDeclarations::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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

impl_sg_version_methods!(PyVariable, PyVariableDeclarations);
