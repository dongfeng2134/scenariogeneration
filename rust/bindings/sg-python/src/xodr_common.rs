use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xodr::XmlElement;

use crate::{element_to_xml, map_engine_error, xml_to_element};

pub(crate) fn xml_element_to_py<'py>(
    py: Python<'py>,
    element: &XmlElement,
) -> PyResult<Bound<'py, PyAny>> {
    xml_to_element(py, &element.to_xml().map_err(map_engine_error)?)
}

pub(crate) fn python_element_to_xml_element(element: &Bound<'_, PyAny>) -> PyResult<XmlElement> {
    let xml = element_to_xml(element)?;
    XmlElement::parse_xml(&xml).map_err(map_engine_error)
}

pub(crate) fn attributes_to_py<'py>(
    py: Python<'py>,
    attributes: &[(String, String)],
) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    for (name, value) in attributes {
        dict.set_item(name, value)?;
    }
    Ok(dict)
}

pub(crate) fn write_xml_element(
    element: &XmlElement,
    filename: &str,
    prettyprint: bool,
) -> PyResult<()> {
    let xml = element.to_xml().map_err(map_engine_error)?;
    sg_engine::format::write_xml(&xml, filename, prettyprint, true).map_err(map_engine_error)
}

pub(crate) fn path_from_any(value: &Bound<'_, PyAny>) -> PyResult<String> {
    let os = value.py().import("os")?;
    os.call_method1("fspath", (value,))?.extract::<String>()
}

#[macro_export]
macro_rules! impl_xodr_xml_methods {
    ($py:ty, $core:ty, $element:expr, $eq:expr) => {
        #[pymethods]
        impl $py {
            fn get_element<'py>(
                &self,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::PyAny>> {
                let element: ::sg_engine::xodr::XmlElement =
                    ($element)(&self.inner).map_err($crate::map_engine_error)?;
                $crate::xodr_common::xml_element_to_py(py, &element)
            }

            fn get_attributes<'py>(
                &self,
                py: ::pyo3::Python<'py>,
            ) -> ::pyo3::PyResult<::pyo3::Bound<'py, ::pyo3::types::PyDict>> {
                let element: ::sg_engine::xodr::XmlElement =
                    ($element)(&self.inner).map_err($crate::map_engine_error)?;
                $crate::xodr_common::attributes_to_py(py, element.attributes())
            }

            #[pyo3(signature = (filename, prettyprint=true))]
            fn write_xml(
                &self,
                filename: &::pyo3::Bound<'_, ::pyo3::PyAny>,
                prettyprint: bool,
            ) -> ::pyo3::PyResult<()> {
                let element: ::sg_engine::xodr::XmlElement =
                    ($element)(&self.inner).map_err($crate::map_engine_error)?;
                let filename = $crate::xodr_common::path_from_any(filename)?;
                $crate::xodr_common::write_xml_element(&element, &filename, prettyprint)
            }

            fn __eq__(&self, other: &::pyo3::Bound<'_, ::pyo3::PyAny>) -> bool {
                other
                    .extract::<::pyo3::PyRef<'_, Self>>()
                    .map(|other| ($eq)(&self.inner, &other.inner))
                    .unwrap_or(false)
            }
        }
    };
}

#[macro_export]
macro_rules! impl_xodr_base_methods {
    ($py:ty) => {
        #[pymethods]
        impl $py {
            fn add_userdata(
                &mut self,
                userdata: &::pyo3::Bound<'_, ::pyo3::PyAny>,
            ) -> ::pyo3::PyResult<()> {
                let userdata = userdata
                    .extract::<::pyo3::PyRef<'_, $crate::xodr_utils::PyUserData>>()
                    .map_err(|_| {
                        ::pyo3::exceptions::PyTypeError::new_err(
                            "userdata is not of type UserData.",
                        )
                    })?;
                self.inner.base_mut().add_userdata(userdata.inner.clone());
                Ok(())
            }

            fn add_dataquality(
                &mut self,
                dataquality: &::pyo3::Bound<'_, ::pyo3::PyAny>,
            ) -> ::pyo3::PyResult<()> {
                let dataquality = dataquality
                    .extract::<::pyo3::PyRef<'_, $crate::xodr_utils::PyDataQuality>>()
                    .map_err(|_| {
                        ::pyo3::exceptions::PyTypeError::new_err(
                            "dataquality is not of type DataQuality.",
                        )
                    })?;
                self.inner
                    .base_mut()
                    .add_dataquality(dataquality.inner.clone());
                Ok(())
            }
        }
    };
}
