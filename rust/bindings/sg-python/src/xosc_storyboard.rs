use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use sg_engine::xosc::{Act, Actors, Event, Init, Maneuver, ManeuverGroup, Story, StoryBoard};

use crate::state;
use crate::xosc_actions::{
    PyAction, action_body_from_any, action_body_to_py, global_action_from_any,
    private_action_from_any, user_defined_action_from_any,
};
use crate::xosc_parameters::{
    PyParameter, PyParameterDeclarations, attributes_to_dict, emit_warnings,
};
use crate::xosc_triggers::{priority_from_any, trigger_from_any, trigger_to_py_any};
use crate::xosc_utilities::dump_catalog_entry;
use crate::xosc_vehicles::PyCatalogReference;
use crate::{element_to_xml, map_engine_error, xml_to_element};

fn parameter_declarations_from_any(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<sg_engine::xosc::ParameterDeclarations> {
    match value {
        Some(value) if !value.is_none() => value
            .extract::<PyRef<'_, PyParameterDeclarations>>()
            .map(|value| value.inner.clone())
            .map_err(|_| {
                PyTypeError::new_err("parameters input is not of type ParameterDeclarations")
            }),
        _ => Ok(sg_engine::xosc::ParameterDeclarations::new()),
    }
}

#[pyclass(name = "_Actors", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyActors {
    inner: Actors,
}

#[pymethods]
impl PyActors {
    #[new]
    #[pyo3(signature = (selectTriggeringEntities=false))]
    fn new(#[expect(non_snake_case)] selectTriggeringEntities: bool) -> Self {
        Self {
            inner: Actors::new(selectTriggeringEntities),
        }
    }

    fn add_actor<'py>(slf: &Bound<'py, Self>, entity: String) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_actor(entity);
        Ok(slf.clone())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Actors::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Event", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyEvent {
    inner: Event,
}

#[pymethods]
impl PyEvent {
    #[new]
    #[pyo3(signature = (name, priority, maxexecution=None))]
    fn new(
        name: String,
        priority: &Bound<'_, PyAny>,
        maxexecution: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let max_execution = match maxexecution {
            Some(value) if !value.is_none() => Some(
                value
                    .extract::<i64>()
                    .or_else(|_| value.str()?.extract::<i64>())?,
            ),
            _ => Some(1),
        };
        Ok(Self {
            inner: Event::new(name, priority_from_any(priority)?, max_execution),
        })
    }

    fn add_action<'py>(
        slf: &Bound<'py, Self>,
        actionname: String,
        action: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let body = action_body_from_any(action)
            .map_err(|_| PyTypeError::new_err("action input is not a valid Action"))?;
        slf.borrow_mut().inner.add_action(actionname, body);
        Ok(slf.clone())
    }

    fn add_trigger<'py>(
        slf: &Bound<'py, Self>,
        trigger: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let trigger = trigger_from_any(slf.py(), trigger)
            .map_err(|_| PyTypeError::new_err("trigger input is not a valid trigger"))?;
        slf.borrow_mut().inner.add_trigger(trigger);
        Ok(slf.clone())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new(py);
        dict.set_item("name", self.inner.name())?;
        let (priority, priority_warnings) = self
            .inner
            .priority()
            .wire_name(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &priority_warnings)?;
        dict.set_item("priority", priority)?;
        if let Some(max_execution) = self.inner.max_execution() {
            dict.set_item("maximumExecutionCount", max_execution.to_string())?;
        }
        Ok(dict)
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Event::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn action(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAction>>> {
        self.inner
            .actions()
            .iter()
            .map(|action| {
                Py::new(
                    py,
                    PyAction {
                        name: action.name().to_owned(),
                        action: action_body_to_py(py, action.action().clone())?,
                    },
                )
            })
            .collect()
    }

    #[getter]
    fn trigger(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.trigger() {
            Some(trigger) => trigger_to_py_any(py, trigger.clone()),
            None => Ok(py.None()),
        }
    }
}

#[pyclass(name = "Init", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyInit {
    inner: Init,
}

#[pymethods]
impl PyInit {
    #[new]
    fn new() -> Self {
        Self { inner: Init::new() }
    }

    fn add_init_action<'py>(
        slf: &Bound<'py, Self>,
        entityname: String,
        action: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let action = private_action_from_any(action)
            .map_err(|_| PyTypeError::new_err("action input is not a valid action"))?;
        slf.borrow_mut().inner.add_init_action(entityname, action);
        Ok(slf.clone())
    }

    fn add_global_action<'py>(
        slf: &Bound<'py, Self>,
        action: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let action = global_action_from_any(action)
            .map_err(|_| PyTypeError::new_err("action input is not a valid action"))?;
        slf.borrow_mut().inner.add_global_action(action);
        Ok(slf.clone())
    }

    fn add_user_defined_action<'py>(
        slf: &Bound<'py, Self>,
        action: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let action = user_defined_action_from_any(action)
            .map_err(|_| PyTypeError::new_err("action is not of type CustomCommandAction"))?;
        slf.borrow_mut().inner.add_user_defined_action(action);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Init::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }
}

#[pyclass(name = "Maneuver", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyManeuver {
    pub(crate) inner: Maneuver,
}

#[pymethods]
impl PyManeuver {
    #[new]
    #[pyo3(signature = (name, parameters=None))]
    fn new(name: String, parameters: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            inner: Maneuver::new(name, parameter_declarations_from_any(parameters)?),
        })
    }

    fn add_event<'py>(
        slf: &Bound<'py, Self>,
        event: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(event) = event.extract::<PyRef<'_, PyEvent>>() else {
            return Err(PyTypeError::new_err("event input is not of type Event"));
        };
        slf.borrow_mut().inner.add_event(event.inner.clone());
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

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Maneuver::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn events(&self, py: Python<'_>) -> PyResult<Vec<Py<PyEvent>>> {
        self.inner
            .events()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyEvent { inner }))
            .collect()
    }

    #[pyo3(name = "dump_to_catalog", signature = (filename, catalogtype, description, author, licence=None, creation_date=None, properties=None))]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 method mirrors the public Python signature"
    )]
    fn dump_to_catalog(
        &self,
        py: Python<'_>,
        filename: String,
        catalogtype: String,
        description: String,
        author: String,
        licence: Option<&Bound<'_, PyAny>>,
        creation_date: Option<&Bound<'_, PyAny>>,
        properties: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        dump_catalog_entry(
            py,
            &self.inner,
            filename,
            catalogtype,
            description,
            author,
            licence,
            creation_date,
            properties,
        )
    }

    fn append_to_catalog(&self, filename: String) -> PyResult<()> {
        self.inner
            .append_to_catalog(filename, state::current_version())
            .map_err(map_engine_error)
    }
}

#[pyclass(name = "ManeuverGroup", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyManeuverGroup {
    pub(crate) inner: ManeuverGroup,
}

#[pymethods]
impl PyManeuverGroup {
    #[new]
    #[pyo3(signature = (name, maxexecution=1, selecttriggeringentities=false))]
    fn new(name: String, maxexecution: i64, selecttriggeringentities: bool) -> Self {
        Self {
            inner: ManeuverGroup::new(name, maxexecution, selecttriggeringentities),
        }
    }

    fn add_actor<'py>(slf: &Bound<'py, Self>, entity: String) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_actor(entity);
        Ok(slf.clone())
    }

    fn add_maneuver<'py>(
        slf: &Bound<'py, Self>,
        maneuver: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        if let Ok(maneuver) = maneuver.extract::<PyRef<'_, PyManeuver>>() {
            slf.borrow_mut().inner.add_maneuver(maneuver.inner.clone());
        } else if let Ok(reference) = maneuver.extract::<PyRef<'_, PyCatalogReference>>() {
            slf.borrow_mut()
                .inner
                .add_catalog_reference(reference.inner.clone());
        } else {
            return Err(PyTypeError::new_err(
                "maneuver input is not of type Maneuver",
            ));
        }
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ManeuverGroup::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn actors(&self) -> PyActors {
        PyActors {
            inner: self.inner.actors().clone(),
        }
    }

    #[getter]
    fn maneuvers(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        self.inner
            .maneuvers()
            .iter()
            .map(|maneuver| match maneuver {
                sg_engine::xosc::ManeuverReference::Maneuver(maneuver) => Ok(Py::new(
                    py,
                    PyManeuver {
                        inner: (**maneuver).clone(),
                    },
                )?
                .into_any()),
                sg_engine::xosc::ManeuverReference::CatalogReference(reference) => Ok(Py::new(
                    py,
                    PyCatalogReference {
                        inner: reference.clone(),
                    },
                )?
                .into_any()),
            })
            .collect()
    }
}

#[pyclass(name = "Act", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyAct {
    pub(crate) inner: Act,
}

#[pymethods]
impl PyAct {
    #[new]
    #[pyo3(signature = (name, starttrigger=None, stoptrigger=None))]
    fn new(
        name: String,
        starttrigger: Option<&Bound<'_, PyAny>>,
        stoptrigger: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let start = match starttrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("starttrigger is not a valid TriggerType"))?,
            ),
            None => None,
        };
        let stop = match stoptrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("stoptrigger is not a valid TriggerType"))?,
            ),
            None => None,
        };
        Ok(Self {
            inner: Act::new(name, start, stop).map_err(map_engine_error)?,
        })
    }

    fn add_maneuver_group<'py>(
        slf: &Bound<'py, Self>,
        maneuvergroup: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(maneuvergroup) = maneuvergroup.extract::<PyRef<'_, PyManeuverGroup>>() else {
            return Err(PyTypeError::new_err(
                "maneuvergroup is not of type ManeuverGroup",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_maneuver_group(maneuvergroup.inner.clone());
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Act::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.inner.name() == other.inner.name()
            && self.inner.maneuver_groups() == other.inner.maneuver_groups()
            && self.inner.effective_start_trigger(state::current_version())
                == other
                    .inner
                    .effective_start_trigger(state::current_version())
            && self.inner.stop_trigger() == other.inner.stop_trigger()
    }

    #[getter]
    fn starttrigger(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.effective_start_trigger(state::current_version()) {
            Some(trigger) => trigger_to_py_any(py, trigger),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn maneuvergroup(&self, py: Python<'_>) -> PyResult<Vec<Py<PyManeuverGroup>>> {
        self.inner
            .maneuver_groups()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyManeuverGroup { inner }))
            .collect()
    }

    #[setter]
    fn set_starttrigger(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        match value.filter(|value| !value.is_none()) {
            Some(value) => self
                .inner
                .set_start_trigger(Some(trigger_from_any(value.py(), value).map_err(|_| {
                    PyTypeError::new_err("starttrigger must be None or a Trigger")
                })?)),
            None => self.inner.set_start_trigger(None),
        }
        Ok(())
    }

    #[getter]
    fn stoptrigger(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        trigger_to_py_any(py, self.inner.stop_trigger().clone())
    }
}

#[pyclass(name = "Story", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyStory {
    pub(crate) inner: Story,
}

#[pymethods]
impl PyStory {
    #[new]
    #[pyo3(signature = (name, parameters=None))]
    fn new(name: String, parameters: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            inner: Story::new(name, parameter_declarations_from_any(parameters)?),
        })
    }

    fn add_act<'py>(slf: &Bound<'py, Self>, act: &Bound<'_, PyAny>) -> PyResult<Bound<'py, Self>> {
        let Ok(act) = act.extract::<PyRef<'_, PyAct>>() else {
            return Err(PyTypeError::new_err("act input is not of type Act"));
        };
        slf.borrow_mut().inner.add_act(act.inner.clone());
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Story::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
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
    fn parameters(&self) -> PyParameterDeclarations {
        PyParameterDeclarations::from_inner(self.inner.parameters().clone())
    }

    #[getter]
    fn acts(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAct>>> {
        self.inner
            .acts()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyAct { inner }))
            .collect()
    }
}

#[pyclass(name = "StoryBoard", module = "scenariogeneration.xosc.storyboard")]
#[derive(Clone)]
pub(crate) struct PyStoryBoard {
    pub(crate) inner: StoryBoard,
}

impl PyStoryBoard {
    pub(crate) fn from_inner(inner: StoryBoard) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyStoryBoard {
    #[new]
    #[pyo3(signature = (init=None, stoptrigger=None))]
    fn new(
        init: Option<&Bound<'_, PyAny>>,
        stoptrigger: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let init = match init.filter(|value| !value.is_none()) {
            Some(value) => value
                .extract::<PyRef<'_, PyInit>>()
                .map_err(|_| PyTypeError::new_err("init is not of type Init"))?
                .inner
                .clone(),
            None => Init::new(),
        };
        let stop = match stoptrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("stoptrigger is not a valid Trigger"))?,
            ),
            None => None,
        };
        Ok(Self {
            inner: StoryBoard::new(init, stop).map_err(map_engine_error)?,
        })
    }

    fn add_story<'py>(
        slf: &Bound<'py, Self>,
        story: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(story) = story.extract::<PyRef<'_, PyStory>>() else {
            return Err(PyTypeError::new_err("story input is not of type Story"));
        };
        slf.borrow_mut().inner.add_story(story.inner.clone());
        Ok(slf.clone())
    }

    #[pyo3(signature = (act, parameters=None))]
    fn add_act<'py>(
        slf: &Bound<'py, Self>,
        act: &Bound<'_, PyAny>,
        parameters: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(act) = act.extract::<PyRef<'_, PyAct>>() else {
            return Err(PyTypeError::new_err("act input is not of type Act"));
        };
        slf.borrow_mut()
            .inner
            .add_act(
                act.inner.clone(),
                parameter_declarations_from_any(parameters)?,
            )
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    #[pyo3(signature = (maneuvergroup, starttrigger=None, stoptrigger=None, parameters=None))]
    fn add_maneuver_group<'py>(
        slf: &Bound<'py, Self>,
        maneuvergroup: &Bound<'_, PyAny>,
        starttrigger: Option<&Bound<'_, PyAny>>,
        stoptrigger: Option<&Bound<'_, PyAny>>,
        parameters: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(maneuvergroup) = maneuvergroup.extract::<PyRef<'_, PyManeuverGroup>>() else {
            return Err(PyTypeError::new_err(
                "maneuvergroup input is not of type ManeuverGroup",
            ));
        };
        let start = match starttrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("starttrigger is not a Trigger type"))?,
            ),
            None => None,
        };
        let stop = match stoptrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("stoptrigger is not a Trigger type"))?,
            ),
            None => None,
        };
        slf.borrow_mut()
            .inner
            .add_maneuver_group(
                maneuvergroup.inner.clone(),
                start,
                stop,
                parameter_declarations_from_any(parameters)?,
            )
            .map_err(map_engine_error)?;
        Ok(slf.clone())
    }

    #[pyo3(signature = (maneuver, actors=None, starttrigger=None, stoptrigger=None, parameters=None))]
    fn add_maneuver<'py>(
        slf: &Bound<'py, Self>,
        maneuver: &Bound<'_, PyAny>,
        actors: Option<&Bound<'_, PyAny>>,
        starttrigger: Option<&Bound<'_, PyAny>>,
        stoptrigger: Option<&Bound<'_, PyAny>>,
        parameters: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, Self>> {
        let mut actor_list = Vec::new();
        if let Some(actors) = actors {
            if actors.is_instance_of::<PyList>() {
                for actor in actors.try_iter()? {
                    actor_list.push(actor?.extract::<String>()?);
                }
            } else {
                actor_list.push(actors.extract::<String>()?);
            }
        }
        let start = match starttrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("starttrigger is not a Trigger type"))?,
            ),
            None => None,
        };
        let stop = match stoptrigger.filter(|value| !value.is_none()) {
            Some(value) => Some(
                trigger_from_any(value.py(), value)
                    .map_err(|_| PyTypeError::new_err("stoptrigger is not a Trigger type"))?,
            ),
            None => None,
        };
        let parameters = parameter_declarations_from_any(parameters)?;
        if let Ok(maneuver) = maneuver.extract::<PyRef<'_, PyManeuver>>() {
            slf.borrow_mut()
                .inner
                .add_maneuver(maneuver.inner.clone(), actor_list, start, stop, parameters)
                .map_err(map_engine_error)?;
        } else if let Ok(reference) = maneuver.extract::<PyRef<'_, PyCatalogReference>>() {
            let mut group = ManeuverGroup::new("maneuvuergroup_from_catalog", 1, false);
            for actor in actor_list {
                group.add_actor(actor);
            }
            group.add_catalog_reference(reference.inner.clone());
            slf.borrow_mut()
                .inner
                .add_maneuver_group(group, start, stop, parameters)
                .map_err(map_engine_error)?;
        } else {
            return Err(PyTypeError::new_err(
                "maneuver input is not of type Maneuver",
            ));
        }
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let (xml, warnings) = self
            .inner
            .to_xml_with_warnings(state::current_version())
            .map_err(map_engine_error)?;
        emit_warnings(py, &warnings)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        StoryBoard::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        let version = state::current_version();
        if version.major() == 1
            && version.minor() <= 1
            && (self.inner.stories().is_empty() || other.inner.stories().is_empty())
        {
            return self.inner.to_xml(version).ok() == other.inner.to_xml(version).ok();
        }
        self.inner.init() == other.inner.init()
            && stories_equal(self.inner.stories(), other.inner.stories(), version)
            && self.inner.effective_stop_trigger(version)
                == other.inner.effective_stop_trigger(version)
    }

    #[getter]
    fn init(&self) -> PyInit {
        PyInit {
            inner: self.inner.init().clone(),
        }
    }

    #[getter]
    fn stories(&self, py: Python<'_>) -> PyResult<Vec<Py<PyStory>>> {
        self.inner
            .stories()
            .iter()
            .cloned()
            .map(|inner| Py::new(py, PyStory { inner }))
            .collect()
    }

    #[getter]
    fn stoptrigger(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.effective_stop_trigger(state::current_version()) {
            Some(trigger) => trigger_to_py_any(py, trigger),
            None => Ok(py.None()),
        }
    }

    #[setter]
    fn set_stoptrigger(&mut self, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        let version = state::current_version();
        let value = match value.filter(|value| !value.is_none()) {
            Some(value) => Some(trigger_from_any(value.py(), value).map_err(|_| {
                PyTypeError::new_err("stoptrigger must be None, _TriggerType, or _ValueTriggerType")
            })?),
            None => {
                if version.major() == 1 && version.minor() <= 2 {
                    return Err(PyValueError::new_err(
                        "stoptrigger cannot be None for OpenSCENARIO version 1.2 or less",
                    ));
                }
                None
            }
        };
        self.inner.set_stop_trigger(value).map_err(map_engine_error)
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyActors>()?;
    module.add_class::<PyEvent>()?;
    module.add_class::<PyInit>()?;
    module.add_class::<PyManeuver>()?;
    module.add_class::<PyManeuverGroup>()?;
    module.add_class::<PyAct>()?;
    module.add_class::<PyStory>()?;
    module.add_class::<PyStoryBoard>()?;
    Ok(())
}

pub(crate) fn register_storyboard(module: &Bound<'_, PyModule>) -> PyResult<()> {
    register(module)?;
    Ok(())
}

pub(crate) fn storyboard_equals(
    left: &StoryBoard,
    right: &StoryBoard,
    version: sg_engine::xosc::OpenScenarioVersion,
) -> bool {
    if version.major() == 1
        && version.minor() <= 1
        && (left.stories().is_empty() || right.stories().is_empty())
    {
        return left.to_xml(version).ok() == right.to_xml(version).ok();
    }
    left.init() == right.init()
        && stories_equal(left.stories(), right.stories(), version)
        && left.effective_stop_trigger(version) == right.effective_stop_trigger(version)
}

fn stories_equal(
    left: &[Story],
    right: &[Story],
    version: sg_engine::xosc::OpenScenarioVersion,
) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            left == right || left.to_xml(version).ok() == right.to_xml(version).ok()
        })
}

impl_sg_version_methods!(
    PyActors,
    PyEvent,
    PyInit,
    PyManeuver,
    PyManeuverGroup,
    PyAct,
    PyStory,
    PyStoryBoard,
);
