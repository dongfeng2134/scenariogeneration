use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sg_engine::xosc::{
    Axles, Catalog, CatalogReference, Controller, ControllerEntry, ControllerType,
    DynamicsConstraints, Entities, EntityObject, EntityRef, ExternalObjectReference, HitchCoupler,
    NumericValue, ParameterAssignment, ScenarioObject, Vehicle, VehicleCategory, VehicleTrailer,
};

use crate::state;
use crate::xosc_entities::{
    PyAxle, PyBoundingBox, PyEntity, PyMiscObject, PyPedestrian, numeric_from_any,
    object_type_from_any, role_from_any,
};
use crate::xosc_parameters::{
    PyParameter, PyParameterDeclarations, attributes_to_dict, emit_warnings,
    enum_fallback_type_error, python_string,
};
use crate::{PyProperties, element_to_xml, map_engine_error, xml_to_element};

#[pyclass(name = "VehicleCategory", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVehicleCategory {
    inner: VehicleCategory,
}

#[pymethods]
impl PyVehicleCategory {
    #[classattr]
    fn car() -> Self {
        Self {
            inner: VehicleCategory::car(),
        }
    }
    #[classattr]
    fn van() -> Self {
        Self {
            inner: VehicleCategory::van(),
        }
    }
    #[classattr]
    fn truck() -> Self {
        Self {
            inner: VehicleCategory::truck(),
        }
    }
    #[classattr]
    fn trailer() -> Self {
        Self {
            inner: VehicleCategory::trailer(),
        }
    }
    #[classattr]
    fn semitrailer() -> Self {
        Self {
            inner: VehicleCategory::semitrailer(),
        }
    }
    #[classattr]
    fn bus() -> Self {
        Self {
            inner: VehicleCategory::bus(),
        }
    }
    #[classattr]
    fn motorbike() -> Self {
        Self {
            inner: VehicleCategory::motorbike(),
        }
    }
    #[classattr]
    fn bicycle() -> Self {
        Self {
            inner: VehicleCategory::bicycle(),
        }
    }
    #[classattr]
    fn train() -> Self {
        Self {
            inner: VehicleCategory::train(),
        }
    }
    #[classattr]
    fn tram() -> Self {
        Self {
            inner: VehicleCategory::tram(),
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

#[pyclass(name = "ControllerType", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyControllerType {
    inner: ControllerType,
}

#[pymethods]
impl PyControllerType {
    #[classattr]
    fn lateral() -> Self {
        Self {
            inner: ControllerType::lateral(),
        }
    }
    #[classattr]
    fn longitudinal() -> Self {
        Self {
            inner: ControllerType::longitudinal(),
        }
    }
    #[classattr]
    fn lighting() -> Self {
        Self {
            inner: ControllerType::lighting(),
        }
    }
    #[classattr]
    fn animation() -> Self {
        Self {
            inner: ControllerType::animation(),
        }
    }
    #[classattr]
    fn movement() -> Self {
        Self {
            inner: ControllerType::movement(),
        }
    }
    #[classattr]
    fn appearance() -> Self {
        Self {
            inner: ControllerType::appearance(),
        }
    }
    #[classattr]
    fn all() -> Self {
        Self {
            inner: ControllerType::all(),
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

#[pyclass(name = "DynamicsConstraints", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDynamicsConstraints {
    pub(crate) inner: DynamicsConstraints,
}

impl PyDynamicsConstraints {
    pub(crate) fn from_inner(inner: DynamicsConstraints) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyDynamicsConstraints {
    #[new]
    #[pyo3(signature = (max_acceleration=None, max_deceleration=None, max_speed=None, max_acceleration_rate=None, max_deceleration_rate=None))]
    fn new(
        max_acceleration: Option<&Bound<'_, PyAny>>,
        max_deceleration: Option<&Bound<'_, PyAny>>,
        max_speed: Option<&Bound<'_, PyAny>>,
        max_acceleration_rate: Option<&Bound<'_, PyAny>>,
        max_deceleration_rate: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: DynamicsConstraints::new(
                optional_numeric(max_acceleration)?,
                optional_numeric(max_deceleration)?,
                optional_numeric(max_speed)?,
                optional_numeric(max_acceleration_rate)?,
                optional_numeric(max_deceleration_rate)?,
            ),
        })
    }

    fn is_filled(&self) -> bool {
        self.inner.is_filled()
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        DynamicsConstraints::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let attributes = self
            .inner
            .attributes(state::current_version())
            .map_err(map_engine_error)?;
        attributes_to_dict(py, &attributes)
    }

    #[pyo3(signature = (name="DynamicConstraints"))]
    fn get_element<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml_named(name, state::current_version())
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

#[pyclass(name = "HitchCoupler", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyHitchCoupler {
    inner: HitchCoupler,
}

#[pymethods]
impl PyHitchCoupler {
    #[new]
    #[pyo3(signature = (dx, dz=None))]
    fn new(dx: &Bound<'_, PyAny>, dz: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            inner: HitchCoupler::new(numeric_from_any(dx)?, optional_numeric(dz)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        HitchCoupler::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>, element_name: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(element_name, state::current_version())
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

#[pyclass(name = "ParameterAssignment", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameterAssignment {
    pub(crate) inner: ParameterAssignment,
}

#[pymethods]
impl PyParameterAssignment {
    #[new]
    fn new(parameterref: String, value: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: ParameterAssignment::new(parameterref, python_string(value)?),
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ParameterAssignment::parse_xml(&xml)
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

#[pyclass(name = "CatalogReference", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyCatalogReference {
    pub(crate) inner: CatalogReference,
}

#[pymethods]
impl PyCatalogReference {
    #[new]
    fn new(catalogname: String, entryname: String) -> Self {
        Self {
            inner: CatalogReference::new(catalogname, entryname),
        }
    }

    fn add_parameter_assignment<'py>(
        slf: &Bound<'py, Self>,
        parameterref: String,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let value = python_string(value)?;
        slf.borrow_mut()
            .inner
            .add_parameter_assignment(parameterref, value);
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        CatalogReference::parse_xml(&xml)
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

#[pyclass(name = "Controller", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyController {
    pub(crate) inner: Controller,
}

#[pymethods]
impl PyController {
    #[new]
    #[pyo3(signature = (name, properties=None, controller_type=None))]
    fn new(
        name: String,
        properties: Option<&Bound<'_, PyAny>>,
        controller_type: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let mut controller = Controller::new(name);
        if let Some(properties) = properties {
            controller = controller.with_properties(
                properties
                    .extract::<PyRef<'_, PyProperties>>()
                    .map_err(|_| {
                        PyTypeError::new_err("properties input is not of type Properties")
                    })?
                    .inner
                    .clone(),
            );
        }
        if let Some(controller_type) = controller_type {
            controller =
                controller.with_controller_type(controller_type_from_any(controller_type)?);
        }
        Ok(Self { inner: controller })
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

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Controller::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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

#[pyclass(name = "ExternalObjectReference", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyExternalObjectReference {
    pub(crate) inner: ExternalObjectReference,
}

#[pymethods]
impl PyExternalObjectReference {
    #[new]
    fn new(name: String) -> Self {
        Self {
            inner: ExternalObjectReference::new(name),
        }
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ExternalObjectReference::parse_xml(&xml)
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
        let xml = self
            .inner
            .to_xml(state::current_version())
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

#[pyclass(name = "Catalog", module = "scenariogeneration.xosc")]
pub(crate) struct PyCatalog {
    pub(crate) inner: Catalog,
}

impl PyCatalog {
    pub(crate) fn from_inner(inner: Catalog) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyCatalog {
    #[new]
    fn new() -> Self {
        Self {
            inner: Catalog::new(),
        }
    }

    fn add_catalog<'py>(
        slf: &Bound<'py, Self>,
        catalogname: String,
        path: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_catalog(catalogname, path)
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Catalog::parse_xml(&xml)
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

    #[getter]
    fn catalogs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let result = PyDict::new(py);
        for (name, path) in self.inner.catalogs() {
            result.set_item(name, path)?;
        }
        Ok(result)
    }
}

#[pyclass(name = "Vehicle", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyVehicle {
    pub(crate) inner: Vehicle,
}

#[pymethods]
impl PyVehicle {
    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.clone()
    }
}

#[pymethods]
impl PyVehicle {
    #[new]
    #[pyo3(signature = (
        name,
        vehicle_type,
        boundingbox,
        frontaxle,
        rearaxle,
        max_speed,
        max_acceleration,
        max_deceleration,
        mass=None,
        model3d=None,
        max_acceleration_rate=None,
        max_deceleration_rate=None,
        role=None,
        trailer_hitch=None,
        trailer_coupler=None,
        trailer=None
    ))]
    #[expect(
        clippy::too_many_arguments,
        reason = "preserve the public Python constructor signature"
    )]
    fn new(
        name: String,
        vehicle_type: &Bound<'_, PyAny>,
        boundingbox: &Bound<'_, PyAny>,
        frontaxle: Option<&Bound<'_, PyAny>>,
        rearaxle: &Bound<'_, PyAny>,
        max_speed: &Bound<'_, PyAny>,
        max_acceleration: &Bound<'_, PyAny>,
        max_deceleration: &Bound<'_, PyAny>,
        mass: Option<&Bound<'_, PyAny>>,
        model3d: Option<String>,
        max_acceleration_rate: Option<&Bound<'_, PyAny>>,
        max_deceleration_rate: Option<&Bound<'_, PyAny>>,
        role: Option<&Bound<'_, PyAny>>,
        trailer_hitch: Option<&Bound<'_, PyAny>>,
        trailer_coupler: Option<&Bound<'_, PyAny>>,
        trailer: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let vehicle_type = vehicle_category_from_any(vehicle_type)?;
        let bounding_box = boundingbox
            .extract::<PyRef<'_, PyBoundingBox>>()
            .map_err(|_| PyTypeError::new_err("boundingbox input is not of type BoundingBox"))?
            .inner
            .clone();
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
        let dynamics = DynamicsConstraints::new(
            Some(numeric_from_any(max_acceleration)?),
            Some(numeric_from_any(max_deceleration)?),
            Some(numeric_from_any(max_speed)?),
            optional_numeric(max_acceleration_rate)?,
            optional_numeric(max_deceleration_rate)?,
        );
        let mut vehicle = Vehicle::new(
            name,
            vehicle_type,
            bounding_box,
            Axles::new(front_axle, rear_axle),
            dynamics,
        );
        if let Some(mass) = mass {
            vehicle = vehicle.with_mass(numeric_from_any(mass)?);
        }
        if let Some(model3d) = model3d {
            vehicle = vehicle.with_model3d(model3d);
        }
        if let Some(role) = role {
            vehicle = vehicle.with_role(role_from_any(role)?);
        }
        if let Some(hitch) = trailer_hitch {
            vehicle = vehicle.with_trailer_hitch(
                hitch
                    .extract::<PyRef<'_, PyHitchCoupler>>()
                    .map_err(|_| PyTypeError::new_err("trailer hitch is not of type HitchCoupler"))?
                    .inner
                    .clone(),
            );
        }
        if let Some(coupler) = trailer_coupler {
            vehicle = vehicle.with_trailer_coupler(
                coupler
                    .extract::<PyRef<'_, PyHitchCoupler>>()
                    .map_err(|_| PyTypeError::new_err("trailer hitch is not of type HitchCoupler"))?
                    .inner
                    .clone(),
            );
        }
        if let Some(trailer) = trailer {
            if let Ok(reference) = trailer.extract::<String>() {
                vehicle = vehicle.with_trailer(VehicleTrailer::Reference(reference));
            } else if let Ok(object) = trailer.extract::<PyRef<'_, PyScenarioObject>>() {
                vehicle = vehicle.with_trailer(VehicleTrailer::ScenarioObject(Box::new(
                    object.inner.clone(),
                )));
            } else {
                return Err(PyTypeError::new_err(
                    "trailer is not of type str or ScenarioObject",
                ));
            }
        }
        Ok(Self { inner: vehicle })
    }

    fn add_axle<'py>(
        slf: &Bound<'py, Self>,
        axle: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(axle) = axle.extract::<PyRef<'_, PyAxle>>() else {
            return Err(PyTypeError::new_err("axle input is not of type Axle"));
        };
        slf.borrow_mut().inner.add_axle(axle.inner.clone());
        Ok(slf.clone())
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

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Vehicle::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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

#[pyclass(name = "ScenarioObject", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyScenarioObject {
    pub(crate) inner: ScenarioObject,
}

#[pymethods]
impl PyScenarioObject {
    #[new]
    #[pyo3(signature = (name, entityobject, controller=None))]
    fn new(
        name: String,
        entityobject: &Bound<'_, PyAny>,
        controller: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: scenario_object_from_args(name, entityobject, controller)?,
        })
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ScenarioObject::parse_xml(&xml)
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

    #[pyo3(signature = (elementname="ScenarioObject"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let rendered = self
            .inner
            .to_xml_named(elementname, state::current_version())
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

pub(crate) fn scenario_object_from_args(
    name: String,
    entityobject: &Bound<'_, PyAny>,
    controller: Option<&Bound<'_, PyAny>>,
) -> PyResult<ScenarioObject> {
    let entity_object = entity_object_from_any(entityobject)?;
    let mut scenario_object = ScenarioObject::new(name, entity_object);
    if let Some(controller) = controller {
        if controller.is_instance_of::<PyList>() {
            for item in controller.try_iter()? {
                scenario_object.add_controller(controller_entry_from_any(&item?)?);
            }
        } else {
            scenario_object.add_controller(controller_entry_from_any(controller)?);
        }
    }
    Ok(scenario_object)
}

#[pyclass(name = "Entities", module = "scenariogeneration.xosc")]
pub(crate) struct PyEntities {
    pub(crate) inner: Entities,
}

impl PyEntities {
    pub(crate) fn from_inner(inner: Entities) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyEntities {
    #[new]
    fn new() -> Self {
        Self {
            inner: Entities::new(),
        }
    }

    #[pyo3(signature = (name, entityobject, controller=None))]
    fn add_scenario_object<'py>(
        slf: &Bound<'py, Self>,
        name: String,
        entityobject: &Bound<'_, PyAny>,
        controller: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let scenario_object = scenario_object_from_args(name, entityobject, controller)?;
        slf.borrow_mut().inner.add_scenario_object(scenario_object);
        Ok(slf.clone())
    }

    fn add_entity_bytype<'py>(
        slf: &Bound<'py, Self>,
        name: String,
        object_type: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let types = if object_type.is_instance_of::<PyList>() {
            let mut values = Vec::new();
            for item in object_type.try_iter()? {
                values.push(object_type_from_any(&item?)?);
            }
            values
        } else {
            vec![object_type_from_any(object_type)?]
        };
        slf.borrow_mut().inner.add_entity_by_type(name, types);
        Ok(slf.clone())
    }

    fn add_entity_byref<'py>(
        slf: &Bound<'py, Self>,
        name: String,
        entity: String,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_entity_by_ref(name, EntityRef::new(entity));
        Ok(slf.clone())
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Entities::parse_xml(&xml)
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

    #[getter]
    fn scenario_objects(&self) -> Vec<PyScenarioObject> {
        self.inner
            .scenario_objects()
            .iter()
            .cloned()
            .map(|inner| PyScenarioObject { inner })
            .collect()
    }

    #[getter]
    fn entities(&self) -> Vec<PyEntity> {
        self.inner
            .entities()
            .iter()
            .cloned()
            .map(|inner| PyEntity { inner })
            .collect()
    }
}

fn entity_object_from_any(value: &Bound<'_, PyAny>) -> PyResult<EntityObject> {
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(EntityObject::CatalogReference(reference.inner.clone()));
    }
    if let Ok(vehicle) = value.extract::<PyRef<'_, PyVehicle>>() {
        return Ok(EntityObject::Vehicle(Box::new(vehicle.inner.clone())));
    }
    if let Ok(pedestrian) = value.extract::<PyRef<'_, PyPedestrian>>() {
        return Ok(EntityObject::Pedestrian(pedestrian.inner.clone()));
    }
    if let Ok(object) = value.extract::<PyRef<'_, PyMiscObject>>() {
        return Ok(EntityObject::MiscObject(object.inner.clone()));
    }
    if let Ok(reference) = value.extract::<PyRef<'_, PyExternalObjectReference>>() {
        if state::current_version() == sg_engine::xosc::OpenScenarioVersion::new(1, 0) {
            return Err(PyTypeError::new_err(concat!(
                "entityobject is not of type CatalogReference, Vehicle, ",
                "Pedestrian, MiscObject, nor ExternalObjectReference ",
                "(or to old version of openscenario)"
            )));
        }
        return Ok(EntityObject::ExternalObjectReference(
            reference.inner.clone(),
        ));
    }
    Err(PyTypeError::new_err(concat!(
        "entityobject is not of type CatalogReference, Vehicle, Pedestrian, ",
        "MiscObject, nor ExternalObjectReference ",
        "(or to old version of openscenario)"
    )))
}

fn controller_entry_from_any(value: &Bound<'_, PyAny>) -> PyResult<ControllerEntry> {
    if let Ok(reference) = value.extract::<PyRef<'_, PyCatalogReference>>() {
        return Ok(ControllerEntry::CatalogReference(reference.inner.clone()));
    }
    if let Ok(controller) = value.extract::<PyRef<'_, PyController>>() {
        return Ok(ControllerEntry::Controller(controller.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "controller input is not of type CatalogReference or Controller",
    ))
}

fn optional_numeric(value: Option<&Bound<'_, PyAny>>) -> PyResult<Option<NumericValue>> {
    value.map(numeric_from_any).transpose()
}

pub(crate) fn vehicle_category_from_any(value: &Bound<'_, PyAny>) -> PyResult<VehicleCategory> {
    if let Ok(value) = value.extract::<PyRef<'_, PyVehicleCategory>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return VehicleCategory::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "VehicleCategory")
}

fn controller_type_from_any(value: &Bound<'_, PyAny>) -> PyResult<ControllerType> {
    if let Ok(value) = value.extract::<PyRef<'_, PyControllerType>>() {
        return Ok(value.inner.clone());
    }
    if let Ok(value) = value.extract::<String>() {
        return ControllerType::parse(&value).map_err(map_engine_error);
    }
    enum_fallback_type_error(value, "ControllerType")
}

impl_sg_version_methods!(
    PyVehicleCategory,
    PyControllerType,
    PyDynamicsConstraints,
    PyHitchCoupler,
    PyParameterAssignment,
    PyCatalogReference,
    PyController,
    PyExternalObjectReference,
    PyCatalog,
    PyVehicle,
    PyScenarioObject,
    PyEntities,
);
