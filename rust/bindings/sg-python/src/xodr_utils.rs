use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};
use sg_engine::xodr::{DataQuality, UserData};

use crate::xodr_common::{
    attributes_to_py, python_element_to_xml_element, write_xml_element, xml_element_to_py,
};
use crate::xodr_enums::{raw_data_post_processing_from_any, raw_data_source_from_any};

#[pyclass(name = "UserData", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyUserData {
    pub(crate) inner: UserData,
}

#[pymethods]
impl PyUserData {
    #[new]
    #[pyo3(signature = (code, value=None))]
    fn new(code: String, value: Option<String>) -> Self {
        let value = value.map(Some);
        Self {
            inner: match value {
                Some(value) => UserData::new(code, value),
                None => UserData::new(code, Option::<String>::None),
            },
        }
    }

    fn add_userdata_content(&mut self, content: &Bound<'_, PyAny>) -> PyResult<()> {
        self.inner
            .add_content(python_element_to_xml_element(content)?);
        Ok(())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let mut attributes = vec![("code".to_owned(), self.inner.code().to_owned())];
        if let Some(value) = self.inner.value() {
            attributes.push(("value".to_owned(), value.to_owned()));
        }
        attributes_to_py(py, &attributes)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(&self.inner.to_element(), &filename, prettyprint)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "DataQuality", module = "scenariogeneration.xodr")]
#[derive(Clone)]
pub(crate) struct PyDataQuality {
    pub(crate) inner: DataQuality,
}

#[pymethods]
impl PyDataQuality {
    #[new]
    fn new() -> Self {
        Self {
            inner: DataQuality::new(),
        }
    }

    #[pyo3(signature = (date, post_processing, source, post_processing_comment=None, source_comment=None))]
    fn add_raw_data_info(
        &mut self,
        date: String,
        post_processing: &Bound<'_, PyAny>,
        source: &Bound<'_, PyAny>,
        post_processing_comment: Option<String>,
        source_comment: Option<String>,
    ) -> PyResult<()> {
        self.inner.add_raw_data_info(
            date,
            raw_data_post_processing_from_any(post_processing)?,
            raw_data_source_from_any(source)?,
            post_processing_comment,
            source_comment,
        );
        Ok(())
    }

    fn add_error(&mut self, xy_abs: f64, xy_rel: f64, z_abs: f64, z_rel: f64) {
        self.inner.add_error(xy_abs, xy_rel, z_abs, z_rel);
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        xml_element_to_py(py, &self.inner.to_element())
    }

    #[pyo3(signature = (filename, prettyprint=true))]
    fn write_xml(&self, filename: String, prettyprint: bool) -> PyResult<()> {
        write_xml_element(&self.inner.to_element(), &filename, prettyprint)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyfunction]
fn wrap_pi(angle: f64) -> f64 {
    sg_engine::xodr::wrap_pi(angle)
}

#[pyfunction]
#[pyo3(name = "get_coeffs_for_poly3")]
fn get_coeffs_for_poly3(
    length: f64,
    lane_offset: f64,
    zero_start: bool,
    lane_width_end: Option<f64>,
) -> (f64, f64, f64, f64) {
    sg_engine::xodr::coeffs_for_poly3(length, lane_offset, zero_start, lane_width_end)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyUserData>()?;
    module.add_class::<PyDataQuality>()?;
    module.add_function(wrap_pyfunction!(wrap_pi, module)?)?;
    module.add_function(wrap_pyfunction!(get_coeffs_for_poly3, module)?)?;
    Ok(())
}
