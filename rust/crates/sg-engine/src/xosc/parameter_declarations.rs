use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::{RenderedXml, Warning};
use super::parameter::Parameter;
use super::version::OpenScenarioVersion;

/// Ordered OpenSCENARIO parameter declarations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParameterDeclarations {
    parameters: Vec<Parameter>,
}

impl ParameterDeclarations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> &mut Self {
        self.parameters.push(parameter);
        self
    }

    /// Return `None` when no parameters are present, matching the Python API.
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<Option<RenderedXml>, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        if !self.write_to(&mut writer, version, &mut warnings)? {
            return Ok(None);
        }

        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(Some(RenderedXml::new(xml, warnings)))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<bool, Error> {
        if self.parameters.is_empty() {
            return Ok(false);
        }

        writer
            .write_event(Event::Start(BytesStart::new("ParameterDeclarations")))
            .map_err(|error| {
                Error::xml(format!("failed to write ParameterDeclarations: {error}"))
            })?;
        for parameter in &self.parameters {
            parameter.write_to(writer, version, warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ParameterDeclarations")))
            .map_err(|error| {
                Error::xml(format!("failed to write ParameterDeclarations: {error}"))
            })?;

        Ok(true)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !node.has_tag_name("ParameterDeclarations") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `ParameterDeclarations`, found `{}`",
                    node.tag_name().name()
                ),
            ));
        }

        let mut declarations = Self::new();
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ParameterDeclaration") {
                declarations.add_parameter(Parameter::parse_node(child)?);
            }
        }
        Ok(declarations)
    }
}
