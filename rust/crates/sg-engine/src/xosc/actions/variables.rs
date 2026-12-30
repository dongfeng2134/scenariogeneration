use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

/// Adds a value to an OpenSCENARIO parameter (deprecated in 1.2).
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterAddAction {
    parameter_ref: String,
    value: NumericValue,
}

impl ParameterAddAction {
    pub fn new(parameter_ref: impl Into<String>, value: NumericValue) -> Self {
        Self {
            parameter_ref: parameter_ref.into(),
            value,
        }
    }

    pub fn parameter_ref(&self) -> &str {
        &self.parameter_ref
    }

    pub fn value(&self) -> &NumericValue {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.python_string())]
    }
}

impl ActionCodec for ParameterAddAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() > 1 {
            return Err(xml::version_error(
                "ParameterAddAction was deprecated in OSC 1.2, please use VariableAddAction instead",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "ParameterAction",
            &[("parameterRef".to_owned(), self.parameter_ref.clone())],
        )?;
        xml::write_start(writer, "ModifyAction", &[])?;
        xml::write_start(writer, "Rule", &[])?;
        xml::write_empty(writer, "AddValue", &self.attributes())?;
        xml::write_end(writer, "Rule")?;
        xml::write_end(writer, "ModifyAction")?;
        xml::write_end(writer, "ParameterAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "ParameterAction")?;
        let value = xml::path(action, &["ModifyAction", "Rule", "AddValue"])?;
        Ok(Self::new(
            required_attribute(action, "parameterRef")?,
            NumericValue::parse(required_attribute(value, "value")?)?,
        ))
    }
}
impl_action_api!(ParameterAddAction);

/// Multiplies an OpenSCENARIO parameter (deprecated in 1.2).
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterMultiplyAction {
    parameter_ref: String,
    value: NumericValue,
}

impl ParameterMultiplyAction {
    pub fn new(parameter_ref: impl Into<String>, value: NumericValue) -> Self {
        Self {
            parameter_ref: parameter_ref.into(),
            value,
        }
    }

    pub fn parameter_ref(&self) -> &str {
        &self.parameter_ref
    }

    pub fn value(&self) -> &NumericValue {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.python_string())]
    }
}

impl ActionCodec for ParameterMultiplyAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() > 1 {
            return Err(xml::version_error(
                "ParameterMultiplyAction was deprecated in OSC 1.2, please use VariableMultiplyAction instead",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "ParameterAction",
            &[("parameterRef".to_owned(), self.parameter_ref.clone())],
        )?;
        xml::write_start(writer, "ModifyAction", &[])?;
        xml::write_start(writer, "Rule", &[])?;
        xml::write_empty(writer, "MultiplyByValue", &self.attributes())?;
        xml::write_end(writer, "Rule")?;
        xml::write_end(writer, "ModifyAction")?;
        xml::write_end(writer, "ParameterAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "ParameterAction")?;
        let value = xml::path(action, &["ModifyAction", "Rule", "MultiplyByValue"])?;
        Ok(Self::new(
            required_attribute(action, "parameterRef")?,
            NumericValue::parse(required_attribute(value, "value")?)?,
        ))
    }
}
impl_action_api!(ParameterMultiplyAction);

/// Sets an OpenSCENARIO parameter to a literal value (deprecated in 1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterSetAction {
    parameter_ref: String,
    value: String,
}

impl ParameterSetAction {
    pub fn new(parameter_ref: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            parameter_ref: parameter_ref.into(),
            value: value.into(),
        }
    }

    pub fn parameter_ref(&self) -> &str {
        &self.parameter_ref
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.clone())]
    }
}

impl ActionCodec for ParameterSetAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() > 1 {
            return Err(xml::version_error(
                "ParameterSetAction was deprecated in OSC 1.2, please use VariableSetAction instead",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "ParameterAction",
            &[("parameterRef".to_owned(), self.parameter_ref.clone())],
        )?;
        xml::write_empty(writer, "SetAction", &self.attributes())?;
        xml::write_end(writer, "ParameterAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "ParameterAction")?;
        let value = xml::child(action, "SetAction")?;
        Ok(Self::new(
            required_attribute(action, "parameterRef")?,
            required_attribute(value, "value")?,
        ))
    }
}
impl_action_api!(ParameterSetAction);

/// Adds a value to an OpenSCENARIO variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableAddAction {
    variable_ref: String,
    value: String,
}

impl VariableAddAction {
    pub fn new(variable_ref: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            variable_ref: variable_ref.into(),
            value: value.into(),
        }
    }

    pub fn variable_ref(&self) -> &str {
        &self.variable_ref
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.clone())]
    }
}

impl ActionCodec for VariableAddAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(xml::version_error("VariableActions were added in OSC 1.2"));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "VariableAction",
            &[("variableRef".to_owned(), self.variable_ref.clone())],
        )?;
        xml::write_start(writer, "ModifyAction", &[])?;
        xml::write_start(writer, "Rule", &[])?;
        xml::write_empty(writer, "AddValue", &self.attributes())?;
        xml::write_end(writer, "Rule")?;
        xml::write_end(writer, "ModifyAction")?;
        xml::write_end(writer, "VariableAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "VariableAction")?;
        let value = xml::path(action, &["ModifyAction", "Rule", "AddValue"])?;
        Ok(Self::new(
            required_attribute(action, "variableRef")?,
            required_attribute(value, "value")?,
        ))
    }
}
impl_action_api!(VariableAddAction);

/// Multiplies an OpenSCENARIO variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableMultiplyAction {
    variable_ref: String,
    value: String,
}

impl VariableMultiplyAction {
    pub fn new(variable_ref: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            variable_ref: variable_ref.into(),
            value: value.into(),
        }
    }

    pub fn variable_ref(&self) -> &str {
        &self.variable_ref
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.clone())]
    }
}

impl ActionCodec for VariableMultiplyAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(xml::version_error("VariableActions were added in OSC 1.2"));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "VariableAction",
            &[("variableRef".to_owned(), self.variable_ref.clone())],
        )?;
        xml::write_start(writer, "ModifyAction", &[])?;
        xml::write_start(writer, "Rule", &[])?;
        xml::write_empty(writer, "MultiplyByValue", &self.attributes())?;
        xml::write_end(writer, "Rule")?;
        xml::write_end(writer, "ModifyAction")?;
        xml::write_end(writer, "VariableAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "VariableAction")?;
        let value = xml::path(action, &["ModifyAction", "Rule", "MultiplyByValue"])?;
        Ok(Self::new(
            required_attribute(action, "variableRef")?,
            required_attribute(value, "value")?,
        ))
    }
}
impl_action_api!(VariableMultiplyAction);

/// Sets an OpenSCENARIO variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableSetAction {
    variable_ref: String,
    value: String,
}

impl VariableSetAction {
    pub fn new(variable_ref: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            variable_ref: variable_ref.into(),
            value: value.into(),
        }
    }

    pub fn variable_ref(&self) -> &str {
        &self.variable_ref
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.clone())]
    }
}

impl ActionCodec for VariableSetAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            return Err(xml::version_error("VariableActions were added in OSC 1.2"));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "VariableAction",
            &[("variableRef".to_owned(), self.variable_ref.clone())],
        )?;
        xml::write_empty(writer, "SetAction", &self.attributes())?;
        xml::write_end(writer, "VariableAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "VariableAction")?;
        let value = xml::child(action, "SetAction")?;
        Ok(Self::new(
            required_attribute(action, "variableRef")?,
            required_attribute(value, "value")?,
        ))
    }
}
impl_action_api!(VariableSetAction);
