use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::{element_to_xml, map_engine_error};

fn element_xml(element: &Bound<'_, PyAny>) -> PyResult<String> {
    if element.hasattr("get_element")? {
        let produced = element.call_method0("get_element")?;
        element_to_xml(&produced)
    } else {
        element_to_xml(element)
    }
}

#[pyfunction]
#[pyo3(signature = (element, encoding=None, xml_declaration=true))]
pub(crate) fn prettify<'py>(
    py: Python<'py>,
    element: &Bound<'_, PyAny>,
    encoding: Option<&str>,
    xml_declaration: bool,
) -> PyResult<Bound<'py, PyBytes>> {
    let xml = element_xml(element)?;
    let rendered =
        sg_engine::format::pretty_xml(&xml, xml_declaration).map_err(map_engine_error)?;
    let encoding = encoding.unwrap_or("utf-8");
    if encoding.eq_ignore_ascii_case("utf-8") || encoding.eq_ignore_ascii_case("utf8") {
        Ok(PyBytes::new(py, rendered.as_bytes()))
    } else {
        let encoded = py
            .import("builtins")?
            .getattr("str")?
            .call1((rendered,))?
            .call_method1("encode", (encoding,))?;
        Ok(encoded.cast::<PyBytes>()?.clone())
    }
}

#[pyfunction]
#[pyo3(signature = (element, encoding=None))]
pub(crate) fn prettyprint(
    py: Python<'_>,
    element: &Bound<'_, PyAny>,
    encoding: Option<&str>,
) -> PyResult<()> {
    let bytes = prettify(py, element, encoding, true)?;
    py.import("builtins")?.call_method1("print", (bytes,))?;
    Ok(())
}

#[pyfunction]
#[pyo3(name = "printToFile", signature = (element, filename, prettyprint=true, encoding="utf-8"))]
pub(crate) fn print_to_file(
    element: &Bound<'_, PyAny>,
    filename: &str,
    prettyprint: bool,
    encoding: &str,
) -> PyResult<()> {
    if !encoding.eq_ignore_ascii_case("utf-8") && !encoding.eq_ignore_ascii_case("utf8") {
        return Err(pyo3::exceptions::PyValueError::new_err(
            "only utf-8 encoding is supported by the Rust implementation",
        ));
    }
    let xml = element_xml(element)?;
    sg_engine::format::write_xml(&xml, filename, prettyprint, true).map_err(map_engine_error)
}

#[pyfunction]
pub(crate) fn enum2str(value: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(value
        .getattr("name")?
        .extract::<String>()?
        .replace('_', " "))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(prettify, module)?)?;
    module.add_function(wrap_pyfunction!(prettyprint, module)?)?;
    module.add_function(wrap_pyfunction!(print_to_file, module)?)?;
    module.add_function(wrap_pyfunction!(enum2str, module)?)?;
    Ok(())
}
