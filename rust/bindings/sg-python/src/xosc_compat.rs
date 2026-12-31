use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyType};

use crate::OpenSCENARIOVersionError;
use crate::state;
use crate::xosc_parameters::enum_fallback_type_error;

#[pyclass(name = "_OscEnum", module = "scenariogeneration.xosc.enumerations")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyOscEnum {
    classname: String,
    name: String,
    min_minor: i32,
    max_minor: i32,
    replacement: Option<String>,
}

#[pymethods]
impl PyOscEnum {
    #[new]
    #[pyo3(signature = (classname, name, min_minor_version=0, max_minor_version=4, replacement=None))]
    fn new(
        classname: String,
        name: String,
        min_minor_version: i32,
        max_minor_version: i32,
        replacement: Option<String>,
    ) -> Self {
        Self {
            classname,
            name,
            min_minor: min_minor_version,
            max_minor: max_minor_version,
            replacement,
        }
    }

    fn get_name(&self, py: Python<'_>) -> PyResult<String> {
        let version = state::current_version();
        if version.minor() < self.min_minor {
            return Err(OpenSCENARIOVersionError::new_err(format!(
                "{}.{} is not part of OpenSCENARIO V{}.{}, was introduced in V{}.{}",
                self.classname,
                self.name,
                version.major(),
                version.minor(),
                version.major(),
                self.min_minor
            )));
        }
        if version.minor() > self.max_minor {
            let message = format!(
                "{}.{} is not part of OpenSCENARIO V{}.{}, was deprecated in V{}.{}",
                self.classname,
                self.name,
                version.major(),
                version.minor(),
                version.major(),
                self.max_minor
            );
            if let Some(replacement) = &self.replacement {
                py.import("warnings")?.call_method1(
                    "warn",
                    (format!("{message} and replaced with: {replacement}"),),
                )?;
            } else {
                return Err(OpenSCENARIOVersionError::new_err(message));
            }
        }
        Ok(self.name.clone())
    }

    fn __str__(&self) -> &str {
        &self.name
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| *self == *other)
            .unwrap_or(false)
    }
}

impl_sg_version_methods!(PyOscEnum);

#[pyfunction]
pub(crate) fn convert_float(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if value.is_none() {
        return Ok(py.None());
    }
    if let Ok(value) = value.extract::<String>() {
        if value.starts_with('$') {
            return value.into_py_any(py);
        }
        return value
            .parse::<f64>()
            .map_err(|_| {
                PyValueError::new_err(format!(
                    "{value} is not a valid type of float input to openscenario, \
                     if a string is used as a float value (parameter or expression), \
                     it should have a $ as the first char.."
                ))
            })
            .and_then(|value| value.into_py_any(py));
    }
    if let Ok(value) = value.extract::<f64>() {
        return value.into_py_any(py);
    }
    if value.is_instance_of::<PyBool>() {
        let value = value.extract::<bool>()?;
        return (if value { 1.0 } else { 0.0 }).into_py_any(py);
    }
    Err(PyValueError::new_err(format!(
        "{} is not a valid type of float input to openscenario",
        value.str()?
    )))
}

#[pyfunction]
pub(crate) fn convert_int(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if value.is_none() {
        return Ok(py.None());
    }
    if let Ok(value) = value.extract::<String>() {
        if value.starts_with('$') {
            return value.into_py_any(py);
        }
        return value
            .parse::<i64>()
            .map_err(|_| {
                PyValueError::new_err(format!(
                    "{value} is not a valid type of int input to openscenario, \
                     if a string is used as a int value (parameter or expression), \
                     it should have a $ as the first char."
                ))
            })
            .and_then(|value| value.into_py_any(py));
    }
    if let Ok(value) = value.extract::<i64>() {
        return value.into_py_any(py);
    }
    if let Ok(value) = value.extract::<f64>() {
        return (value.trunc() as i64).into_py_any(py);
    }
    Err(PyValueError::new_err(format!(
        "{} is not a valid type of int input to openscenario",
        value.str()?
    )))
}

#[pyfunction]
pub(crate) fn convert_bool(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    if let Ok(value) = value.extract::<String>() {
        if value.starts_with('$') {
            return value.into_py_any(py);
        }
        return match value.to_ascii_lowercase().as_str() {
            "true" | "1" => true.into_py_any(py),
            "false" | "0" => false.into_py_any(py),
            _ => Err(PyValueError::new_err(format!(
                "{value} is not a valid type of boolean input to openscenario, \
                 if a string is used as a boolean value (parameter or expression), \
                 it should have a $ as the first char.."
            ))),
        };
    }
    value.is_truthy()?.into_py_any(py)
}

#[pyfunction]
#[pyo3(signature = (value, enumtype, none_ok=false))]
pub(crate) fn convert_enum(
    py: Python<'_>,
    value: &Bound<'_, PyAny>,
    enumtype: &Bound<'_, PyAny>,
    none_ok: bool,
) -> PyResult<Py<PyAny>> {
    let ty = enumtype.cast::<PyType>()?;
    let enum_name = ty.getattr("__name__")?.extract::<String>()?;
    if value.is_none() {
        if none_ok {
            return Ok(py.None());
        }
        return Err(PyTypeError::new_err(format!(
            "None value not a valid option for: {enumtype}"
        )));
    }

    if value.is_instance(ty)? {
        return Ok(value.clone().unbind());
    }

    if let Ok(text) = value.extract::<String>() {
        if text.starts_with('$') {
            return Ok(Py::new(
                py,
                PyOscEnum {
                    classname: enum_name,
                    name: text,
                    min_minor: 0,
                    max_minor: 4,
                    replacement: None,
                },
            )?
            .into_any());
        }
        let dictionary = ty.getattr("__dict__")?;
        for key in dictionary.call_method0("keys")?.try_iter()? {
            let key = key?.extract::<String>()?;
            let candidate = ty.getattr(key.as_str())?;
            if candidate.is_instance(ty)? && candidate.str()?.extract::<String>()? == text {
                return Ok(candidate.unbind());
            }
        }
        return Err(PyValueError::new_err(format!(
            "{text} is not a valid string input for Enumeration type \
             <class 'scenariogeneration.xosc.enumerations.{enum_name}'>"
        )));
    }

    enum_fallback_type_error(value, &enum_name)
}

#[pyfunction]
pub(crate) fn get_bool_string(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<String>()
        && value.starts_with('$')
    {
        return Ok(value);
    }
    Ok(if value.is_truthy()? { "true" } else { "false" }.to_owned())
}

#[pyfunction]
fn find_mandatory_field(element: &Bound<'_, PyAny>, key: &str) -> PyResult<Py<PyAny>> {
    let found = element.call_method1("find", (key,))?;
    if found.is_none() {
        let tag = element.getattr("tag")?.extract::<String>()?;
        return Err(crate::XMLStructureError::new_err(format!(
            "Mandatory field {key} not found in {tag}"
        )));
    }
    Ok(found.unbind())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(convert_float, module)?)?;
    module.add_function(wrap_pyfunction!(convert_int, module)?)?;
    module.add_function(wrap_pyfunction!(convert_bool, module)?)?;
    module.add_function(wrap_pyfunction!(convert_enum, module)?)?;
    module.add_function(wrap_pyfunction!(get_bool_string, module)?)?;
    module.add_function(wrap_pyfunction!(find_mandatory_field, module)?)?;
    Ok(())
}

pub(crate) fn register_enumerations(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyOscEnum>()?;
    Ok(())
}
