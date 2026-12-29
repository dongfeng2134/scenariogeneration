use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::license::required_attribute;
use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;

/// One signal state inside a traffic-light phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalState {
    signal_id: String,
    state: String,
}

impl TrafficSignalState {
    pub fn new(signal_id: impl Into<String>, state: impl Into<String>) -> Self {
        Self {
            signal_id: signal_id.into(),
            state: state.into(),
        }
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![
            ("trafficSignalId", self.signal_id.as_str()),
            ("state", self.state.as_str()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "trafficSignalId")?,
            required_attribute(node, "state")?,
        ))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer<Vec<u8>>) -> Result<(), Error> {
        let mut element = BytesStart::new("TrafficSignalState");
        for (name, value) in self.attributes() {
            element.push_attribute((name, value));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write TrafficSignalState: {error}")))
    }
}

/// Traffic-light phase.
#[derive(Debug, Clone)]
pub struct Phase {
    name: String,
    duration: NumericValue,
    signal_states: Vec<TrafficSignalState>,
    traffic_group_state: Option<String>,
}

impl Phase {
    pub fn new(
        name: impl Into<String>,
        duration: NumericValue,
        traffic_group_state: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            duration,
            signal_states: Vec::new(),
            traffic_group_state,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn duration(&self) -> &NumericValue {
        &self.duration
    }

    pub fn signal_states(&self) -> &[TrafficSignalState] {
        &self.signal_states
    }

    pub fn traffic_group_state(&self) -> Option<&str> {
        self.traffic_group_state.as_deref()
    }

    pub fn add_signal_state(
        &mut self,
        signal_id: impl Into<String>,
        state: impl Into<String>,
    ) -> &mut Self {
        self.signal_states
            .push(TrafficSignalState::new(signal_id, state));
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            ("duration".to_owned(), self.duration.python_string()),
        ]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let group = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("TrafficeSignalGroupState"))
            .map(|child| required_attribute(child, "state").map(str::to_owned))
            .transpose()?;
        let mut phase = Self::new(
            required_attribute(node, "name")?,
            NumericValue::parse(required_attribute(node, "duration")?)?,
            group,
        );
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("TrafficSignalState") {
                phase
                    .signal_states
                    .push(TrafficSignalState::parse_node(child)?);
            }
        }
        Ok(phase)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new("Phase");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Phase: {error}")))?;
        for state in &self.signal_states {
            state.write_to(writer)?;
        }
        if let Some(state) = &self.traffic_group_state {
            if 1 >= version.major() && 1 >= version.minor() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "TrafficSignalGroupStage was added in OSC 1.2.",
                ));
            }
            let mut group = BytesStart::new("TrafficeSignalGroupState");
            group.push_attribute(("state", state.as_str()));
            writer.write_event(Event::Empty(group)).map_err(|error| {
                Error::xml(format!("failed to write TrafficeSignalGroupState: {error}"))
            })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Phase")))
            .map_err(|error| Error::xml(format!("failed to write Phase: {error}")))
    }
}

impl PartialEq for Phase {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.duration.python_string() == other.duration.python_string()
            && self.signal_states == other.signal_states
    }
}

impl Eq for Phase {}

/// Traffic-light controller containing phases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalController {
    name: String,
    delay: Option<String>,
    reference: Option<String>,
    phases: Vec<Phase>,
}

impl TrafficSignalController {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            delay: None,
            reference: None,
            phases: Vec::new(),
        }
    }

    pub fn with_delay(mut self, delay: impl Into<String>) -> Self {
        self.delay = Some(delay.into());
        self
    }

    pub fn with_reference(mut self, reference: impl Into<String>) -> Self {
        self.reference = Some(reference.into());
        self
    }

    pub fn add_phase(&mut self, phase: Phase) -> &mut Self {
        self.phases.push(phase);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("name".to_owned(), self.name.clone())];
        if let Some(delay) = &self.delay {
            attributes.push(("delay".to_owned(), delay.clone()));
        }
        if let Some(reference) = &self.reference
            && !reference.is_empty()
        {
            attributes.push(("reference".to_owned(), reference.clone()));
        }
        attributes
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut element = BytesStart::new("TrafficSignalController");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer.write_event(Event::Start(element)).map_err(|error| {
            Error::xml(format!("failed to write TrafficSignalController: {error}"))
        })?;
        for phase in &self.phases {
            phase.write_to(&mut writer, version)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("TrafficSignalController")))
            .map_err(|error| {
                Error::xml(format!("failed to write TrafficSignalController: {error}"))
            })?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let mut controller = Self::new(required_attribute(root, "name")?);
        controller.delay = root.attribute("delay").map(str::to_owned);
        controller.reference = root.attribute("reference").map(str::to_owned);
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("Phase") {
                controller.phases.push(Phase::parse_node(child)?);
            }
        }
        Ok(controller)
    }
}
