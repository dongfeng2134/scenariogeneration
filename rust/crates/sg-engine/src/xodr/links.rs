use crate::error::Error;

use super::enumerations::{
    ContactPoint, Direction, ElementType, JunctionGroupType, JunctionType, LaneLayer, Orientation,
};
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneLink {
    pub predecessor_lane_id: i32,
    pub successor_lane_id: i32,
    pub connecting_road: Option<i32>,
    pub used: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaneLinker {
    links: Vec<LaneLink>,
}

impl LaneLinker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_link(
        &mut self,
        predecessor_lane_id: i32,
        successor_lane_id: i32,
        connecting_road: Option<i32>,
    ) -> &mut Self {
        self.links.push(LaneLink {
            predecessor_lane_id,
            successor_lane_id,
            connecting_road,
            used: false,
        });
        self
    }

    pub fn links(&self) -> &[LaneLink] {
        &self.links
    }

    pub fn links_mut(&mut self) -> &mut [LaneLink] {
        &mut self.links
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    link_type: String,
    element_id: String,
    element_type: Option<ElementType>,
    contact_point: Option<ContactPoint>,
    direction: Option<Direction>,
    layer: Option<LaneLayer>,
    base: XodrBase,
}

impl Link {
    pub fn new(link_type: impl Into<String>, element_id: impl Into<String>) -> Self {
        Self {
            link_type: link_type.into(),
            element_id: element_id.into(),
            element_type: None,
            contact_point: None,
            direction: None,
            layer: None,
            base: XodrBase::new(),
        }
    }

    pub fn road_link(
        link_type: impl Into<String>,
        road_id: i32,
        contact_point: ContactPoint,
    ) -> Self {
        Self::new(link_type, road_id.to_string())
            .with_element_type(ElementType::Road)
            .with_contact_point(contact_point)
    }

    pub fn junction_link(
        link_type: impl Into<String>,
        junction_id: i32,
        contact_point: ContactPoint,
    ) -> Self {
        Self::new(link_type, junction_id.to_string())
            .with_element_type(ElementType::Junction)
            .with_contact_point(contact_point)
    }

    pub fn with_element_type(mut self, element_type: ElementType) -> Self {
        self.element_type = Some(element_type);
        self
    }

    pub fn with_contact_point(mut self, contact_point: ContactPoint) -> Self {
        self.contact_point = Some(contact_point);
        self
    }

    pub fn with_direction(mut self, direction: Direction) -> Self {
        self.direction = Some(direction);
        self
    }

    pub fn with_layer(mut self, layer: LaneLayer) -> Self {
        self.layer = Some(layer);
        self
    }

    pub fn validate(mut self) -> Result<Self, Error> {
        if self.link_type == "neighbor" && self.direction.is_none() {
            return Err(Error::validation(
                "direction has to be defined for neighbor",
            ));
        }
        if self.link_type == "neighbor" && self.direction.is_none() {
            self.direction = None;
        }
        Ok(self)
    }

    pub fn link_type(&self) -> &str {
        &self.link_type
    }

    pub fn element_id(&self) -> &str {
        &self.element_id
    }

    pub fn element_type(&self) -> Option<ElementType> {
        self.element_type
    }

    pub fn contact_point(&self) -> Option<ContactPoint> {
        self.contact_point
    }

    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    pub fn layer(&self) -> Option<LaneLayer> {
        self.layer
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        match self.element_type {
            None => {
                attributes.push(("id".to_owned(), self.element_id.clone()));
                if let Some(layer) = self.layer {
                    attributes.push(("layer".to_owned(), layer.as_str().to_owned()));
                }
            }
            Some(element_type) => {
                attributes.push(("elementType".to_owned(), element_type.as_str().to_owned()));
                attributes.push(("elementId".to_owned(), self.element_id.clone()));
            }
        }
        if let Some(contact_point) = self.contact_point {
            attributes.push(("contactPoint".to_owned(), contact_point.as_str().to_owned()));
        } else if self.link_type == "neighbor"
            && let Some(direction) = self.direction
        {
            attributes.push(("direction".to_owned(), direction.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new(self.link_type.clone());
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Links {
    links: Vec<Link>,
    base: XodrBase,
}

impl Links {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_link(&mut self, link: Link) -> &mut Self {
        if !self.links.contains(&link) {
            self.links.push(link);
        }
        self
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    fn find(&self, link_type: &str) -> Option<&Link> {
        self.links
            .iter()
            .rev()
            .find(|link| link.link_type == link_type)
    }

    pub fn get_predecessor_contact_point(&self) -> Option<ContactPoint> {
        self.find("predecessor").and_then(Link::contact_point)
    }

    pub fn get_successor_contact_point(&self) -> Option<ContactPoint> {
        self.find("successor").and_then(Link::contact_point)
    }

    pub fn get_predecessor_type(&self) -> Option<ElementType> {
        self.find("predecessor").and_then(Link::element_type)
    }

    pub fn get_successor_type(&self) -> Option<ElementType> {
        self.find("successor").and_then(Link::element_type)
    }

    pub fn get_predecessor_id(&self) -> Option<&str> {
        self.find("predecessor").map(Link::element_id)
    }

    pub fn get_successor_id(&self) -> Option<&str> {
        self.find("successor").map(Link::element_id)
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("link");
        self.base.append_to(&mut element);
        let mut links = self.links.clone();
        links.sort_by(|left, right| left.link_type.cmp(&right.link_type));
        for link in links {
            element.add_child(link.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionLaneLink {
    from_lane: i32,
    to_lane: i32,
    from_layer: Option<LaneLayer>,
    to_layer: Option<LaneLayer>,
}

impl ConnectionLaneLink {
    pub fn new(from_lane: i32, to_lane: i32) -> Self {
        Self {
            from_lane,
            to_lane,
            from_layer: None,
            to_layer: None,
        }
    }

    pub fn with_layers(
        mut self,
        from_layer: Option<LaneLayer>,
        to_layer: Option<LaneLayer>,
    ) -> Self {
        self.from_layer = from_layer;
        self.to_layer = to_layer;
        self
    }

    pub fn from_lane(&self) -> i32 {
        self.from_lane
    }

    pub fn to_lane(&self) -> i32 {
        self.to_lane
    }

    pub fn from_layer(&self) -> Option<LaneLayer> {
        self.from_layer
    }

    pub fn to_layer(&self) -> Option<LaneLayer> {
        self.to_layer
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("laneLink")
            .attr("from", self.from_lane.to_string())
            .attr("to", self.to_lane.to_string());
        if let Some(layer) = self.from_layer {
            element.add_attr("fromLayer", layer.as_str());
        }
        if let Some(layer) = self.to_layer {
            element.add_attr("toLayer", layer.as_str());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Connection {
    incoming_road: i32,
    connecting_road: i32,
    contact_point: ContactPoint,
    id: Option<i32>,
    links: Vec<ConnectionLaneLink>,
    base: XodrBase,
}

impl Connection {
    pub fn new(incoming_road: i32, connecting_road: i32, contact_point: ContactPoint) -> Self {
        Self {
            incoming_road,
            connecting_road,
            contact_point,
            id: None,
            links: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn incoming_road(&self) -> i32 {
        self.incoming_road
    }

    pub fn connecting_road(&self) -> i32 {
        self.connecting_road
    }

    pub fn contact_point(&self) -> ContactPoint {
        self.contact_point
    }

    pub fn id(&self) -> Option<i32> {
        self.id
    }

    pub fn set_id_if_missing(&mut self, id: i32) {
        if self.id.is_none() {
            self.id = Some(id);
        }
    }

    pub fn add_lanelink(&mut self, in_lane: i32, out_lane: i32) -> &mut Self {
        self.links.push(ConnectionLaneLink::new(in_lane, out_lane));
        self
    }

    pub fn add_lanelink_layered(
        &mut self,
        in_lane: i32,
        out_lane: i32,
        from_layer: Option<LaneLayer>,
        to_layer: Option<LaneLayer>,
    ) -> &mut Self {
        self.links
            .push(ConnectionLaneLink::new(in_lane, out_lane).with_layers(from_layer, to_layer));
        self
    }

    pub fn links(&self) -> &[ConnectionLaneLink] {
        &self.links
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self, junction_type: JunctionType) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("incomingRoad".to_owned(), self.incoming_road.to_string()),
            (
                "id".to_owned(),
                self.id
                    .map(|id| id.to_string())
                    .unwrap_or_else(|| "None".to_owned()),
            ),
            (
                "contactPoint".to_owned(),
                self.contact_point.as_str().to_owned(),
            ),
        ];
        if junction_type == JunctionType::Direct {
            attributes.push(("linkedRoad".to_owned(), self.connecting_road.to_string()));
        } else {
            attributes.push((
                "connectingRoad".to_owned(),
                self.connecting_road.to_string(),
            ));
        }
        attributes
    }

    pub fn to_element(&self, junction_type: JunctionType) -> XmlElement {
        let mut element = XmlElement::new("connection");
        for (name, value) in self.attributes(junction_type) {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        let mut links = self.links.clone();
        links.sort_by_key(|link| std::cmp::Reverse(link.from_lane));
        for link in links {
            element.add_child(link.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossPathLaneLink {
    from_lane: Option<i32>,
    to_lane: Option<i32>,
    s: Option<String>,
}

impl CrossPathLaneLink {
    pub fn new(from_lane: Option<i32>, to_lane: Option<i32>, s: Option<String>) -> Self {
        Self {
            from_lane,
            to_lane,
            s,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(from_lane) = self.from_lane {
            attributes.push(("from".to_owned(), from_lane.to_string()));
        }
        if let Some(to_lane) = self.to_lane {
            attributes.push(("to".to_owned(), to_lane.to_string()));
        }
        if let Some(s) = &self.s {
            attributes.push(("s".to_owned(), s.clone()));
        }
        attributes
    }

    pub fn to_element(&self, name: &str) -> XmlElement {
        let mut element = XmlElement::new(name);
        for (key, value) in self.attributes() {
            element.add_attr(key, value);
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossPath {
    start_lane_link: CrossPathLaneLink,
    end_lane_link: CrossPathLaneLink,
    crossing_road: Option<String>,
    id: Option<String>,
    road_at_start: Option<String>,
    road_at_end: Option<String>,
}

impl CrossPath {
    pub fn new(
        start_lane_link: CrossPathLaneLink,
        end_lane_link: CrossPathLaneLink,
        crossing_road: Option<String>,
        id: Option<String>,
        road_at_start: Option<String>,
        road_at_end: Option<String>,
    ) -> Self {
        Self {
            start_lane_link,
            end_lane_link,
            crossing_road,
            id,
            road_at_start,
            road_at_end,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        for (name, value) in [
            ("crossingRoad", &self.crossing_road),
            ("id", &self.id),
            ("roadAtStart", &self.road_at_start),
            ("roadAtEnd", &self.road_at_end),
        ] {
            if let Some(value) = value {
                attributes.push((name.to_owned(), value.clone()));
            }
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("crossPath");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        element.add_child(self.start_lane_link.to_element("startLaneLink"));
        element.add_child(self.end_lane_link.to_element("endLaneLink"));
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundarySegmentLane {
    road_id: Option<String>,
    boundary_lane: Option<i32>,
    s_start: Option<String>,
    s_end: Option<String>,
}

impl BoundarySegmentLane {
    pub fn new(
        road_id: Option<String>,
        boundary_lane: Option<i32>,
        s_start: Option<String>,
        s_end: Option<String>,
    ) -> Self {
        Self {
            road_id,
            boundary_lane,
            s_start,
            s_end,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("type".to_owned(), "lane".to_owned())];
        if let Some(road_id) = &self.road_id {
            attributes.push(("roadId".to_owned(), road_id.clone()));
        }
        if let Some(lane) = self.boundary_lane {
            attributes.push(("boundaryLane".to_owned(), lane.to_string()));
        }
        if let Some(s_start) = &self.s_start {
            attributes.push(("sStart".to_owned(), s_start.clone()));
        }
        if let Some(s_end) = &self.s_end {
            attributes.push(("sEnd".to_owned(), s_end.clone()));
        }
        attributes
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundarySegmentJoint {
    road_id: Option<String>,
    contact_point: Option<String>,
    joint_lane_start: Option<i32>,
    joint_lane_end: Option<i32>,
    transition_length: Option<f64>,
}

impl BoundarySegmentJoint {
    pub fn new(
        road_id: Option<String>,
        contact_point: Option<String>,
        joint_lane_start: Option<i32>,
        joint_lane_end: Option<i32>,
        transition_length: Option<f64>,
    ) -> Self {
        Self {
            road_id,
            contact_point,
            joint_lane_start,
            joint_lane_end,
            transition_length,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("type".to_owned(), "joint".to_owned())];
        if let Some(road_id) = &self.road_id {
            attributes.push(("roadId".to_owned(), road_id.clone()));
        }
        if let Some(contact_point) = &self.contact_point {
            attributes.push(("contactPoint".to_owned(), contact_point.clone()));
        }
        if let Some(lane) = self.joint_lane_start {
            attributes.push(("jointLaneStart".to_owned(), lane.to_string()));
        }
        if let Some(lane) = self.joint_lane_end {
            attributes.push(("jointLaneEnd".to_owned(), lane.to_string()));
        }
        if let Some(length) = self.transition_length {
            attributes.push(("transitionLength".to_owned(), float_string(length)));
        }
        attributes
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BoundarySegment {
    Lane(BoundarySegmentLane),
    Joint(BoundarySegmentJoint),
}

impl BoundarySegment {
    fn to_element(&self) -> XmlElement {
        match self {
            Self::Lane(segment) => {
                let mut element = XmlElement::new("segment");
                for (name, value) in segment.attributes() {
                    element.add_attr(name, value);
                }
                element
            }
            Self::Joint(segment) => {
                let mut element = XmlElement::new("segment");
                for (name, value) in segment.attributes() {
                    element.add_attr(name, value);
                }
                element
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JunctionBoundary {
    segments: Vec<BoundarySegment>,
}

impl JunctionBoundary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_segment(&mut self, segment: BoundarySegment) -> &mut Self {
        self.segments.push(segment);
        self
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("boundary");
        for segment in &self.segments {
            element.add_child(segment.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionElevationGridElevation {
    center: Option<String>,
    left: Option<String>,
    right: Option<String>,
}

impl JunctionElevationGridElevation {
    pub fn new(center: Option<String>, left: Option<String>, right: Option<String>) -> Self {
        Self {
            center,
            left,
            right,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        for (name, value) in [
            ("center", &self.center),
            ("left", &self.left),
            ("right", &self.right),
        ] {
            if let Some(value) = value {
                attributes.push((name.to_owned(), value.clone()));
            }
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("elevation");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        element
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JunctionElevationGrid {
    grid_spacing: Option<String>,
    s_start: Option<String>,
    elevations: Vec<JunctionElevationGridElevation>,
}

impl JunctionElevationGrid {
    pub fn new(grid_spacing: Option<String>, s_start: Option<String>) -> Self {
        Self {
            grid_spacing,
            s_start,
            elevations: Vec::new(),
        }
    }

    pub fn add_elevation(&mut self, elevation: JunctionElevationGridElevation) -> &mut Self {
        self.elevations.push(elevation);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(grid_spacing) = &self.grid_spacing {
            attributes.push(("gridSpacing".to_owned(), grid_spacing.clone()));
        }
        if let Some(s_start) = &self.s_start {
            attributes.push(("sStart".to_owned(), s_start.clone()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("elevationGrid");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        for elevation in &self.elevations {
            element.add_child(elevation.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionRoadSection {
    road_id: Option<String>,
    id: Option<String>,
    s_start: Option<f64>,
    s_end: Option<f64>,
}

impl JunctionRoadSection {
    pub fn new(
        road_id: Option<String>,
        id: Option<String>,
        s_start: Option<f64>,
        s_end: Option<f64>,
    ) -> Self {
        Self {
            road_id,
            id,
            s_start,
            s_end,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(id) = &self.id {
            attributes.push(("id".to_owned(), id.clone()));
        }
        if let Some(road_id) = &self.road_id {
            attributes.push(("roadId".to_owned(), road_id.clone()));
        }
        if let Some(s_start) = self.s_start {
            attributes.push(("sStart".to_owned(), float_string(s_start)));
        }
        if let Some(s_end) = self.s_end {
            attributes.push(("sEnd".to_owned(), float_string(s_end)));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("roadSection");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionPredecessorSuccessor {
    element_id: String,
    element_s: f64,
    element_type: String,
    element_dir: Option<String>,
}

impl JunctionPredecessorSuccessor {
    pub fn new(
        element_id: String,
        element_s: f64,
        element_type: String,
        element_dir: Option<String>,
    ) -> Self {
        Self {
            element_id,
            element_s,
            element_type,
            element_dir,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("elementId".to_owned(), self.element_id.clone()),
            ("elementS".to_owned(), float_string(self.element_s)),
            ("elementType".to_owned(), self.element_type.clone()),
        ];
        if let Some(direction) = &self.element_dir {
            attributes.push(("elementDir".to_owned(), direction.clone()));
        }
        attributes
    }

    pub fn to_element(&self, name: &str) -> XmlElement {
        let mut element = XmlElement::new(name);
        for (key, value) in self.attributes() {
            element.add_attr(key, value);
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Junction {
    name: String,
    id: i32,
    junction_type: JunctionType,
    orientation: Option<Orientation>,
    s_start: Option<f64>,
    s_end: Option<f64>,
    main_road: Option<i32>,
    connections: Vec<Connection>,
    cross_paths: Vec<CrossPath>,
    boundary: Option<JunctionBoundary>,
    elevation_grid: Option<JunctionElevationGrid>,
    road_sections: Vec<JunctionRoadSection>,
    base: XodrBase,
}

impl Junction {
    pub fn new(
        name: impl Into<String>,
        id: i32,
        junction_type: JunctionType,
        orientation: Option<Orientation>,
        s_start: Option<f64>,
        s_end: Option<f64>,
        main_road: Option<i32>,
    ) -> Result<Self, Error> {
        if junction_type == JunctionType::Virtual
            && (orientation.is_none()
                || s_start.is_none()
                || s_end.is_none()
                || main_road.is_none())
        {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "For virtual junctions sstart, send, orientation, and mainroad has to be added",
            ));
        }
        Ok(Self {
            name: name.into(),
            id,
            junction_type,
            orientation,
            s_start,
            s_end,
            main_road,
            connections: Vec::new(),
            cross_paths: Vec::new(),
            boundary: None,
            elevation_grid: None,
            road_sections: Vec::new(),
            base: XodrBase::new(),
        })
    }

    pub fn default_junction(name: impl Into<String>, id: i32) -> Self {
        Self {
            name: name.into(),
            id,
            junction_type: JunctionType::Default,
            orientation: None,
            s_start: None,
            s_end: None,
            main_road: None,
            connections: Vec::new(),
            cross_paths: Vec::new(),
            boundary: None,
            elevation_grid: None,
            road_sections: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn junction_type(&self) -> JunctionType {
        self.junction_type
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn orientation(&self) -> Option<Orientation> {
        self.orientation
    }

    pub fn s_start(&self) -> Option<f64> {
        self.s_start
    }

    pub fn s_end(&self) -> Option<f64> {
        self.s_end
    }

    pub fn main_road(&self) -> Option<i32> {
        self.main_road
    }

    pub fn add_connection(&mut self, mut connection: Connection) -> &mut Self {
        let id = self.connections.len() as i32;
        connection.set_id_if_missing(id);
        self.connections.push(connection);
        self
    }

    pub fn connections(&self) -> &[Connection] {
        &self.connections
    }

    pub fn connections_mut(&mut self) -> &mut [Connection] {
        &mut self.connections
    }

    pub fn add_cross_path(&mut self, cross_path: CrossPath) -> &mut Self {
        self.cross_paths.push(cross_path);
        self
    }

    pub fn set_boundary(&mut self, boundary: JunctionBoundary) -> &mut Self {
        self.boundary = Some(boundary);
        self
    }

    pub fn set_elevation_grid(&mut self, grid: JunctionElevationGrid) -> &mut Self {
        self.elevation_grid = Some(grid);
        self
    }

    pub fn add_road_section(&mut self, section: JunctionRoadSection) -> &mut Self {
        self.road_sections.push(section);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("name".to_owned(), self.name.clone()),
            ("id".to_owned(), self.id.to_string()),
            ("type".to_owned(), self.junction_type.as_str().to_owned()),
        ];
        if self.junction_type == JunctionType::Virtual {
            if let Some(orientation) = self.orientation {
                match orientation {
                    Orientation::Positive => {
                        attributes.push(("orientation".to_owned(), "+".to_owned()))
                    }
                    Orientation::Negative => {
                        attributes.push(("orientation".to_owned(), "-".to_owned()))
                    }
                    Orientation::None => {}
                }
            }
            if let Some(s_end) = self.s_end {
                attributes.push(("sEnd".to_owned(), float_string(s_end)));
            }
            if let Some(s_start) = self.s_start {
                attributes.push(("sStart".to_owned(), float_string(s_start)));
            }
            if let Some(main_road) = self.main_road {
                attributes.push(("mainRoad".to_owned(), main_road.to_string()));
            }
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("junction");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for connection in &self.connections {
            element.add_child(connection.to_element(self.junction_type));
        }
        for cross_path in &self.cross_paths {
            element.add_child(cross_path.to_element());
        }
        for section in &self.road_sections {
            element.add_child(section.to_element());
        }
        if let Some(boundary) = &self.boundary {
            element.add_child(boundary.to_element());
        }
        if let Some(grid) = &self.elevation_grid {
            element.add_child(grid.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionGroup {
    name: String,
    group_id: i32,
    junction_type: JunctionGroupType,
    junctions: Vec<i32>,
    base: XodrBase,
}

impl JunctionGroup {
    pub fn new(name: impl Into<String>, group_id: i32, junction_type: JunctionGroupType) -> Self {
        Self {
            name: name.into(),
            group_id,
            junction_type,
            junctions: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn add_junction(&mut self, junction_id: i32) -> &mut Self {
        self.junctions.push(junction_id);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn group_id(&self) -> i32 {
        self.group_id
    }

    pub fn junction_type(&self) -> JunctionGroupType {
        self.junction_type
    }

    pub fn junctions(&self) -> &[i32] {
        &self.junctions
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            ("id".to_owned(), self.group_id.to_string()),
            ("type".to_owned(), self.junction_type.as_str().to_owned()),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("junctionGroup");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for junction in &self.junctions {
            element.add_child(
                XmlElement::new("junctionReference").attr("junction", junction.to_string()),
            );
        }
        element
    }
}
