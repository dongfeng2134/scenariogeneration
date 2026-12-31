use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::catalog_reference::CatalogReference;
use super::diagnostics::Warning;
use super::license::required_attribute;
use super::numeric::{IntegerValue, NumericValue};
use super::orientation::Orientation;
use super::position_navigation::{Route, Trajectory};
use super::version::OpenScenarioVersion;

fn find_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

fn optional_orientation(node: roxmltree::Node<'_, '_>) -> Result<Orientation, Error> {
    match node
        .children()
        .find(|child| child.is_element() && child.has_tag_name("Orientation"))
    {
        Some(orientation) => Orientation::parse_node(orientation),
        None => Ok(Orientation::default()),
    }
}

/// Reference used by an OpenSCENARIO route position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteRef {
    Route(Box<Route>),
    CatalogReference(CatalogReference),
}

impl RouteRef {
    pub fn route(route: Route) -> Self {
        Self::Route(Box::new(route))
    }

    pub fn catalog_reference(reference: CatalogReference) -> Self {
        Self::CatalogReference(reference)
    }

    fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if let Some(route) = wrapper
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Route"))
        {
            return Route::parse_node(route, version).map(Self::route);
        }
        if let Some(reference) = wrapper
            .children()
            .find(|child| child.is_element() && child.has_tag_name("CatalogReference"))
        {
            return CatalogReference::parse_node(reference).map(Self::catalog_reference);
        }
        Err(Error::missing_field("Route", "RouteRef"))
    }

    fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new("RouteRef")))
            .map_err(|error| Error::xml(format!("failed to write RouteRef: {error}")))?;
        match self {
            Self::Route(route) => route.write_to(writer, version, warnings)?,
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference")?,
        }
        writer
            .write_event(Event::End(BytesEnd::new("RouteRef")))
            .map_err(|error| Error::xml(format!("failed to write RouteRef: {error}")))
    }
}

/// Reference used by an OpenSCENARIO trajectory position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrajectoryRef {
    Trajectory(Box<Trajectory>),
    CatalogReference(CatalogReference),
}

impl TrajectoryRef {
    pub fn trajectory(trajectory: Trajectory) -> Self {
        Self::Trajectory(Box::new(trajectory))
    }

    pub fn catalog_reference(reference: CatalogReference) -> Self {
        Self::CatalogReference(reference)
    }

    fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if let Some(trajectory) = wrapper
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Trajectory"))
        {
            return Trajectory::parse_node(trajectory, version).map(Self::trajectory);
        }
        if let Some(reference) = wrapper
            .children()
            .find(|child| child.is_element() && child.has_tag_name("CatalogReference"))
        {
            return CatalogReference::parse_node(reference).map(Self::catalog_reference);
        }
        Err(Error::missing_field("Trajectory", "TrajectoryRef"))
    }

    fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new("TrajectoryRef")))
            .map_err(|error| Error::xml(format!("failed to write TrajectoryRef: {error}")))?;
        match self {
            Self::Trajectory(trajectory) => trajectory.write_to(writer, version, warnings)?,
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference")?,
        }
        writer
            .write_event(Event::End(BytesEnd::new("TrajectoryRef")))
            .map_err(|error| Error::xml(format!("failed to write TrajectoryRef: {error}")))
    }
}

/// Route position anchored to the current entity on the route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutePositionOfCurrentEntity {
    route_ref: RouteRef,
    entity: String,
    orientation: Orientation,
}

impl RoutePositionOfCurrentEntity {
    pub fn new(route_ref: RouteRef, entity: impl Into<String>, orientation: Orientation) -> Self {
        Self {
            route_ref,
            entity: entity.into(),
            orientation,
        }
    }

    pub fn route_ref(&self) -> &RouteRef {
        &self.route_ref
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        self.to_xml_with_warnings(element_name, version)
            .map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to_with_warnings(&mut writer, element_name, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub(crate) fn write_to_with_warnings(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        self.route_ref.write_to(writer, version, warnings)?;
        self.orientation.write_to(writer, version)?;
        writer
            .write_event(Event::Start(BytesStart::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        let mut element = BytesStart::new("FromCurrentEntity");
        element.push_attribute(("entityRef", self.entity.as_str()));
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write FromCurrentEntity: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = find_child(wrapper, "RoutePosition")?;
        let route_ref = RouteRef::parse_node(find_child(position, "RouteRef")?, version)?;
        let orientation = optional_orientation(position)?;
        let in_route = find_child(position, "InRoutePosition")?;
        let entity = required_attribute(find_child(in_route, "FromCurrentEntity")?, "entityRef")?;
        Ok(Self::new(route_ref, entity, orientation))
    }
}

/// Route position expressed in road coordinates.
#[derive(Debug, Clone)]
pub struct RoutePositionInRoadCoordinates {
    route_ref: RouteRef,
    s: NumericValue,
    t: NumericValue,
    orientation: Orientation,
}

impl RoutePositionInRoadCoordinates {
    pub fn new(
        route_ref: RouteRef,
        s: NumericValue,
        t: NumericValue,
        orientation: Orientation,
    ) -> Self {
        Self {
            route_ref,
            s,
            t,
            orientation,
        }
    }

    pub fn route_ref(&self) -> &RouteRef {
        &self.route_ref
    }

    pub fn s(&self) -> &NumericValue {
        &self.s
    }

    pub fn t(&self) -> &NumericValue {
        &self.t
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("pathS".to_owned(), self.s.python_string()),
            ("t".to_owned(), self.t.python_string()),
        ]
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        self.to_xml_with_warnings(element_name, version)
            .map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to_with_warnings(&mut writer, element_name, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub(crate) fn write_to_with_warnings(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        self.route_ref.write_to(writer, version, warnings)?;
        self.orientation.write_to(writer, version)?;
        writer
            .write_event(Event::Start(BytesStart::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        let mut element = BytesStart::new("FromRoadCoordinates");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write FromRoadCoordinates: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = find_child(wrapper, "RoutePosition")?;
        let route_ref = RouteRef::parse_node(find_child(position, "RouteRef")?, version)?;
        let orientation = optional_orientation(position)?;
        let coordinates = find_child(
            find_child(position, "InRoutePosition")?,
            "FromRoadCoordinates",
        )?;
        Ok(Self::new(
            route_ref,
            NumericValue::parse(required_attribute(coordinates, "pathS")?)?,
            NumericValue::parse(required_attribute(coordinates, "t")?)?,
            orientation,
        ))
    }
}

impl PartialEq for RoutePositionInRoadCoordinates {
    fn eq(&self, other: &Self) -> bool {
        self.route_ref == other.route_ref
            && self.s.python_string() == other.s.python_string()
            && self.t.python_string() == other.t.python_string()
            && self.orientation == other.orientation
    }
}
impl Eq for RoutePositionInRoadCoordinates {}

/// Route position expressed in lane coordinates.
#[derive(Debug, Clone)]
pub struct RoutePositionInLaneCoordinates {
    route_ref: RouteRef,
    s: NumericValue,
    lane_id: IntegerValue,
    offset: NumericValue,
    orientation: Orientation,
}

impl RoutePositionInLaneCoordinates {
    pub fn new(
        route_ref: RouteRef,
        s: NumericValue,
        lane_id: IntegerValue,
        offset: NumericValue,
        orientation: Orientation,
    ) -> Self {
        Self {
            route_ref,
            s,
            lane_id,
            offset,
            orientation,
        }
    }

    pub fn route_ref(&self) -> &RouteRef {
        &self.route_ref
    }

    pub fn s(&self) -> &NumericValue {
        &self.s
    }

    pub fn lane_id(&self) -> &IntegerValue {
        &self.lane_id
    }

    pub fn offset(&self) -> &NumericValue {
        &self.offset
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("pathS".to_owned(), self.s.python_string()),
            ("laneId".to_owned(), self.lane_id.python_string()),
            ("laneOffset".to_owned(), self.offset.python_string()),
        ]
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        self.to_xml_with_warnings(element_name, version)
            .map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to_with_warnings(&mut writer, element_name, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub(crate) fn write_to_with_warnings(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        writer
            .write_event(Event::Start(BytesStart::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))?;
        writer
            .write_event(Event::Start(BytesStart::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        self.route_ref.write_to(writer, version, warnings)?;
        self.orientation.write_to(writer, version)?;
        writer
            .write_event(Event::Start(BytesStart::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        let mut element = BytesStart::new("FromLaneCoordinates");
        for (name, value) in self.attributes() {
            element.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Empty(element))
            .map_err(|error| Error::xml(format!("failed to write FromLaneCoordinates: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("InRoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write InRoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("RoutePosition")))
            .map_err(|error| Error::xml(format!("failed to write RoutePosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = find_child(wrapper, "RoutePosition")?;
        let route_ref = RouteRef::parse_node(find_child(position, "RouteRef")?, version)?;
        let orientation = optional_orientation(position)?;
        let coordinates = find_child(
            find_child(position, "InRoutePosition")?,
            "FromLaneCoordinates",
        )?;
        let offset = coordinates
            .attribute("laneOffset")
            .map(NumericValue::parse)
            .transpose()?
            .unwrap_or_else(|| NumericValue::number(0.0));
        Ok(Self::new(
            route_ref,
            NumericValue::parse(required_attribute(coordinates, "pathS")?)?,
            IntegerValue::parse(required_attribute(coordinates, "laneId")?)?,
            offset,
            orientation,
        ))
    }
}

impl PartialEq for RoutePositionInLaneCoordinates {
    fn eq(&self, other: &Self) -> bool {
        self.route_ref == other.route_ref
            && self.s.python_string() == other.s.python_string()
            && self.lane_id.python_string() == other.lane_id.python_string()
            && self.offset.python_string() == other.offset.python_string()
            && self.orientation == other.orientation
    }
}
impl Eq for RoutePositionInLaneCoordinates {}

/// Position along a named or catalog-referenced trajectory.
#[derive(Debug, Clone)]
pub struct TrajectoryPosition {
    trajectory_ref: TrajectoryRef,
    s: NumericValue,
    t: Option<NumericValue>,
    orientation: Orientation,
}

impl TrajectoryPosition {
    pub fn new(
        trajectory_ref: TrajectoryRef,
        s: NumericValue,
        t: Option<NumericValue>,
        orientation: Orientation,
    ) -> Self {
        Self {
            trajectory_ref,
            s,
            t,
            orientation,
        }
    }

    pub fn trajectory_ref(&self) -> &TrajectoryRef {
        &self.trajectory_ref
    }

    pub fn s(&self) -> &NumericValue {
        &self.s
    }

    pub fn t(&self) -> Option<&NumericValue> {
        self.t.as_ref()
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("s".to_owned(), self.s.python_string())];
        if let Some(t) = &self.t {
            attributes.push(("t".to_owned(), t.python_string()));
        }
        attributes
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        self.to_xml_with_warnings(element_name, version)
            .map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to_with_warnings(&mut writer, element_name, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok((xml, warnings))
    }

    pub(crate) fn write_to_with_warnings(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "TrajectoryPosition was introduced in OpenSCENARIO V1.1",
            ));
        }
        writer
            .write_event(Event::Start(BytesStart::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))?;
        let mut trajectory_position = BytesStart::new("TrajectoryPosition");
        for (name, value) in self.attributes() {
            trajectory_position.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(trajectory_position))
            .map_err(|error| Error::xml(format!("failed to write TrajectoryPosition: {error}")))?;
        self.trajectory_ref.write_to(writer, version, warnings)?;
        self.orientation.write_to(writer, version)?;
        writer
            .write_event(Event::End(BytesEnd::new("TrajectoryPosition")))
            .map_err(|error| Error::xml(format!("failed to write TrajectoryPosition: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new(element_name)))
            .map_err(|error| Error::xml(format!("failed to write {element_name}: {error}")))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = find_child(wrapper, "TrajectoryPosition")?;
        let trajectory_ref =
            TrajectoryRef::parse_node(find_child(position, "TrajectoryRef")?, version)?;
        let orientation = optional_orientation(position)?;
        Ok(Self::new(
            trajectory_ref,
            NumericValue::parse(required_attribute(position, "s")?)?,
            position
                .attribute("t")
                .map(NumericValue::parse)
                .transpose()?,
            orientation,
        ))
    }
}

impl PartialEq for TrajectoryPosition {
    fn eq(&self, other: &Self) -> bool {
        self.trajectory_ref == other.trajectory_ref
            && self.s.python_string() == other.s.python_string()
            && self.t.as_ref().map(NumericValue::python_string)
                == other.t.as_ref().map(NumericValue::python_string)
            && self.orientation == other.orientation
    }
}
impl Eq for TrajectoryPosition {}
