use pyo3::exceptions::{PyKeyError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sg_engine::xosc::{Axle, Axles, Entity, EntityRef, NumericValue, ObjectType};

use crate::state;
use crate::xosc_parameters::{
    attributes_to_dict, emit_warnings, enum_fallback_type_error, python_string,
};
use crate::{element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "ObjectType", module = "sg_python.xosc")]
#[derive(Clone)]
pub(crate) struct PyObjectType {
    inner: ObjectType,
}

#[pymethods]
impl PyObjectType {
    #[classattr]
    fn pedestrian() -> Self {
        Self {
            inner: ObjectType::pedestrian(),
        }
    }

    #[classattr]
    fn vehicle() -> Self {
        Self {
            inner: ObjectType::vehicle(),
        }
    }

    #[classattr]
    fn miscellaneous() -> Self {
        Self {
            inner: ObjectType::miscellaneous(),
        }
    }

    #[classattr]
    fn external() -> Self {
        Self {
            inner: ObjectType::external(),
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

#[pyclass(name = "Axle", module = "sg_python.xosc")]
#[derive(Clone)]
pub(crate) struct PyAxle {
    inner: Axle,
}

#[pymethods]
impl PyAxle {
    #[new]
    fn new(
        maxsteer: &Bound<'_, PyAny>,
        wheeldia: &Bound<'_, PyAny>,
        track_width: &Bound<'_, PyAny>,
        xpos: &Bound<'_, PyAny>,
        zpos: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Axle::new(
                numeric_from_any(maxsteer)?,
                numeric_from_any(wheeldia)?,
                numeric_from_any(track_width)?,
                numeric_from_any(xpos)?,
                numeric_from_any(zpos)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Axle::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    #[pyo3(signature = (elementname="AdditionalAxle"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml_named(elementname)
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Axles", module = "sg_python.xosc")]
pub(crate) struct PyAxles {
    inner: Axles,
}

#[pymethods]
impl PyAxles {
    #[new]
    fn new(frontaxle: Option<&Bound<'_, PyAny>>, rearaxle: &Bound<'_, PyAny>) -> PyResult<Self> {
        let front_axle = match frontaxle {
            Some(value) if value.is_truthy()? => Some(
                value
                    .extract::<PyRef<'_, PyAxle>>()
                    .map_err(|_| PyTypeError::new_err("frontaxle input is not of type Axle"))?
                    .inner
                    .clone(),
            ),
            _ => None,
        };
        let rear_axle = rearaxle
            .extract::<PyRef<'_, PyAxle>>()
            .map_err(|_| PyTypeError::new_err("rearaxle input is not of type Axle"))?
            .inner
            .clone();
        Ok(Self {
            inner: Axles::new(front_axle, rear_axle),
        })
    }

    fn add_axle<'py>(
        slf: &Bound<'py, Self>,
        axle: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(axle) = axle.extract::<PyRef<'_, PyAxle>>() else {
            return Err(PyTypeError::new_err("axle input is not of type Axle"));
        };
        slf.borrow_mut()
            .inner
            .add_additional_axle(axle.inner.clone());
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Axles::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let rendered = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, rendered.xml())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "EntityRef", module = "sg_python.xosc")]
#[derive(Clone)]
pub(crate) struct PyEntityRef {
    inner: EntityRef,
}

#[pymethods]
impl PyEntityRef {
    #[new]
    fn new(entity: String) -> Self {
        Self {
            inner: EntityRef::new(entity),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        EntityRef::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes: Vec<_> = self
            .inner
            .attributes()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        attributes_to_dict(py, &attributes)
    }

    #[pyo3(signature = (elementname="EntityRef"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml_named(elementname)
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Entity", module = "sg_python.xosc")]
pub(crate) struct PyEntity {
    inner: Entity,
}

#[pymethods]
impl PyEntity {
    #[new]
    #[pyo3(signature = (name, object_type=None, entityref=None))]
    fn new(
        name: String,
        object_type: Option<&Bound<'_, PyAny>>,
        entityref: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        if object_type.is_some() && entityref.is_some() {
            return Err(PyKeyError::new_err(
                "only one of objecttype or entityref are alowed",
            ));
        }
        if object_type.is_none() && entityref.is_none() {
            return Err(PyKeyError::new_err(
                "either objecttype or entityref is requiered",
            ));
        }

        if let Some(entityref) = entityref {
            if !entityref.is_truthy()? {
                return Err(PyTypeError::new_err(
                    "None value not a valid option for: \
                     <class 'scenariogeneration.xosc.enumerations.ObjectType'>",
                ));
            }
            let refs = if entityref.is_instance_of::<PyList>() {
                let mut refs = Vec::new();
                for item in entityref.try_iter()? {
                    refs.push(EntityRef::new(item?.extract::<String>()?));
                }
                refs
            } else {
                vec![EntityRef::new(entityref.extract::<String>().map_err(
                    |_| PyTypeError::new_err("entityref must be a string or list of strings"),
                )?)]
            };
            return Ok(Self {
                inner: Entity::from_entity_refs(name, refs),
            });
        }

        let object_type = object_type
            .ok_or_else(|| PyKeyError::new_err("either objecttype or entityref is requiered"))?;
        let types = if object_type.is_instance_of::<PyList>() {
            let mut types = Vec::new();
            for item in object_type.try_iter()? {
                types.push(object_type_from_any(&item?)?);
            }
            types
        } else {
            vec![object_type_from_any(object_type)?]
        };
        Ok(Self {
            inner: Entity::from_object_types(name, types),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Entity::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes: Vec<_> = self
            .inner
            .attributes()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        attributes_to_dict(py, &attributes)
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
}

fn numeric_from_any(value: &Bound<'_, PyAny>) -> PyResult<NumericValue> {
    if value.is_none() {
        return Ok(NumericValue::unset());
    }
    if let Ok(value) = value.extract::<String>() {
        return NumericValue::parse(&value).map_err(map_engine_error);
    }
    value
        .extract::<f64>()
        .map(NumericValue::number)
        .map_err(|_| {
            PyTypeError::new_err(format!(
                "{} is not a valid float input",
                python_string(value).unwrap_or_else(|_| "<object>".to_owned())
            ))
        })
}

fn object_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<ObjectType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyObjectType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ObjectType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ObjectType")
}
