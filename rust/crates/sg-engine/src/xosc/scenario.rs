use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event as XmlEvent};

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

use super::catalog::Catalog;
use super::diagnostics::Warning;
use super::entities::Entities;
use super::file_header::FileHeader;
use super::license::required_attribute;
use super::parameter_declarations::ParameterDeclarations;
use super::position_basic::Position;
use super::storyboard::StoryBoard;
use super::traffic_signal::TrafficSignalController;
use super::utilities::MonitorDeclarations;
use super::variable_declarations::VariableDeclarations;
use super::version::OpenScenarioVersion;

fn find_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

fn render_node(node: roxmltree::Node<'_, '_>) -> Result<String, Error> {
    let mut writer = Writer::new(Vec::new());
    append_node(&mut writer, node)?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

fn append_rendered(writer: &mut Writer<Vec<u8>>, xml: &str) -> Result<(), Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse generated XML: {error}")))?;
    append_node(writer, document.root_element())
}

fn append_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(XmlEvent::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in node.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(XmlEvent::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(XmlEvent::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}

fn finish(
    writer: Writer<Vec<u8>>,
    warnings: Vec<Warning>,
) -> Result<(String, Vec<Warning>), Error> {
    let xml = String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
    Ok((xml, warnings))
}

fn write_empty(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(XmlEvent::Empty(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

fn write_start(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(XmlEvent::Start(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

fn write_end(writer: &mut Writer<Vec<u8>>, name: &str) -> Result<(), Error> {
    writer
        .write_event(XmlEvent::End(BytesEnd::new(name)))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

/// OpenSCENARIO road network declaration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoadNetwork {
    road_file: Option<String>,
    scene_graph_file: Option<String>,
    traffic_signals: Vec<TrafficSignalController>,
    used_area_positions: Vec<Position>,
}

impl RoadNetwork {
    pub fn new(
        road_file: Option<impl Into<String>>,
        scene_graph_file: Option<impl Into<String>>,
    ) -> Self {
        Self {
            road_file: road_file.map(Into::into),
            scene_graph_file: scene_graph_file.map(Into::into),
            traffic_signals: Vec::new(),
            used_area_positions: Vec::new(),
        }
    }

    pub fn road_file(&self) -> Option<&str> {
        self.road_file.as_deref()
    }
    pub fn scene_graph_file(&self) -> Option<&str> {
        self.scene_graph_file.as_deref()
    }
    pub fn traffic_signals(&self) -> &[TrafficSignalController] {
        &self.traffic_signals
    }
    pub fn used_area_positions(&self) -> &[Position] {
        &self.used_area_positions
    }

    pub fn add_traffic_signal_controller(
        &mut self,
        controller: TrafficSignalController,
    ) -> &mut Self {
        self.traffic_signals.push(controller);
        self
    }

    pub fn add_used_area_position(&mut self, position: Position) -> &mut Self {
        self.used_area_positions.push(position);
        self
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.used_area_positions.len() == 1 {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "To use \"usedArea\" more than 1 used_area_position is needed.",
            ));
        }
        if self.used_area_positions.len() > 1 && version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "UsedArea is not supported in OpenSCENARIO V1.0, was introduced in OpenSCENARIO V1.1",
            ));
        }

        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(&mut writer, "RoadNetwork", &[])?;
        if let Some(road_file) = &self.road_file {
            write_empty(
                &mut writer,
                "LogicFile",
                &[("filepath".to_owned(), road_file.clone())],
            )?;
        }
        if let Some(scene_graph_file) = &self.scene_graph_file {
            write_empty(
                &mut writer,
                "SceneGraphFile",
                &[("filepath".to_owned(), scene_graph_file.clone())],
            )?;
        }
        if !self.traffic_signals.is_empty() {
            write_start(&mut writer, "TrafficSignals", &[])?;
            for controller in &self.traffic_signals {
                let xml = controller.to_xml(version)?;
                append_rendered(&mut writer, &xml)?;
            }
            write_end(&mut writer, "TrafficSignals")?;
        }
        if self.used_area_positions.len() > 1 {
            write_start(&mut writer, "UsedArea", &[])?;
            for position in &self.used_area_positions {
                let (xml, mut position_warnings) =
                    position.to_xml_with_warnings("Position", version)?;
                warnings.append(&mut position_warnings);
                append_rendered(&mut writer, &xml)?;
            }
            write_end(&mut writer, "UsedArea")?;
        }
        write_end(&mut writer, "RoadNetwork")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let mut network = Self {
            road_file: root
                .children()
                .find(|child| child.is_element() && child.has_tag_name("LogicFile"))
                .map(|node| required_attribute(node, "filepath").map(str::to_owned))
                .transpose()?,
            scene_graph_file: root
                .children()
                .find(|child| child.is_element() && child.has_tag_name("SceneGraphFile"))
                .map(|node| required_attribute(node, "filepath").map(str::to_owned))
                .transpose()?,
            traffic_signals: Vec::new(),
            used_area_positions: Vec::new(),
        };
        if let Some(signals) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("TrafficSignals"))
        {
            for controller in signals
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("TrafficSignalController"))
            {
                network
                    .traffic_signals
                    .push(TrafficSignalController::parse_xml(&render_node(
                        controller,
                    )?)?);
            }
        }
        if let Some(used_area) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("UsedArea"))
        {
            for position in used_area
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("Position"))
            {
                network
                    .used_area_positions
                    .push(Position::parse_node(position, version)?);
            }
        }
        Ok(network)
    }
}

/// Complete OpenSCENARIO scenario document.
#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    header: FileHeader,
    parameters: ParameterDeclarations,
    entities: Entities,
    storyboard: StoryBoard,
    road_network: RoadNetwork,
    catalog: Catalog,
    variable_declarations: Option<VariableDeclarations>,
    monitor_declarations: Option<MonitorDeclarations>,
}

impl Scenario {
    #[expect(
        clippy::too_many_arguments,
        reason = "models the complete OpenSCENARIO document"
    )]
    pub fn new(
        header: FileHeader,
        parameters: ParameterDeclarations,
        entities: Entities,
        storyboard: StoryBoard,
        road_network: RoadNetwork,
        catalog: Catalog,
        variable_declarations: Option<VariableDeclarations>,
        monitor_declarations: Option<MonitorDeclarations>,
    ) -> Result<Self, Error> {
        if header.version().minor() > 4 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                format!(
                    "OpenSCENARIO V1.{} is not supported. Max supported version is V1.4.",
                    header.version().minor()
                ),
            ));
        }
        Ok(Self {
            header,
            parameters,
            entities,
            storyboard,
            road_network,
            catalog,
            variable_declarations,
            monitor_declarations,
        })
    }

    pub fn header(&self) -> &FileHeader {
        &self.header
    }
    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }
    pub fn entities(&self) -> &Entities {
        &self.entities
    }
    pub fn storyboard(&self) -> &StoryBoard {
        &self.storyboard
    }
    pub fn road_network(&self) -> &RoadNetwork {
        &self.road_network
    }
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }
    pub fn variable_declarations(&self) -> Option<&VariableDeclarations> {
        self.variable_declarations.as_ref()
    }
    pub fn monitor_declarations(&self) -> Option<&MonitorDeclarations> {
        self.monitor_declarations.as_ref()
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        let mut root = BytesStart::new("OpenSCENARIO");
        root.push_attribute(("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"));
        root.push_attribute(("xsi:noNamespaceSchemaLocation", "OpenScenario.xsd"));
        writer
            .write_event(XmlEvent::Start(root))
            .map_err(|error| Error::xml(format!("failed to write OpenSCENARIO: {error}")))?;

        let mut header = self.header.clone();
        header.set_version(version);
        append_rendered(&mut writer, &header.to_xml()?)?;

        if let Some(parameters) = self.parameters.to_xml(version)? {
            let (xml, mut parameter_warnings) = parameters.into_parts();
            warnings.append(&mut parameter_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        if let Some(variables) = &self.variable_declarations {
            let rendered = variables.to_xml(version)?;
            let (xml, mut variable_warnings) = rendered.into_parts();
            warnings.append(&mut variable_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        if version.major() >= 1
            && version.minor() >= 3
            && let Some(monitors) = &self.monitor_declarations
        {
            let (xml, mut monitor_warnings) = monitors.to_xml_with_warnings(version)?;
            warnings.append(&mut monitor_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        append_rendered(&mut writer, &self.catalog.to_xml()?)?;
        let (xml, mut road_warnings) = self.road_network.to_xml_with_warnings(version)?;
        warnings.append(&mut road_warnings);
        append_rendered(&mut writer, &xml)?;
        let entities = self.entities.to_xml(version)?;
        let (xml, mut entity_warnings) = entities.into_parts();
        warnings.append(&mut entity_warnings);
        append_rendered(&mut writer, &xml)?;
        let (xml, mut storyboard_warnings) = self.storyboard.to_xml_with_warnings(version)?;
        warnings.append(&mut storyboard_warnings);
        append_rendered(&mut writer, &xml)?;

        write_end(&mut writer, "OpenSCENARIO")?;
        finish(writer, warnings)
    }

    pub fn write_xml(
        &self,
        filename: impl AsRef<std::path::Path>,
        pretty: bool,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        let xml = self.to_xml(version)?;
        crate::format::write_xml(&xml, filename, pretty, true)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        Self::parse_xml_with_profile(xml, CompatibilityProfile::Current)
    }

    pub fn parse_xml_with_profile(xml: &str, profile: CompatibilityProfile) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("OpenSCENARIO") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `OpenSCENARIO`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let header = FileHeader::parse_xml_with_profile(
            &render_node(find_child(root, "FileHeader")?)?,
            profile,
        )?;
        let version = header.version();
        let parameters = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
            .map(|node| ParameterDeclarations::parse_xml(&render_node(node)?))
            .transpose()?
            .unwrap_or_else(ParameterDeclarations::new);
        let variables = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("VariableDeclarations"))
            .map(|node| VariableDeclarations::parse_xml(&render_node(node)?))
            .transpose()?;
        let monitors = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("MonitorDeclarations"))
            .map(|node| MonitorDeclarations::parse_xml(&render_node(node)?, version))
            .transpose()?;
        let catalog = Catalog::parse_xml(&render_node(find_child(root, "CatalogLocations")?)?)?;
        let road_network =
            RoadNetwork::parse_xml(&render_node(find_child(root, "RoadNetwork")?)?, version)?;
        let entities = Entities::parse_xml(&render_node(find_child(root, "Entities")?)?)?;
        let storyboard =
            StoryBoard::parse_xml(&render_node(find_child(root, "Storyboard")?)?, version)?;
        Self::new(
            header,
            parameters,
            entities,
            storyboard,
            road_network,
            catalog,
            variables,
            monitors,
        )
    }
}
