use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

/// Simulator-defined command action.
#[derive(Debug, Clone)]
pub struct CustomCommandAction {
    command_type: String,
    content: String,
}

impl CustomCommandAction {
    pub fn new(command_type: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            command_type: command_type.into(),
            content: content.into(),
        }
    }

    pub fn command_type(&self) -> &str {
        &self.command_type
    }

    pub fn content(&self) -> &str {
        &self.content
    }
}

impl PartialEq for CustomCommandAction {
    fn eq(&self, other: &Self) -> bool {
        self.command_type == other.command_type
    }
}
impl Eq for CustomCommandAction {}

impl ActionCodec for CustomCommandAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        _version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_text_element(
            writer,
            "CustomCommandAction",
            &[("type".to_owned(), self.command_type.clone())],
            &self.content,
        )
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if !node.has_tag_name("CustomCommandAction") {
            return Err(Error::named_exception(
                "NotAValidElement",
                format!(
                    "Expected \"CustomCommandAction\" element, received \"{}\".",
                    node.tag_name().name()
                ),
            ));
        }
        let Some(command_type) = node.attribute("type") else {
            return Err(Error::named_exception(
                "NotAValidElement",
                "CustomCommandAction is missing required argument \"type\".",
            ));
        };
        Ok(Self::new(command_type, node.text().unwrap_or("")))
    }
}
impl_action_api!(CustomCommandAction);

/// Container for simulator-defined custom command actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDefinedAction {
    custom_command: CustomCommandAction,
}

impl UserDefinedAction {
    pub fn new(custom_command: CustomCommandAction) -> Self {
        Self { custom_command }
    }

    pub fn custom_command(&self) -> &CustomCommandAction {
        &self.custom_command
    }
}

impl ActionCodec for UserDefinedAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "UserDefinedAction", &[])?;
        self.custom_command.write_xml(writer, version, warnings)?;
        xml::write_end(writer, "UserDefinedAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let custom_command = xml::child(node, "CustomCommandAction")?;
        CustomCommandAction::parse_node(custom_command, version).map(Self::new)
    }
}
impl_action_api!(UserDefinedAction);

/// Sets a scenario monitor value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetMonitorAction {
    monitor_ref: String,
    value: bool,
}

impl SetMonitorAction {
    pub fn new(monitor_ref: impl Into<String>, value: bool) -> Self {
        Self {
            monitor_ref: monitor_ref.into(),
            value,
        }
    }

    pub fn monitor_ref(&self) -> &str {
        &self.monitor_ref
    }

    pub fn value(&self) -> bool {
        self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("monitorRef".to_owned(), self.monitor_ref.clone()),
            ("value".to_owned(), xml::bool_string(self.value)),
        ]
    }
}

impl ActionCodec for SetMonitorAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 3) {
            return Err(xml::version_error(
                "SetMonitorAction was introduced in OpenSCENARIO V1.3",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_empty(writer, "SetMonitorAction", &self.attributes())?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "SetMonitorAction")?;
        let monitor_ref = action.attribute("monitorRef").ok_or_else(|| {
            Error::named_exception(
                "NotAValidElement",
                "SetMonitorAction is missing required argument \"monitorRef\".",
            )
        })?;
        let value = action.attribute("value").ok_or_else(|| {
            Error::named_exception(
                "NotAValidElement",
                "SetMonitorAction is missing required argument \"value\".",
            )
        })?;
        Ok(Self::new(monitor_ref, xml::parse_bool(value)?))
    }
}
impl_action_api!(SetMonitorAction);
