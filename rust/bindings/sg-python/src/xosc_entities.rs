use pyo3::exceptions::{PyKeyError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sg_engine::xosc::{
    Axle, Axles, BoundingBox, Center, Dimensions, Entity, EntityRef, MiscObject,
    MiscObjectCategory, NumericValue, ObjectType, Pedestrian, PedestrianCategory, Role,
};

use crate::state;
use crate::xosc_parameters::{
    PyParameter, PyParameterDeclarations, attributes_to_dict, emit_warnings,
    enum_fallback_type_error, python_string,
};
use crate::{PyProperties, element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "ObjectType", module = "scenariogeneration.xosc")]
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

macro_rules! py_class_enum {
    ($rust:ty, $name:literal, $field:ident) => {
        #[pyclass(name = $name, module = "scenariogeneration.xosc")]
        #[derive(Clone)]
        pub(crate) struct $field {
            inner: $rust,
        }

        impl $field {
            fn from_inner(inner: $rust) -> Self {
                Self { inner }
            }
        }
    };
}

py_class_enum!(Role, "Role", PyRole);

#[pymethods]
impl PyRole {
    #[classattr]
    fn none() -> Self {
        Self::from_inner(Role::none())
    }

    #[classattr]
    fn ambulance() -> Self {
        Self::from_inner(Role::ambulance())
    }

    #[classattr]
    fn civil() -> Self {
        Self::from_inner(Role::civil())
    }

    #[classattr]
    fn fire() -> Self {
        Self::from_inner(Role::fire())
    }

    #[classattr]
    fn military() -> Self {
        Self::from_inner(Role::military())
    }

    #[classattr]
    fn police() -> Self {
        Self::from_inner(Role::police())
    }

    #[classattr]
    #[pyo3(name = "publicTransport")]
    fn public_transport() -> Self {
        Self::from_inner(Role::public_transport())
    }

    #[classattr]
    #[pyo3(name = "roadAssistance")]
    fn road_assistance() -> Self {
        Self::from_inner(Role::road_assistance())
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

py_class_enum!(
    PedestrianCategory,
    "PedestrianCategory",
    PyPedestrianCategory
);

#[pymethods]
impl PyPedestrianCategory {
    #[classattr]
    fn pedestrian() -> Self {
        Self::from_inner(PedestrianCategory::pedestrian())
    }

    #[classattr]
    fn wheelchair() -> Self {
        Self::from_inner(PedestrianCategory::wheelchair())
    }

    #[classattr]
    fn animal() -> Self {
        Self::from_inner(PedestrianCategory::animal())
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

py_class_enum!(
    MiscObjectCategory,
    "MiscObjectCategory",
    PyMiscObjectCategory
);

#[pymethods]
impl PyMiscObjectCategory {
    #[classattr]
    fn none() -> Self {
        Self::from_inner(MiscObjectCategory::none())
    }

    #[classattr]
    fn obstacle() -> Self {
        Self::from_inner(MiscObjectCategory::obstacle())
    }

    #[classattr]
    fn pole() -> Self {
        Self::from_inner(MiscObjectCategory::pole())
    }

    #[classattr]
    fn tree() -> Self {
        Self::from_inner(MiscObjectCategory::tree())
    }

    #[classattr]
    fn vegetation() -> Self {
        Self::from_inner(MiscObjectCategory::vegetation())
    }

    #[classattr]
    fn barrier() -> Self {
        Self::from_inner(MiscObjectCategory::barrier())
    }

    #[classattr]
    fn building() -> Self {
        Self::from_inner(MiscObjectCategory::building())
    }

    #[classattr]
    #[pyo3(name = "parkingSpace")]
    fn parking_space() -> Self {
        Self::from_inner(MiscObjectCategory::parking_space())
    }

    #[classattr]
    fn patch() -> Self {
        Self::from_inner(MiscObjectCategory::patch())
    }

    #[classattr]
    fn railing() -> Self {
        Self::from_inner(MiscObjectCategory::railing())
    }

    #[classattr]
    #[pyo3(name = "grafficIsland")]
    fn graffic_island() -> Self {
        Self::from_inner(MiscObjectCategory::graffic_island())
    }

    #[classattr]
    fn crosswalk() -> Self {
        Self::from_inner(MiscObjectCategory::crosswalk())
    }

    #[classattr]
    #[pyo3(name = "streetLamp")]
    fn street_lamp() -> Self {
        Self::from_inner(MiscObjectCategory::street_lamp())
    }

    #[classattr]
    fn gantry() -> Self {
        Self::from_inner(MiscObjectCategory::gantry())
    }

    #[classattr]
    #[pyo3(name = "soundBarrier")]
    fn sound_barrier() -> Self {
        Self::from_inner(MiscObjectCategory::sound_barrier())
    }

    #[classattr]
    fn wind() -> Self {
        Self::from_inner(MiscObjectCategory::wind())
    }

    #[classattr]
    #[pyo3(name = "roadMark")]
    fn road_mark() -> Self {
        Self::from_inner(MiscObjectCategory::road_mark())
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

#[pyclass(name = "Axle", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyAxle {
    pub(crate) inner: Axle,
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

#[pyclass(name = "Axles", module = "scenariogeneration.xosc")]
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

#[pyclass(name = "EntityRef", module = "scenariogeneration.xosc")]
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

    #[getter]
    fn entity(&self) -> &str {
        self.inner.entity()
    }
}

#[pyclass(name = "Entity", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyEntity {
    pub(crate) inner: Entity,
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

#[pyclass(name = "Pedestrian", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPedestrian {
    pub(crate) inner: Pedestrian,
}

#[pymethods]
impl PyPedestrian {
    #[new]
    #[pyo3(signature = (name, mass, category, boundingbox, model=None, role=None))]
    fn new(
        name: String,
        mass: &Bound<'_, PyAny>,
        category: &Bound<'_, PyAny>,
        boundingbox: &Bound<'_, PyAny>,
        model: Option<String>,
        role: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let category = pedestrian_category_from_any(category)?;
        let boundingbox = boundingbox
            .extract::<PyRef<'_, PyBoundingBox>>()
            .map_err(|_| PyTypeError::new_err("boundingbox input is not of type BoundingBox"))?
            .inner
            .clone();
        let mut pedestrian = Pedestrian::new(name, numeric_from_any(mass)?, category, boundingbox);
        if let Some(model) = model {
            pedestrian = pedestrian.with_model(model);
        }
        if let Some(role) = role {
            pedestrian = pedestrian.with_role(role_from_any(role)?);
        }
        Ok(Self { inner: pedestrian })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Pedestrian::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(parameter) = parameter.extract::<PyRef<'_, PyParameter>>() else {
            return Err(PyTypeError::new_err(
                "input parameter is not of type Parameter",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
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

    fn add_property_file<'py>(
        slf: &Bound<'py, Self>,
        filename: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_property_file(filename);
        Ok(slf.clone())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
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
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }

    #[getter]
    fn properties(&self) -> PyProperties {
        PyProperties::from_inner(self.inner.properties().clone())
    }
}

#[pyclass(name = "MiscObject", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyMiscObject {
    pub(crate) inner: MiscObject,
}

#[pymethods]
impl PyMiscObject {
    #[new]
    #[pyo3(signature = (name, mass, category, boundingbox, model3d=None))]
    fn new(
        name: String,
        mass: &Bound<'_, PyAny>,
        category: &Bound<'_, PyAny>,
        boundingbox: &Bound<'_, PyAny>,
        model3d: Option<String>,
    ) -> PyResult<Self> {
        let category = misc_object_category_from_any(category)?;
        let boundingbox = boundingbox
            .extract::<PyRef<'_, PyBoundingBox>>()
            .map_err(|_| PyTypeError::new_err("boundingbox input is not of type BoundingBox"))?
            .inner
            .clone();
        let mut object = MiscObject::new(name, numeric_from_any(mass)?, category, boundingbox);
        if let Some(model3d) = model3d {
            object = object.with_model3d(model3d);
        }
        Ok(Self { inner: object })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        MiscObject::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameter: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(parameter) = parameter.extract::<PyRef<'_, PyParameter>>() else {
            return Err(PyTypeError::new_err(
                "input parameter is not of type Parameter",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_parameter(parameter.inner.clone());
        Ok(slf.clone())
    }

    fn add_property(slf: &Bound<'_, Self>, name: String, value: String) {
        slf.borrow_mut().inner.add_property(name, value);
    }

    fn add_property_file(slf: &Bound<'_, Self>, filename: String) {
        slf.borrow_mut().inner.add_property_file(filename);
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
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
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }

    #[getter]
    fn properties(&self) -> PyProperties {
        PyProperties::from_inner(self.inner.properties().clone())
    }
}

#[pyclass(name = "Center", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCenter {
    inner: Center,
}

#[pymethods]
impl PyCenter {
    #[new]
    fn new(x: &Bound<'_, PyAny>, y: &Bound<'_, PyAny>, z: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Center::new(
                numeric_from_any(x)?,
                numeric_from_any(y)?,
                numeric_from_any(z)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Center::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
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
}

#[pyclass(name = "Dimensions", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDimensions {
    inner: Dimensions,
}

#[pymethods]
impl PyDimensions {
    #[new]
    fn new(
        width: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
        height: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Dimensions::new(
                numeric_from_any(width)?,
                numeric_from_any(length)?,
                numeric_from_any(height)?,
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Dimensions::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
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
}

#[pyclass(name = "BoundingBox", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyBoundingBox {
    pub(crate) inner: BoundingBox,
}

#[pymethods]
impl PyBoundingBox {
    #[new]
    fn new(
        width: &Bound<'_, PyAny>,
        length: &Bound<'_, PyAny>,
        height: &Bound<'_, PyAny>,
        x_center: &Bound<'_, PyAny>,
        y_center: &Bound<'_, PyAny>,
        z_center: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: BoundingBox::new(
                Center::new(
                    numeric_from_any(x_center)?,
                    numeric_from_any(y_center)?,
                    numeric_from_any(z_center)?,
                ),
                Dimensions::new(
                    numeric_from_any(width)?,
                    numeric_from_any(length)?,
                    numeric_from_any(height)?,
                ),
            ),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        BoundingBox::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
}

pub(crate) fn numeric_from_any(value: &Bound<'_, PyAny>) -> PyResult<NumericValue> {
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

pub(crate) fn object_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<ObjectType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyObjectType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ObjectType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ObjectType")
}

fn pedestrian_category_from_any(value: &Bound<'_, PyAny>) -> PyResult<PedestrianCategory> {
    if let Ok(value) = value.extract::<PyRef<'_, PyPedestrianCategory>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return PedestrianCategory::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "PedestrianCategory")
}

fn misc_object_category_from_any(value: &Bound<'_, PyAny>) -> PyResult<MiscObjectCategory> {
    if let Ok(value) = value.extract::<PyRef<'_, PyMiscObjectCategory>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return MiscObjectCategory::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "MiscObjectCategory")
}

pub(crate) fn role_from_any(value: &Bound<'_, PyAny>) -> PyResult<Role> {
    if let Ok(value) = value.extract::<PyRef<'_, PyRole>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return Role::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "Role")
}

impl_sg_version_methods!(
    PyObjectType,
    PyRole,
    PyPedestrianCategory,
    PyMiscObjectCategory,
    PyAxle,
    PyAxles,
    PyEntityRef,
    PyEntity,
    PyPedestrian,
    PyMiscObject,
    PyCenter,
    PyDimensions,
    PyBoundingBox,
);
