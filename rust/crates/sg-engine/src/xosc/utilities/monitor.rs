use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
use super::common::{UtilityCodec, impl_utility_api};
use super::xml;

/// Named boolean monitor declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    name: String,
    value: bool,
}

impl Monitor {
    pub fn new(name: impl Into<String>, value: bool) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn value(&self) -> bool {
        self.value
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            ("value".to_owned(), xml::bool_string(self.value)),
        ]
    }
}

impl UtilityCodec for Monitor {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 3 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "MonitorDeclaration was introduced in OpenSCENARIO V1.3",
            ));
        }
        xml::empty(writer, "MonitorDeclaration", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let name = node
            .attribute("name")
            .ok_or_else(|| Error::validation("Monitor must have a name attribute"))?;
        let value = node
            .attribute("value")
            .ok_or_else(|| Error::validation("Monitor must have a value attribute"))?;
        Ok(Self::new(name, xml::parse_bool(value)?))
    }
}
impl_utility_api!(Monitor);

/// Collection of scenario monitor declarations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MonitorDeclarations {
    monitors: Vec<Monitor>,
}

impl MonitorDeclarations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_monitor(&mut self, monitor: Monitor) -> &mut Self {
        self.monitors.push(monitor);
        self
    }

    pub fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }
}

impl UtilityCodec for MonitorDeclarations {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 3 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Monitors were introduced in OSC 1.3",
            ));
        }
        if self.monitors.is_empty() {
            xml::empty(writer, "MonitorDeclarations", &[])
        } else {
            xml::start(writer, "MonitorDeclarations", &[])?;
            for monitor in &self.monitors {
                monitor.write_xml(writer, version, &mut Vec::new())?;
            }
            xml::end(writer, "MonitorDeclarations")
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut declarations = Self::new();
        for monitor in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("MonitorDeclaration"))
        {
            declarations.monitors.push(UtilityCodec::parse_node(
                monitor,
                OpenScenarioVersion::latest(),
            )?);
        }
        Ok(declarations)
    }
}
impl_utility_api!(MonitorDeclarations);
