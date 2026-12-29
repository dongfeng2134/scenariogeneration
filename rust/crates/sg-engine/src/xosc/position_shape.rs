use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::Warning;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::position_basic::Position;
use super::version::OpenScenarioVersion;

/// Longitudinal motion sample for OpenSCENARIO 1.4 trajectory vertices.
#[derive(Debug, Clone)]
pub struct Motion {
    speed_longitudinal: Option<NumericValue>,
    acceleration_longitudinal: Option<NumericValue>,
}

impl Motion {
    pub fn new(
        speed_longitudinal: Option<NumericValue>,
        acceleration_longitudinal: Option<NumericValue>,
    ) -> Result<Self, Error> {
        if speed_longitudinal.is_none() && acceleration_longitudinal.is_none() {
            return Err(Error::validation("Motion needs a speed or an acceleration"));
        }
        Ok(Self {
            speed_longitudinal,
            acceleration_longitudinal,
        })
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(speed) = &self.speed_longitudinal {
            attributes.push(("speed_longitudinal".to_owned(), speed.python_string()));
        }
        if let Some(acceleration) = &self.acceleration_longitudinal {
            attributes.push((
                "acceleration_longitudinal".to_owned(),
                acceleration.python_string(),
            ));
        }
        attributes
    }

    pub fn speed_longitudinal(&self) -> Option<&NumericValue> {
        self.speed_longitudinal.as_ref()
    }

    pub fn acceleration_longitudinal(&self) -> Option<&NumericValue> {
        self.acceleration_longitudinal.as_ref()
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
        Self::new(
            node.attribute("speed_longitudinal")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("acceleration_longitudinal")
                .map(NumericValue::parse)
                .transpose()?,
        )
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if !(1 <= version.major() && 4 <= version.minor()) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Motion requires OpenSCENARIO 1.4",
            ));
        }
        let mut element = BytesStart::new("Motion");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write Motion: {error}")))
    }
}

impl PartialEq for Motion {
    fn eq(&self, other: &Self) -> bool {
        self.speed_longitudinal
            .as_ref()
            .map(NumericValue::python_string)
            == other
                .speed_longitudinal
                .as_ref()
                .map(NumericValue::python_string)
            && self
                .acceleration_longitudinal
                .as_ref()
                .map(NumericValue::python_string)
                == other
                    .acceleration_longitudinal
                    .as_ref()
                    .map(NumericValue::python_string)
    }
}
impl Eq for Motion {}

/// A trajectory shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrajectoryShape {
    Polyline(Polyline),
    Clothoid(Clothoid),
    Nurbs(Nurbs),
    ClothoidSpline(ClothoidSpline),
}

impl TrajectoryShape {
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

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::Polyline(value) => value.write_to(writer, version, warnings),
            Self::Clothoid(value) => value.write_to(writer, version, warnings),
            Self::Nurbs(value) => value.write_to(writer, version, warnings),
            Self::ClothoidSpline(value) => value.write_to(writer, version, warnings),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        shape: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        for child in shape.children().filter(roxmltree::Node::is_element) {
            match child.tag_name().name() {
                "Polyline" => return Ok(Self::Polyline(Polyline::parse_node(child, version)?)),
                "Clothoid" => return Ok(Self::Clothoid(Clothoid::parse_node(child, version)?)),
                "Nurbs" => return Ok(Self::Nurbs(Nurbs::parse_node(child, version)?)),
                "ClothoidSpline" => {
                    return Ok(Self::ClothoidSpline(ClothoidSpline::parse_node(
                        child, version,
                    )?));
                }
                _ => {}
            }
        }
        Err(Error::named_exception(
            "NotAValidElement",
            "element is not a valid shape",
        ))
    }
}

/// Polyline trajectory shape.
#[derive(Debug, Clone)]
pub struct Polyline {
    times: Vec<NumericValue>,
    positions: Vec<Position>,
    motions: Vec<Option<Motion>>,
}

impl Polyline {
    pub fn new(
        times: Vec<NumericValue>,
        positions: Vec<Position>,
        motions: Option<Vec<Option<Motion>>>,
    ) -> Result<Self, Error> {
        if !times.is_empty() && times.len() < 2 {
            return Err(Error::validation("not enough time inputs"));
        }
        if positions.len() < 2 {
            return Err(Error::validation("not enough position inputs"));
        }
        if !times.is_empty() && times.len() != positions.len() {
            return Err(Error::validation(
                "time and positions are not the same length",
            ));
        }
        let motions = match motions {
            Some(motions) => {
                if motions.len() != positions.len() {
                    return Err(Error::validation(
                        "motions and positions are not the same length",
                    ));
                }
                motions
            }
            None => vec![None; positions.len()],
        };
        Ok(Self {
            times,
            positions,
            motions,
        })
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

    pub fn times(&self) -> &[NumericValue] {
        &self.times
    }

    pub fn positions(&self) -> &[Position] {
        &self.positions
    }

    pub fn motions(&self) -> &[Option<Motion>] {
        &self.motions
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let polyline = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Polyline"))
            .ok_or_else(|| Error::missing_field("Polyline", root.tag_name().name()))?;
        Self::parse_node(polyline, version)
    }

    pub(crate) fn parse_node(
        polyline: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut times = Vec::new();
        let mut positions = Vec::new();
        let mut motions = Vec::new();
        for vertex in polyline
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Vertex"))
        {
            if let Some(time) = vertex.attribute("time") {
                times.push(NumericValue::parse(time)?);
            }
            let position = vertex
                .children()
                .find(|child| child.is_element() && child.has_tag_name("Position"))
                .ok_or_else(|| Error::missing_field("Position", "Vertex"))?;
            positions.push(Position::parse_node(position, version)?);
            motions.push(
                vertex
                    .children()
                    .find(|child| child.is_element() && child.has_tag_name("Motion"))
                    .map(Motion::parse_node)
                    .transpose()?,
            );
        }
        Self::new(times, positions, Some(motions))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("Polyline")))
            .map_err(|error| Error::xml(format!("failed to write Polyline: {error}")))?;
        for (index, position) in self.positions.iter().enumerate() {
            let mut vertex = BytesStart::new("Vertex");
            if !self.times.is_empty() {
                vertex.push_attribute(("time", self.times[index].python_string().as_str()));
            }
            writer
                .write_event(Event::Start(vertex))
                .map_err(|error| Error::xml(format!("failed to write Vertex: {error}")))?;
            position.write_to_with_warnings(writer, "Position", version, warnings)?;
            if let Some(motion) = &self.motions[index] {
                motion.write_to(writer, version)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("Vertex")))
                .map_err(|error| Error::xml(format!("failed to write Vertex: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Polyline")))
            .map_err(|error| Error::xml(format!("failed to write Polyline: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))
    }
}

impl PartialEq for Polyline {
    fn eq(&self, other: &Self) -> bool {
        self.times
            .iter()
            .map(NumericValue::python_string)
            .collect::<Vec<_>>()
            == other
                .times
                .iter()
                .map(NumericValue::python_string)
                .collect::<Vec<_>>()
            && self.positions == other.positions
            && self.motions == other.motions
    }
}
impl Eq for Polyline {}

/// Clothoid trajectory shape.
#[derive(Debug, Clone)]
pub struct Clothoid {
    curvature: NumericValue,
    curvature_change: NumericValue,
    length: NumericValue,
    start_position: Box<Position>,
    start_time: Option<NumericValue>,
    stop_time: Option<NumericValue>,
}

impl Clothoid {
    pub fn new(
        curvature: NumericValue,
        curvature_change: NumericValue,
        length: NumericValue,
        start_position: Position,
        start_time: Option<NumericValue>,
        stop_time: Option<NumericValue>,
    ) -> Result<Self, Error> {
        if start_time.is_some() != stop_time.is_some() {
            return Err(Error::validation(
                "Both start and stoptime has to be set, or none of them",
            ));
        }
        Ok(Self {
            curvature,
            curvature_change,
            length,
            start_position: Box::new(start_position),
            start_time,
            stop_time,
        })
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("curvature".to_owned(), self.curvature.python_string()),
            (
                if version == OpenScenarioVersion::new(1, 0) {
                    "curvatureDot"
                } else {
                    "curvaturePrime"
                }
                .to_owned(),
                self.curvature_change.python_string(),
            ),
            ("length".to_owned(), self.length.python_string()),
        ];
        if let Some(start_time) = &self.start_time {
            attributes.push(("startTime".to_owned(), start_time.python_string()));
            if let Some(stop_time) = &self.stop_time {
                attributes.push(("stopTime".to_owned(), stop_time.python_string()));
            }
        }
        attributes
    }

    pub fn curvature(&self) -> &NumericValue {
        &self.curvature
    }

    pub fn curvature_change(&self) -> &NumericValue {
        &self.curvature_change
    }

    pub fn length(&self) -> &NumericValue {
        &self.length
    }

    pub fn start_position(&self) -> &Position {
        &self.start_position
    }

    pub fn start_time(&self) -> Option<&NumericValue> {
        self.start_time.as_ref()
    }

    pub fn stop_time(&self) -> Option<&NumericValue> {
        self.stop_time.as_ref()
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
        let root = document.root_element();
        let clothoid = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Clothoid"))
            .ok_or_else(|| Error::missing_field("Clothoid", root.tag_name().name()))?;
        Self::parse_node(clothoid, version)
    }

    pub(crate) fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let start_position = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Position"))
            .ok_or_else(|| Error::missing_field("Position", "Clothoid"))?;
        let curvature_change = node
            .attribute("curvaturePrime")
            .or_else(|| node.attribute("curvatureDot"))
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::XmlStructure,
                    "curatureDot or curvaturePrime not found in Clothoid",
                )
            })?;
        Self::new(
            NumericValue::parse(required_attribute(node, "curvature")?)?,
            NumericValue::parse(curvature_change)?,
            NumericValue::parse(required_attribute(node, "length")?)?,
            Position::parse_node(start_position, version)?,
            node.attribute("startTime")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("stopTime")
                .map(NumericValue::parse)
                .transpose()?,
        )
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))?;
        let mut element = BytesStart::new("Clothoid");
        for (name, value) in self.attributes(version) {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Clothoid: {error}")))?;
        self.start_position
            .write_to_with_warnings(writer, "Position", version, warnings)?;
        writer
            .write_event(Event::End(BytesEnd::new("Clothoid")))
            .map_err(|error| Error::xml(format!("failed to write Clothoid: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))
    }
}

impl PartialEq for Clothoid {
    fn eq(&self, other: &Self) -> bool {
        self.curvature.python_string() == other.curvature.python_string()
            && self.curvature_change.python_string() == other.curvature_change.python_string()
            && self.length.python_string() == other.length.python_string()
            && self.start_position == other.start_position
            && self.start_time.as_ref().map(NumericValue::python_string)
                == other.start_time.as_ref().map(NumericValue::python_string)
            && self.stop_time.as_ref().map(NumericValue::python_string)
                == other.stop_time.as_ref().map(NumericValue::python_string)
    }
}
impl Eq for Clothoid {}

/// Control point used by a NURBS shape.
#[derive(Debug, Clone)]
pub struct ControlPoint {
    position: Box<Position>,
    time: Option<NumericValue>,
    weight: Option<NumericValue>,
}

impl ControlPoint {
    pub fn new(
        position: Position,
        time: Option<NumericValue>,
        weight: Option<NumericValue>,
    ) -> Self {
        Self {
            position: Box::new(position),
            time,
            weight,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(time) = &self.time {
            attributes.push(("time".to_owned(), time.python_string()));
        }
        if let Some(weight) = &self.weight {
            attributes.push(("weight".to_owned(), weight.python_string()));
        }
        attributes
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn time(&self) -> Option<&NumericValue> {
        self.time.as_ref()
    }

    pub fn weight(&self) -> Option<&NumericValue> {
        self.weight.as_ref()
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

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let mut element = BytesStart::new("ControlPoint");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write ControlPoint: {error}")))?;
        self.position
            .write_to_with_warnings(writer, "Position", version, warnings)?;
        writer
            .write_event(Event::End(BytesEnd::new("ControlPoint")))
            .map_err(|error| Error::xml(format!("failed to write ControlPoint: {error}")))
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
            .ok_or_else(|| Error::missing_field("Position", "ControlPoint"))?;
        Ok(Self::new(
            Position::parse_node(position, version)?,
            node.attribute("time")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("weight")
                .map(NumericValue::parse)
                .transpose()?,
        ))
    }
}

impl PartialEq for ControlPoint {
    fn eq(&self, other: &Self) -> bool {
        self.position == other.position
            && self.time.as_ref().map(NumericValue::python_string)
                == other.time.as_ref().map(NumericValue::python_string)
            && self.weight.as_ref().map(NumericValue::python_string)
                == other.weight.as_ref().map(NumericValue::python_string)
    }
}
impl Eq for ControlPoint {}

/// NURBS trajectory shape.
#[derive(Debug, Clone)]
pub struct Nurbs {
    order: i32,
    control_points: Vec<ControlPoint>,
    knots: Vec<String>,
}

impl PartialEq for Nurbs {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order
            && self.control_points == other.control_points
            && self.knots.len() == other.knots.len()
            && self.knots.iter().zip(&other.knots).all(|(left, right)| {
                match (NumericValue::parse(left), NumericValue::parse(right)) {
                    (Ok(NumericValue::Number(left)), Ok(NumericValue::Number(right))) => {
                        left == right
                    }
                    (Ok(NumericValue::Expression(left)), Ok(NumericValue::Expression(right))) => {
                        left == right
                    }
                    _ => left == right,
                }
            })
    }
}
impl Eq for Nurbs {}

impl Nurbs {
    pub fn new(order: i32) -> Self {
        Self {
            order,
            control_points: Vec::new(),
            knots: Vec::new(),
        }
    }

    pub fn add_control_point(&mut self, point: ControlPoint) -> &mut Self {
        self.control_points.push(point);
        self
    }

    pub fn add_knots(&mut self, knots: Vec<String>) -> &mut Self {
        self.knots = knots;
        self
    }

    pub fn order(&self) -> i32 {
        self.order
    }

    pub fn control_points(&self) -> &[ControlPoint] {
        &self.control_points
    }

    pub fn knots(&self) -> &[String] {
        &self.knots
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("order".to_owned(), self.order.to_string())]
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
        let root = document.root_element();
        let nurbs = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Nurbs"))
            .ok_or_else(|| Error::missing_field("Nurbs", root.tag_name().name()))?;
        Self::parse_node(nurbs, version)
    }

    pub(crate) fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let order = required_attribute(node, "order")?
            .parse::<i32>()
            .map_err(|_| {
                Error::invalid_attribute(
                    "order",
                    node.attribute("order").unwrap_or(""),
                    "an integer",
                )
            })?;
        let mut nurbs = Self::new(order);
        for child in node.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ControlPoint") {
                nurbs
                    .control_points
                    .push(ControlPoint::parse_node(child, version)?);
            } else if child.has_tag_name("Knot") {
                nurbs.knots.push(
                    NumericValue::parse(required_attribute(child, "value")?)?.python_string(),
                );
            }
        }
        Ok(nurbs)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if self.control_points.len() + self.order as usize != self.knots.len() {
            return Err(Error::validation(
                "Number of knots is not equal to the number of contactpoints + order",
            ));
        }
        writer
            .write_event(Event::Start(BytesStart::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))?;
        let mut element = BytesStart::new("Nurbs");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write Nurbs: {error}")))?;
        for point in &self.control_points {
            point.write_to(writer, version, warnings)?;
        }
        for knot in &self.knots {
            let mut element = BytesStart::new("Knot");
            element.push_attribute(("value", knot.as_str()));
            writer
                .write_event(Event::Empty(element))
                .map_err(|error| Error::xml(format!("failed to write Knot: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Nurbs")))
            .map_err(|error| Error::xml(format!("failed to write Nurbs: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))
    }
}

/// One segment of a ClothoidSpline.
#[derive(Debug, Clone)]
pub struct ClothoidSplineSegment {
    curvature_start: NumericValue,
    curvature_end: NumericValue,
    length: NumericValue,
    h_offset: Option<NumericValue>,
    time_start: Option<NumericValue>,
    position_start: Vec<Position>,
}

impl ClothoidSplineSegment {
    pub fn new(
        curvature_start: NumericValue,
        curvature_end: NumericValue,
        length: NumericValue,
        h_offset: Option<NumericValue>,
        time_start: Option<NumericValue>,
        position_start: Vec<Position>,
    ) -> Result<Self, Error> {
        if let NumericValue::Number(value) = &length
            && *value <= 0.0
        {
            return Err(Error::validation(
                "The clothoid segment length must be greater than zero",
            ));
        }
        Ok(Self {
            curvature_start,
            curvature_end,
            length,
            h_offset,
            time_start,
            position_start,
        })
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            (
                "curvatureStart".to_owned(),
                self.curvature_start.python_string(),
            ),
            (
                "curvatureEnd".to_owned(),
                self.curvature_end.python_string(),
            ),
            ("length".to_owned(), self.length.python_string()),
        ];
        if let Some(h_offset) = &self.h_offset {
            attributes.push(("hOffset".to_owned(), h_offset.python_string()));
        }
        if let Some(time_start) = &self.time_start {
            attributes.push(("timeStart".to_owned(), time_start.python_string()));
        }
        attributes
    }

    pub fn curvature_start(&self) -> &NumericValue {
        &self.curvature_start
    }

    pub fn curvature_end(&self) -> &NumericValue {
        &self.curvature_end
    }

    pub fn length(&self) -> &NumericValue {
        &self.length
    }

    pub fn h_offset(&self) -> Option<&NumericValue> {
        self.h_offset.as_ref()
    }

    pub fn time_start(&self) -> Option<&NumericValue> {
        self.time_start.as_ref()
    }

    pub fn position_start(&self) -> &[Position] {
        &self.position_start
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
        let mut positions = Vec::new();
        for child in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("PositionStart"))
        {
            positions.push(Position::parse_node(child, version)?);
        }
        Self::new(
            NumericValue::parse(required_attribute(node, "curvatureStart")?)?,
            NumericValue::parse(required_attribute(node, "curvatureEnd")?)?,
            NumericValue::parse(required_attribute(node, "length")?)?,
            node.attribute("hOffset")
                .map(NumericValue::parse)
                .transpose()?,
            node.attribute("timeStart")
                .map(NumericValue::parse)
                .transpose()?,
            positions,
        )
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if 1 >= version.major() && 2 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ClothoidSplineSegment was introduced in OpenSCENARIO V1.3",
            ));
        }
        let mut element = BytesStart::new("ClothoidSplineSegment");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        let has_positions = !self.position_start.is_empty();
        if has_positions {
            writer.write_event(Event::Start(element)).map_err(|error| {
                Error::xml(format!("failed to write ClothoidSplineSegment: {error}"))
            })?;
            for position in &self.position_start {
                position.write_to_with_warnings(writer, "PositionStart", version, warnings)?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("ClothoidSplineSegment")))
                .map_err(|error| {
                    Error::xml(format!("failed to write ClothoidSplineSegment: {error}"))
                })
        } else {
            writer.write_event(Event::Empty(element)).map_err(|error| {
                Error::xml(format!("failed to write ClothoidSplineSegment: {error}"))
            })
        }
    }
}

impl PartialEq for ClothoidSplineSegment {
    fn eq(&self, other: &Self) -> bool {
        self.curvature_start.python_string() == other.curvature_start.python_string()
            && self.curvature_end.python_string() == other.curvature_end.python_string()
            && self.length.python_string() == other.length.python_string()
            && self.h_offset.as_ref().map(NumericValue::python_string)
                == other.h_offset.as_ref().map(NumericValue::python_string)
            && self.time_start.as_ref().map(NumericValue::python_string)
                == other.time_start.as_ref().map(NumericValue::python_string)
            && self.position_start == other.position_start
    }
}
impl Eq for ClothoidSplineSegment {}

/// ClothoidSpline trajectory shape.
#[derive(Debug, Clone)]
pub struct ClothoidSpline {
    segments: Vec<ClothoidSplineSegment>,
    time_end: Option<NumericValue>,
}

impl PartialEq for ClothoidSpline {
    fn eq(&self, other: &Self) -> bool {
        self.segments == other.segments
            && self.time_end.as_ref().map(NumericValue::python_string)
                == other.time_end.as_ref().map(NumericValue::python_string)
    }
}
impl Eq for ClothoidSpline {}

impl ClothoidSpline {
    pub fn new(segments: Vec<ClothoidSplineSegment>, time_end: Option<NumericValue>) -> Self {
        Self { segments, time_end }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(time_end) = &self.time_end {
            attributes.push(("timeEnd".to_owned(), time_end.python_string()));
        }
        attributes
    }

    pub fn segments(&self) -> &[ClothoidSplineSegment] {
        &self.segments
    }

    pub fn time_end(&self) -> Option<&NumericValue> {
        self.time_end.as_ref()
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
        let root = document.root_element();
        let spline = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ClothoidSpline"))
            .ok_or_else(|| Error::missing_field("ClothoidSpline", root.tag_name().name()))?;
        Self::parse_node(spline, version)
    }

    pub(crate) fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut segments = Vec::new();
        for child in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ClothoidSplineSegment"))
        {
            segments.push(ClothoidSplineSegment::parse_node(child, version)?);
        }
        Ok(Self::new(
            segments,
            node.attribute("timeEnd")
                .map(NumericValue::parse)
                .transpose()?,
        ))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if 1 >= version.major() && 2 >= version.minor() {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ClothoidSpline was introduced in OpenSCENARIO V1.3",
            ));
        }
        writer
            .write_event(Event::Start(BytesStart::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))?;
        let mut element = BytesStart::new("ClothoidSpline");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(element))
            .map_err(|error| Error::xml(format!("failed to write ClothoidSpline: {error}")))?;
        for segment in &self.segments {
            segment.write_to(writer, version, warnings)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ClothoidSpline")))
            .map_err(|error| Error::xml(format!("failed to write ClothoidSpline: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("Shape")))
            .map_err(|error| Error::xml(format!("failed to write Shape: {error}")))
    }
}
