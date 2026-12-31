use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict};
use sg_engine::xosc::{
    Parameter, ParameterDeclarations, ParameterType, Rule, ValueConstraint, ValueConstraintGroup,
    Warning,
};

use crate::state;
use crate::{element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "VersionBase", module = "scenariogeneration.xosc")]
pub(crate) struct PyVersionBase;

#[pymethods]
impl PyVersionBase {
    #[classattr]
    fn version_major() -> i32 {
        1
    }

    #[classattr]
    fn version_minor() -> i32 {
        4
    }

    #[new]
    fn new() -> Self {
        Self
    }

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

#[pyclass(name = "ParameterType", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameterType {
    inner: ParameterType,
}

#[pymethods]
impl PyParameterType {
    #[classattr]
    fn integer() -> Self {
        Self {
            inner: ParameterType::integer(),
        }
    }

    #[classattr]
    fn int() -> Self {
        Self {
            inner: ParameterType::int(),
        }
    }

    #[classattr]
    fn double() -> Self {
        Self {
            inner: ParameterType::double(),
        }
    }

    #[classattr]
    fn string() -> Self {
        Self {
            inner: ParameterType::string(),
        }
    }

    #[classattr]
    #[pyo3(name = "unsignedInt")]
    fn unsigned_int() -> Self {
        Self {
            inner: ParameterType::unsigned_int(),
        }
    }

    #[classattr]
    #[pyo3(name = "unsignedShort")]
    fn unsigned_short() -> Self {
        Self {
            inner: ParameterType::unsigned_short(),
        }
    }

    #[classattr]
    fn boolean() -> Self {
        Self {
            inner: ParameterType::boolean(),
        }
    }

    #[classattr]
    #[pyo3(name = "dateTime")]
    fn date_time() -> Self {
        Self {
            inner: ParameterType::date_time(),
        }
    }

    fn get_name(&self, py: Python<'_>) -> PyResult<String> {
        let (name, warnings) = self
            .inner
            .wire_name(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        Ok(name.to_owned())
    }

    fn __str__(&self) -> String {
        self.inner.raw_name().to_owned()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Rule", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRule {
    inner: Rule,
}

#[pymethods]
impl PyRule {
    #[classattr]
    #[pyo3(name = "greaterThan")]
    fn greater_than() -> Self {
        Self {
            inner: Rule::greater_than(),
        }
    }

    #[classattr]
    #[pyo3(name = "lessThan")]
    fn less_than() -> Self {
        Self {
            inner: Rule::less_than(),
        }
    }

    #[classattr]
    #[pyo3(name = "equalTo")]
    fn equal_to() -> Self {
        Self {
            inner: Rule::equal_to(),
        }
    }

    #[classattr]
    #[pyo3(name = "greaterOrEqual")]
    fn greater_or_equal() -> Self {
        Self {
            inner: Rule::greater_or_equal(),
        }
    }

    #[classattr]
    #[pyo3(name = "lessOrEqual")]
    fn less_or_equal() -> Self {
        Self {
            inner: Rule::less_or_equal(),
        }
    }

    #[classattr]
    #[pyo3(name = "notEqualTo")]
    fn not_equal_to() -> Self {
        Self {
            inner: Rule::not_equal_to(),
        }
    }

    fn get_name(&self, py: Python<'_>) -> PyResult<String> {
        let (name, warnings) = self
            .inner
            .wire_name(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        Ok(name.to_owned())
    }

    fn __str__(&self) -> String {
        self.inner.raw_name().to_owned()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "ValueConstraint", module = "scenariogeneration.xosc")]
pub(crate) struct PyValueConstraint {
    inner: ValueConstraint,
}

#[pymethods]
impl PyValueConstraint {
    #[new]
    fn new(rule: &Bound<'_, PyAny>, value: &Bound<'_, PyAny>) -> PyResult<Self> {
        let rule = rule_from_any(rule)?;
        let value = python_string(value)?;
        Ok(Self {
            inner: ValueConstraint::new(rule, value),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ValueConstraint::parse_xml(&xml)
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
    fn rule(&self) -> PyRule {
        PyRule {
            inner: self.inner.rule().clone(),
        }
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }
}

#[pyclass(name = "ValueConstraintGroup", module = "scenariogeneration.xosc")]
pub(crate) struct PyValueConstraintGroup {
    inner: ValueConstraintGroup,
}

#[pymethods]
impl PyValueConstraintGroup {
    #[new]
    fn new() -> Self {
        Self {
            inner: ValueConstraintGroup::new(),
        }
    }

    fn add_value_constraint<'py>(
        slf: &Bound<'py, Self>,
        value_constraint: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(constraint) = value_constraint.extract::<PyRef<'_, PyValueConstraint>>() else {
            return Err(PyTypeError::new_err(
                "value_conatraint input is not of type ValueConstraint",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_value_constraint(constraint.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ValueConstraintGroup::parse_xml(&xml)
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

#[pyclass(name = "Parameter", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameter {
    pub(crate) inner: Parameter,
}

#[pymethods]
impl PyParameter {
    #[new]
    fn new(
        name: String,
        parameter_type: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let parameter_type = parameter_type_from_any(parameter_type)?;
        let value = parameter_value_string(value)?;
        Ok(Self {
            inner: Parameter::new(name, parameter_type, value),
        })
    }

    fn add_value_constraint_group<'py>(
        slf: &Bound<'py, Self>,
        constraint_group: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(group) = constraint_group.extract::<PyRef<'_, PyValueConstraintGroup>>() else {
            return Err(PyTypeError::new_err(
                "value_conatraint input is not of type ValueConstraintGroup",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_value_constraint_group(group.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Parameter::parse_xml(&xml)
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

#[pyclass(name = "ParameterDeclarations", module = "scenariogeneration.xosc")]
pub(crate) struct PyParameterDeclarations {
    pub(crate) inner: ParameterDeclarations,
}

impl PyParameterDeclarations {
    pub(crate) fn from_inner(inner: ParameterDeclarations) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyParameterDeclarations {
    #[new]
    fn new() -> Self {
        Self {
            inner: ParameterDeclarations::new(),
        }
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(parameter) = parameter.extract::<PyRef<'_, PyParameter>>() else {
            return Err(PyTypeError::new_err(
                "parameter input is not of type Parameter",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ParameterDeclarations::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let rendered = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        match rendered {
            Some(rendered) => {
                emit_warnings(py, rendered.warnings())?;
                Ok(Some(xml_to_element(py, rendered.xml())?))
            }
            None => Ok(None),
        }
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn parameters(&self) -> Vec<PyParameter> {
        self.inner
            .parameters()
            .iter()
            .cloned()
            .map(|inner| PyParameter { inner })
            .collect()
    }
}

pub(crate) fn parameter_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<ParameterType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyParameterType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ParameterType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ParameterType")
}

pub(crate) fn rule_from_any(value: &Bound<'_, PyAny>) -> PyResult<Rule> {
    if let Ok(value) = value.extract::<PyRef<'_, PyRule>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return Rule::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "Rule")
}

pub(crate) fn enum_fallback_type_error<T>(
    value: &Bound<'_, PyAny>,
    enum_name: &str,
) -> PyResult<T> {
    if value.is_none() {
        return Err(PyTypeError::new_err(format!(
            "None value not a valid option for: \
             <class 'scenariogeneration.xosc.enumerations.{enum_name}'>"
        )));
    }
    Err(PyTypeError::new_err(format!(
        "{} is not of a valid enumeration or str type.",
        python_string(value)?
    )))
}

fn parameter_value_string(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if value.is_instance_of::<PyBool>() {
        let value = value.extract::<bool>()?;
        return Ok(if value { "true" } else { "false" }.to_owned());
    }
    python_string(value)
}

pub(crate) fn python_string(value: &Bound<'_, PyAny>) -> PyResult<String> {
    value.str()?.extract()
}

pub(crate) fn attributes_to_dict<'py>(
    py: Python<'py>,
    attributes: &[(String, String)],
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    for (name, value) in attributes {
        dict.set_item(name, value)?;
    }
    Ok(dict)
}

pub(crate) fn emit_warnings(py: Python<'_>, warnings: &[Warning]) -> PyResult<()> {
    if warnings.is_empty() {
        return Ok(());
    }
    let module = py.import("warnings")?;
    for warning in warnings {
        module.call_method1("warn", (warning.message(),))?;
    }
    Ok(())
}

impl_sg_version_methods!(
    PyParameterType,
    PyRule,
    PyValueConstraint,
    PyValueConstraintGroup,
    PyParameter,
    PyParameterDeclarations,
);
