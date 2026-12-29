use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::Warning;
use super::enums::RouteStrategy;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter::Parameter;
use super::parameter_declarations::ParameterDeclarations;
use super::position_basic::Position;
use super::position_shape::TrajectoryShape;
use super::version::OpenScenarioVersion;

/// Waypoint used by a Route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waypoint {
    position: Box<Position>,
    route_strategy: RouteStrategy,
}

impl Waypoint {
    pub fn new(position: Position, route_strategy: RouteStrategy) -> Self {
        Self {
            position: Box::new(position),
            route_strategy,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        Ok(vec![(
            "routeStrategy".to_owned(),
            self.route_strategy.wire_name(version)?.0.to_owned(),
        )])
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn route_strategy(&self) -> &RouteStrategy {
        &self.route_strategy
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
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Position"))
            .ok_or_else(|| Error::missing_field("Position", "Waypoint"))?;
        Ok(Self::new(
            Position::parse_node(position, version)?,
            RouteStrategy::parse(required_attribute(node, "routeStrategy")?)?,
        ))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new("Waypoint");
        for (name, value) in self.attributes(version)? {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Waypoint: {error}")))?;
        self.position
            .write_to_with_warnings(writer, "Position", version, warnings)?;
        writer
            .write_event(Event::End(BytesEnd::new("Waypoint")))
            .map_err(|error| Error::xml(format!("failed to write Waypoint: {error}")))
    }
}

/// OpenSCENARIO Route catalog entry.
#[derive(Debug, Clone)]
pub struct Route {
    name: String,
    closed: bool,
    waypoints: Vec<Waypoint>,
    parameters: ParameterDeclarations,
}

impl Route {
    pub fn new(name: impl Into<String>, closed: bool) -> Self {
        Self {
            name: name.into(),
            closed,
            waypoints: Vec::new(),
            parameters: ParameterDeclarations::new(),
        }
    }

    pub fn add_waypoint(&mut self, position: Position, route_strategy: RouteStrategy) -> &mut Self {
        self.waypoints.push(Waypoint::new(position, route_strategy));
        self
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    pub fn waypoints(&self) -> &[Waypoint] {
        &self.waypoints
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            (
                "closed".to_owned(),
                if self.closed { "true" } else { "false" }.to_owned(),
            ),
        ]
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
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        root: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut route = Self::new(
            required_attribute(root, "name")?,
            parse_bool(required_attribute(root, "closed")?)?,
        );
        if let Some(parameters) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
        {
            route.parameters = ParameterDeclarations::parse_node(parameters)?;
        }
        for child in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Waypoint"))
        {
            route.waypoints.push(Waypoint::parse_node(child, version)?);
        }
        Ok(route)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if self.waypoints.len() < 2 {
            return Err(Error::validation("Too few waypoints"));
        }
        let mut element = BytesStart::new("Route");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Route: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        for waypoint in &self.waypoints {
            waypoint.write_to(writer, version, warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Route")))
            .map_err(|error| Error::xml(format!("failed to write Route: {error}")))
    }
}

impl PartialEq for Route {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.closed == other.closed
            && self.waypoints == other.waypoints
            && self.parameters == other.parameters
    }
}
impl Eq for Route {}

/// OpenSCENARIO Trajectory catalog entry.
#[derive(Debug, Clone)]
pub struct Trajectory {
    name: String,
    closed: bool,
    shape: Option<Box<TrajectoryShape>>,
    parameters: ParameterDeclarations,
}

impl Trajectory {
    pub fn new(name: impl Into<String>, closed: bool) -> Self {
        Self {
            name: name.into(),
            closed,
            shape: None,
            parameters: ParameterDeclarations::new(),
        }
    }

    pub fn add_shape(&mut self, shape: TrajectoryShape) -> &mut Self {
        self.shape = Some(Box::new(shape));
        self
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    pub fn shape(&self) -> Option<&TrajectoryShape> {
        self.shape.as_deref()
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            (
                "closed".to_owned(),
                if self.closed { "true" } else { "false" }.to_owned(),
            ),
        ]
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
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        root: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let shape_node = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Shape"))
            .ok_or_else(|| Error::missing_field("Shape", "Trajectory"))?;
        let shape = TrajectoryShape::parse_node(shape_node, version)?;
        let parameters = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
            .map(ParameterDeclarations::parse_node)
            .transpose()?
            .unwrap_or_else(ParameterDeclarations::new);
        let mut trajectory = Self::new(
            required_attribute(root, "name")?,
            parse_bool(required_attribute(root, "closed")?)?,
        );
        trajectory.shape = Some(Box::new(shape));
        trajectory.parameters = parameters;
        Ok(trajectory)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new("Trajectory");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Trajectory: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        let Some(shape) = &self.shape else {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No shape has been added to the trajectory",
            ));
        };
        shape.write_to(writer, version, warnings)?;
        writer
            .write_event(Event::End(BytesEnd::new("Trajectory")))
            .map_err(|error| Error::xml(format!("failed to write Trajectory: {error}")))
    }
}

impl PartialEq for Trajectory {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.closed == other.closed
            && self.shape == other.shape
            && self.parameters == other.parameters
    }
}
impl Eq for Trajectory {}

/// Polygon used by TrafficArea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polygon {
    positions: Vec<Position>,
}

impl Polygon {
    pub fn new(positions: Vec<Position>) -> Result<Self, Error> {
        if positions.len() < 3 {
            return Err(Error::validation("Polygon must have at least 3 positions"));
        }
        let first = std::mem::discriminant(&positions[0]);
        if positions
            .iter()
            .any(|position| std::mem::discriminant(position) != first)
        {
            return Err(Error::named_exception(
                "TypeError",
                "All positions in Polygon must be of the same type",
            ));
        }
        Ok(Self { positions })
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if !(1 <= version.major() && 3 <= version.minor()) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Polygon was introduced in OpenSCENARIO V1.3",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        writer
            .write_event(Event::Start(BytesStart::new("Polygon")))
            .map_err(|error| Error::xml(format!("failed to write Polygon: {error}")))?;
        for position in &self.positions {
            position.write_to_with_warnings(&mut writer, "Position", version, &mut warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Polygon")))
            .map_err(|error| Error::xml(format!("failed to write Polygon: {error}")))?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub fn positions(&self) -> &[Position] {
        &self.positions
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let mut positions = Vec::new();
        for child in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Position"))
        {
            positions.push(Position::parse_node(child, version)?);
        }
        Self::new(positions)
    }
}

/// One cursor in a RoadRange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoadCursor {
    road_id: String,
    s: String,
    lanes: Vec<String>,
}

impl RoadCursor {
    pub fn new(road_id: impl Into<String>, s: impl Into<String>, lanes: Vec<String>) -> Self {
        Self {
            road_id: road_id.into(),
            s: s.into(),
            lanes,
        }
    }

    pub fn road_id(&self) -> &str {
        &self.road_id
    }

    pub fn s(&self) -> &str {
        &self.s
    }

    pub fn lanes(&self) -> &[String] {
        &self.lanes
    }
}

/// OpenSCENARIO RoadRange.
#[derive(Debug, Clone)]
pub struct RoadRange {
    length: Option<NumericValue>,
    cursors: Vec<RoadCursor>,
}

impl PartialEq for RoadRange {
    fn eq(&self, other: &Self) -> bool {
        self.length.as_ref().map(NumericValue::python_string)
            == other.length.as_ref().map(NumericValue::python_string)
            && self.cursors == other.cursors
    }
}
impl Eq for RoadRange {}

impl RoadRange {
    pub fn new(length: Option<NumericValue>, cursors: Vec<RoadCursor>) -> Self {
        Self { length, cursors }
    }

    pub fn add_cursor(&mut self, cursor: RoadCursor) -> &mut Self {
        self.cursors.push(cursor);
        self
    }

    pub fn length(&self) -> Option<&NumericValue> {
        self.length.as_ref()
    }

    pub fn cursors(&self) -> &[RoadCursor] {
        &self.cursors
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(length) = &self.length {
            attributes.push(("length".to_owned(), length.python_string()));
        }
        attributes
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        if !(1 <= version.major() && 3 <= version.minor()) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "RoadRange was introduced in OpenSCENARIO V1.3",
            ));
        }
        if self.cursors.len() < 2 {
            return Err(Error::validation(
                "At least two road cursors are required for a RoadRange",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        let mut root = BytesStart::new("RoadRange");
        for (name, value) in self.attributes() {
            root.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write RoadRange: {error}")))?;
        for cursor in &self.cursors {
            let mut element = BytesStart::new("RoadCursor");
            element.push_attribute(("roadId", cursor.road_id.as_str()));
            element.push_attribute(("s", cursor.s.as_str()));
            writer
                .write_event(Event::Start(element))
                .map_err(|error| Error::xml(format!("failed to write RoadCursor: {error}")))?;
            for lane in &cursor.lanes {
                let mut lane_element = BytesStart::new("Lane");
                lane_element.push_attribute(("id", lane.as_str()));
                writer
                    .write_event(Event::Empty(lane_element))
                    .map_err(|error| Error::xml(format!("failed to write Lane: {error}")))?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("RoadCursor")))
                .map_err(|error| Error::xml(format!("failed to write RoadCursor: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("RoadRange")))
            .map_err(|error| Error::xml(format!("failed to write RoadRange: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let length = root
            .attribute("length")
            .map(NumericValue::parse)
            .transpose()?;
        let mut cursors = Vec::new();
        for cursor in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("RoadCursor"))
        {
            let road_id = cursor.attribute("roadId").unwrap_or("").to_owned();
            let s = NumericValue::parse(cursor.attribute("s").unwrap_or("0.0"))?.python_string();
            let mut lanes = Vec::new();
            for lane in cursor
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("Lane"))
            {
                lanes.push(lane.attribute("id").unwrap_or("").to_owned());
            }
            cursors.push(RoadCursor::new(road_id, s, lanes));
        }
        Ok(Self::new(length, cursors))
    }
}

fn parse_bool(value: &str) -> Result<bool, Error> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(Error::invalid_attribute("closed", value, "a boolean")),
    }
}
