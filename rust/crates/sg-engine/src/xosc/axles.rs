use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::axle::Axle;
use super::diagnostics::RenderedXml;
use super::version::OpenScenarioVersion;

/// Front, rear, and optional additional axles of a vehicle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Axles {
    front_axle: Option<Axle>,
    rear_axle: Axle,
    additional_axles: Vec<Axle>,
}

impl Axles {
    pub fn new(front_axle: Option<Axle>, rear_axle: Axle) -> Self {
        Self {
            front_axle,
            rear_axle,
            additional_axles: Vec::new(),
        }
    }

    pub fn front_axle(&self) -> Option<&Axle> {
        self.front_axle.as_ref()
    }

    pub fn rear_axle(&self) -> &Axle {
        &self.rear_axle
    }

    pub fn additional_axles(&self) -> &[Axle] {
        &self.additional_axles
    }

    pub fn add_additional_axle(&mut self, axle: Axle) -> &mut Self {
        self.additional_axles.push(axle);
        self
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, version)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, Vec::new()))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if self.front_axle.is_none() && 1 >= version.major() && 2 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "A front axle is required for OSC versions up to 1.2.",
            ));
        }

        writer
            .write_event(Event::Start(BytesStart::new("Axles")))
            .map_err(|error| Error::xml(format!("failed to write Axles: {error}")))?;
        if let Some(front_axle) = &self.front_axle {
            front_axle.write_to(writer, "FrontAxle")?;
        }
        self.rear_axle.write_to(writer, "RearAxle")?;
        for axle in &self.additional_axles {
            axle.write_to(writer, "AdditionalAxle")?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Axles")))
            .map_err(|error| Error::xml(format!("failed to write Axles: {error}")))?;

        Ok(())
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("Axles") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `Axles`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let mut front_axle = None;
        let mut rear_axle = None;
        let mut additional_axles = Vec::new();
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("FrontAxle") {
                front_axle = Some(Axle::parse_node(child)?);
            } else if child.has_tag_name("RearAxle") {
                rear_axle = Some(Axle::parse_node(child)?);
            } else if child.has_tag_name("AdditionalAxle") {
                additional_axles.push(Axle::parse_node(child)?);
            }
        }

        let Some(rear_axle) = rear_axle else {
            return Err(Error::missing_field("RearAxle", "Axles"));
        };
        let mut axles = Self::new(front_axle, rear_axle);
        axles.additional_axles = additional_axles;
        Ok(axles)
    }
}
