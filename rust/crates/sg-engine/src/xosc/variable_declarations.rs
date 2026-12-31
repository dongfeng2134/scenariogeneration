use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::RenderedXml;
use super::variable::Variable;
use super::version::OpenScenarioVersion;

/// Ordered OpenSCENARIO variable declarations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VariableDeclarations {
    variables: Vec<Variable>,
}

impl VariableDeclarations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    pub fn add_variable(&mut self, variable: Variable) -> &mut Self {
        self.variables.push(variable);
        self
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        if version.minor() < 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Variables were introduced in OSC 1.2",
            ));
        }

        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        writer
            .write_event(Event::Start(BytesStart::new("VariableDeclarations")))
            .map_err(|error| {
                Error::xml(format!("failed to write VariableDeclarations: {error}"))
            })?;
        for variable in &self.variables {
            variable.write_to(&mut writer, version, &mut warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("VariableDeclarations")))
            .map_err(|error| {
                Error::xml(format!("failed to write VariableDeclarations: {error}"))
            })?;

        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("VariableDeclarations") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `VariableDeclarations`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let mut declarations = Self::new();
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("VariableDeclaration") {
                declarations.add_variable(Variable::parse_node(child)?);
            }
        }
        Ok(declarations)
    }
}
