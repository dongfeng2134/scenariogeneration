use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::diagnostics::Warning;
use super::enums::LaneLayerType;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::orientation::Orientation;
use super::position_route::{
    RoutePositionInLaneCoordinates, RoutePositionInRoadCoordinates, RoutePositionOfCurrentEntity,
    TrajectoryPosition,
};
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

fn write_attributes(element: &mut BytesStart<'_>, attributes: &[(String, String)]) {
    for (name, value) in attributes {
        element.push_attribute((name.as_str(), value.as_str()));
    }
}

fn write_wrapped(
    writer: &mut Writer<Vec<u8>>,
    wrapper_name: &str,
    inner_name: &str,
    attributes: &[(String, String)],
    orientation: Option<(&Orientation, bool)>,
    version: OpenScenarioVersion,
) -> Result<(), Error> {
    writer
        .write_event(Event::Start(BytesStart::new(wrapper_name)))
        .map_err(|error| Error::xml(format!("failed to write {wrapper_name}: {error}")))?;
    let mut inner = BytesStart::new(inner_name);
    write_attributes(&mut inner, attributes);
    let needs_children = orientation
        .map(|(orientation, always)| always || orientation.is_filled())
        .unwrap_or(false);
    if needs_children {
        writer
            .write_event(Event::Start(inner))
            .map_err(|error| Error::xml(format!("failed to write {inner_name}: {error}")))?;
        if let Some((orientation, _)) = orientation {
            orientation.write_to(writer, version)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(inner_name)))
            .map_err(|error| Error::xml(format!("failed to write {inner_name}: {error}")))?;
    } else {
        writer
            .write_event(Event::Empty(inner))
            .map_err(|error| Error::xml(format!("failed to write {inner_name}: {error}")))?;
    }
    writer
        .write_event(Event::End(BytesEnd::new(wrapper_name)))
        .map_err(|error| Error::xml(format!("failed to write {wrapper_name}: {error}")))
}

/// Any supported OpenSCENARIO Position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Position {
    World(WorldPosition),
    RelativeWorld(RelativeWorldPosition),
    RelativeObject(RelativeObjectPosition),
    Road(RoadPosition),
    RelativeRoad(RelativeRoadPosition),
    Lane(LanePosition),
    RelativeLane(RelativeLanePosition),
    Geo(GeoPosition),
    RouteCurrent(RoutePositionOfCurrentEntity),
    RouteRoad(RoutePositionInRoadCoordinates),
    RouteLane(RoutePositionInLaneCoordinates),
    Trajectory(TrajectoryPosition),
}

impl Position {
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
        match self {
            Self::World(value) => value.write_to(writer, element_name, version),
            Self::RelativeWorld(value) => value.write_to(writer, element_name, version),
            Self::RelativeObject(value) => value.write_to(writer, element_name, version),
            Self::Road(value) => value.write_to(writer, element_name, version),
            Self::RelativeRoad(value) => value.write_to(writer, element_name, version),
            Self::Lane(value) => value.write_to(writer, element_name, version),
            Self::RelativeLane(value) => value.write_to(writer, element_name, version),
            Self::Geo(value) => value.write_to(writer, element_name, version),
            Self::RouteCurrent(value) => {
                value.write_to_with_warnings(writer, element_name, version, warnings)
            }
            Self::RouteRoad(value) => {
                value.write_to_with_warnings(writer, element_name, version, warnings)
            }
            Self::RouteLane(value) => {
                value.write_to_with_warnings(writer, element_name, version, warnings)
            }
            Self::Trajectory(value) => {
                value.write_to_with_warnings(writer, element_name, version, warnings)
            }
        }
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
        for child in wrapper.children().filter(roxmltree::Node::is_element) {
            match child.tag_name().name() {
                "WorldPosition" => return Ok(Self::World(WorldPosition::parse_node(child)?)),
                "RelativeWorldPosition" => {
                    return Ok(Self::RelativeWorld(RelativeWorldPosition::parse_node(
                        child,
                    )?));
                }
                "RelativeObjectPosition" => {
                    return Ok(Self::RelativeObject(RelativeObjectPosition::parse_node(
                        child,
                    )?));
                }
                "RoadPosition" => return Ok(Self::Road(RoadPosition::parse_node(child)?)),
                "RelativeRoadPosition" => {
                    return Ok(Self::RelativeRoad(RelativeRoadPosition::parse_node(child)?));
                }
                "LanePosition" => return Ok(Self::Lane(LanePosition::parse_node(child)?)),
                "RelativeLanePosition" => {
                    return Ok(Self::RelativeLane(RelativeLanePosition::parse_node(child)?));
                }
                "GeoPosition" => return Ok(Self::Geo(GeoPosition::parse_node(child)?)),
                "RoutePosition" => {
                    if let Some(in_route) = child
                        .children()
                        .find(|node| node.is_element() && node.has_tag_name("InRoutePosition"))
                    {
                        if in_route
                            .children()
                            .any(|node| node.is_element() && node.has_tag_name("FromCurrentEntity"))
                        {
                            return Ok(Self::RouteCurrent(
                                RoutePositionOfCurrentEntity::parse_node(wrapper, version)?,
                            ));
                        }
                        if in_route.children().any(|node| {
                            node.is_element() && node.has_tag_name("FromRoadCoordinates")
                        }) {
                            return Ok(Self::RouteRoad(
                                RoutePositionInRoadCoordinates::parse_node(wrapper, version)?,
                            ));
                        }
                        if in_route.children().any(|node| {
                            node.is_element() && node.has_tag_name("FromLaneCoordinates")
                        }) {
                            return Ok(Self::RouteLane(
                                RoutePositionInLaneCoordinates::parse_node(wrapper, version)?,
                            ));
                        }
                    }
                    return Err(Error::named_exception(
                        "NotAValidElement",
                        "element is not a valid route position",
                    ));
                }
                "TrajectoryPosition" => {
                    return Ok(Self::Trajectory(TrajectoryPosition::parse_node(
                        wrapper, version,
                    )?));
                }
                _ => {}
            }
        }
        Err(Error::named_exception(
            "NotAValidElement",
            format!(
                "element {} is not a valid position",
                wrapper.tag_name().name()
            ),
        ))
    }
}

#[derive(Debug, Clone)]
pub struct WorldPosition {
    x: NumericValue,
    y: NumericValue,
    z: Option<NumericValue>,
    h: Option<NumericValue>,
    p: Option<NumericValue>,
    r: Option<NumericValue>,
}

impl WorldPosition {
    pub fn new(
        x: NumericValue,
        y: NumericValue,
        z: Option<NumericValue>,
        h: Option<NumericValue>,
        p: Option<NumericValue>,
        r: Option<NumericValue>,
    ) -> Self {
        Self { x, y, z, h, p, r }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("x".to_owned(), self.x.python_string()),
            ("y".to_owned(), self.y.python_string()),
        ];
        for (name, value) in [
            ("z", &self.z),
            ("h", &self.h),
            ("p", &self.p),
            ("r", &self.r),
        ] {
            if let Some(value) = value {
                attributes.push((name.to_owned(), value.python_string()));
            }
        }
        attributes
    }

    pub fn x(&self) -> &NumericValue {
        &self.x
    }

    pub fn y(&self) -> &NumericValue {
        &self.y
    }

    pub fn z(&self) -> Option<&NumericValue> {
        self.z.as_ref()
    }

    pub fn h(&self) -> Option<&NumericValue> {
        self.h.as_ref()
    }

    pub fn p(&self) -> Option<&NumericValue> {
        self.p.as_ref()
    }

    pub fn r(&self) -> Option<&NumericValue> {
        self.r.as_ref()
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        _version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "WorldPosition",
            &self.attributes(),
            None,
            _version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "WorldPosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "x")?)?,
            NumericValue::parse(required_attribute(node, "y")?)?,
            node.attribute("z").map(NumericValue::parse).transpose()?,
            node.attribute("h").map(NumericValue::parse).transpose()?,
            node.attribute("p").map(NumericValue::parse).transpose()?,
            node.attribute("r").map(NumericValue::parse).transpose()?,
        ))
    }
}

impl PartialEq for WorldPosition {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
    }
}
impl Eq for WorldPosition {}

#[derive(Debug, Clone)]
pub struct RelativeWorldPosition {
    entity: String,
    dx: NumericValue,
    dy: NumericValue,
    dz: NumericValue,
    orientation: Orientation,
}

impl RelativeWorldPosition {
    pub fn new(
        entity: impl Into<String>,
        dx: NumericValue,
        dy: NumericValue,
        dz: NumericValue,
        orientation: Orientation,
    ) -> Self {
        Self {
            entity: entity.into(),
            dx,
            dy,
            dz,
            orientation,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("dx".to_owned(), self.dx.python_string()),
            ("dy".to_owned(), self.dy.python_string()),
            ("dz".to_owned(), self.dz.python_string()),
        ]
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn dx(&self) -> &NumericValue {
        &self.dx
    }

    pub fn dy(&self) -> &NumericValue {
        &self.dy
    }

    pub fn dz(&self) -> &NumericValue {
        &self.dz
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "RelativeWorldPosition",
            &self.attributes(),
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(
            document.root_element(),
            "RelativeWorldPosition",
        )?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "entityRef")?,
            NumericValue::parse(required_attribute(node, "dx")?)?,
            NumericValue::parse(required_attribute(node, "dy")?)?,
            NumericValue::parse(required_attribute(node, "dz")?)?,
            optional_orientation(node)?,
        ))
    }
}

impl PartialEq for RelativeWorldPosition {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes() && self.orientation == other.orientation
    }
}
impl Eq for RelativeWorldPosition {}

#[derive(Debug, Clone)]
pub struct RelativeObjectPosition {
    entity: String,
    dx: NumericValue,
    dy: NumericValue,
    dz: Option<NumericValue>,
    orientation: Orientation,
}

impl RelativeObjectPosition {
    pub fn new(
        entity: impl Into<String>,
        dx: NumericValue,
        dy: NumericValue,
        dz: Option<NumericValue>,
        orientation: Orientation,
    ) -> Self {
        Self {
            entity: entity.into(),
            dx,
            dy,
            dz,
            orientation,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("dx".to_owned(), self.dx.python_string()),
            ("dy".to_owned(), self.dy.python_string()),
        ];
        if let Some(dz) = &self.dz {
            attributes.push(("dz".to_owned(), dz.python_string()));
        }
        attributes
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn dx(&self) -> &NumericValue {
        &self.dx
    }

    pub fn dy(&self) -> &NumericValue {
        &self.dy
    }

    pub fn dz(&self) -> Option<&NumericValue> {
        self.dz.as_ref()
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "RelativeObjectPosition",
            &self.attributes(),
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(
            document.root_element(),
            "RelativeObjectPosition",
        )?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "entityRef")?,
            NumericValue::parse(required_attribute(node, "dx")?)?,
            NumericValue::parse(required_attribute(node, "dy")?)?,
            node.attribute("dz").map(NumericValue::parse).transpose()?,
            optional_orientation(node)?,
        ))
    }
}

impl PartialEq for RelativeObjectPosition {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes() && self.orientation == other.orientation
    }
}
impl Eq for RelativeObjectPosition {}

#[derive(Debug, Clone)]
pub struct RoadPosition {
    s: NumericValue,
    t: NumericValue,
    road_id: String,
    orientation: Orientation,
}

impl RoadPosition {
    pub fn new(
        s: NumericValue,
        t: NumericValue,
        road_id: impl Into<String>,
        orientation: Orientation,
    ) -> Self {
        Self {
            s,
            t,
            road_id: road_id.into(),
            orientation,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("roadId".to_owned(), self.road_id.clone()),
            ("s".to_owned(), self.s.python_string()),
            ("t".to_owned(), self.t.python_string()),
        ]
    }

    pub fn s(&self) -> &NumericValue {
        &self.s
    }

    pub fn t(&self) -> &NumericValue {
        &self.t
    }

    pub fn road_id(&self) -> &str {
        &self.road_id
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "RoadPosition",
            &self.attributes(),
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "RoadPosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "s")?)?,
            NumericValue::parse(required_attribute(node, "t")?)?,
            required_attribute(node, "roadId")?,
            optional_orientation(node)?,
        ))
    }
}

impl PartialEq for RoadPosition {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes() && self.orientation == other.orientation
    }
}
impl Eq for RoadPosition {}

#[derive(Debug, Clone)]
pub struct RelativeRoadPosition {
    ds: NumericValue,
    dt: NumericValue,
    entity: String,
    orientation: Orientation,
}

impl RelativeRoadPosition {
    pub fn new(
        ds: NumericValue,
        dt: NumericValue,
        entity: impl Into<String>,
        orientation: Orientation,
    ) -> Self {
        Self {
            ds,
            dt,
            entity: entity.into(),
            orientation,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("ds".to_owned(), self.ds.python_string()),
            ("dt".to_owned(), self.dt.python_string()),
        ]
    }

    pub fn ds(&self) -> &NumericValue {
        &self.ds
    }

    pub fn dt(&self) -> &NumericValue {
        &self.dt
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
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "RelativeRoadPosition",
            &self.attributes(),
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "RelativeRoadPosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "ds")?)?,
            NumericValue::parse(required_attribute(node, "dt")?)?,
            required_attribute(node, "entityRef")?,
            optional_orientation(node)?,
        ))
    }
}

impl PartialEq for RelativeRoadPosition {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes() && self.orientation == other.orientation
    }
}
impl Eq for RelativeRoadPosition {}

#[derive(Debug, Clone)]
pub struct LanePosition {
    s: NumericValue,
    offset: NumericValue,
    lane_id: String,
    road_id: String,
    orientation: Orientation,
    layer: Option<LaneLayerType>,
}

impl LanePosition {
    pub fn new(
        s: NumericValue,
        offset: NumericValue,
        lane_id: impl Into<String>,
        road_id: impl Into<String>,
        orientation: Orientation,
        layer: Option<LaneLayerType>,
    ) -> Self {
        Self {
            s,
            offset,
            lane_id: lane_id.into(),
            road_id: road_id.into(),
            orientation,
            layer,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            ("roadId".to_owned(), self.road_id.clone()),
            ("laneId".to_owned(), self.lane_id.clone()),
            ("s".to_owned(), self.s.python_string()),
            ("offset".to_owned(), self.offset.python_string()),
        ];
        if let Some(layer) = &self.layer {
            if !(1 <= version.major() && 4 <= version.minor()) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "Lane layers require OpenSCENARIO 1.4",
                ));
            }
            attributes.push(("layer".to_owned(), layer.raw_name().to_owned()));
        }
        Ok(attributes)
    }

    pub fn s(&self) -> &NumericValue {
        &self.s
    }

    pub fn offset(&self) -> &NumericValue {
        &self.offset
    }

    pub fn lane_id(&self) -> &str {
        &self.lane_id
    }

    pub fn road_id(&self) -> &str {
        &self.road_id
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn layer(&self) -> Option<&LaneLayerType> {
        self.layer.as_ref()
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "LanePosition",
            &self.attributes(version)?,
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "LanePosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "s")?)?,
            NumericValue::parse(required_attribute(node, "offset")?)?,
            required_attribute(node, "laneId")?,
            required_attribute(node, "roadId")?,
            optional_orientation(node)?,
            node.attribute("layer")
                .map(LaneLayerType::parse)
                .transpose()?,
        ))
    }
}

impl PartialEq for LanePosition {
    fn eq(&self, other: &Self) -> bool {
        self.road_id == other.road_id
            && self.lane_id == other.lane_id
            && self.s.python_string() == other.s.python_string()
            && self.offset.python_string() == other.offset.python_string()
            && self.orientation == other.orientation
            && self.layer == other.layer
    }
}
impl Eq for LanePosition {}

#[derive(Debug, Clone)]
pub struct RelativeLanePosition {
    d_lane: String,
    entity: String,
    offset: NumericValue,
    ds: Option<NumericValue>,
    ds_lane: Option<NumericValue>,
    orientation: Orientation,
}

impl RelativeLanePosition {
    pub fn new(
        d_lane: impl Into<String>,
        entity: impl Into<String>,
        offset: NumericValue,
        ds: Option<NumericValue>,
        ds_lane: Option<NumericValue>,
        orientation: Orientation,
    ) -> Result<Self, Error> {
        if ds.is_some() && ds_lane.is_some() {
            return Err(Error::named_exception(
                "ToManyOptionalArguments",
                "Not both of ds and dsLane can be used.",
            ));
        }
        if ds.is_none() && ds_lane.is_none() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "Either ds or dsLane is needed as input.",
            ));
        }
        Ok(Self {
            d_lane: d_lane.into(),
            entity: entity.into(),
            offset,
            ds,
            ds_lane,
            orientation,
        })
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![("entityRef".to_owned(), self.entity.clone())];
        if let Some(ds) = &self.ds {
            attributes.push(("ds".to_owned(), ds.python_string()));
        }
        if let Some(ds_lane) = &self.ds_lane {
            if version == OpenScenarioVersion::new(1, 0) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "dsLane was introduced in OpenSCENARIO V1.1, not in 1.0",
                ));
            }
            attributes.push(("dsLane".to_owned(), ds_lane.python_string()));
        }
        attributes.push(("offset".to_owned(), self.offset.python_string()));
        attributes.push(("dLane".to_owned(), self.d_lane.clone()));
        Ok(attributes)
    }

    pub fn d_lane(&self) -> &str {
        &self.d_lane
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn offset(&self) -> &NumericValue {
        &self.offset
    }

    pub fn ds(&self) -> Option<&NumericValue> {
        self.ds.as_ref()
    }

    pub fn ds_lane(&self) -> Option<&NumericValue> {
        self.ds_lane.as_ref()
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        write_wrapped(
            writer,
            element_name,
            "RelativeLanePosition",
            &self.attributes(version)?,
            Some((&self.orientation, false)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "RelativeLanePosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Self::new(
            required_attribute(node, "dLane")?,
            required_attribute(node, "entityRef")?,
            NumericValue::parse(required_attribute(node, "offset")?)?,
            node.attribute("ds").map(NumericValue::parse).transpose()?,
            node.attribute("dsLane")
                .map(NumericValue::parse)
                .transpose()?,
            optional_orientation(node)?,
        )
    }
}

impl PartialEq for RelativeLanePosition {
    fn eq(&self, other: &Self) -> bool {
        self.entity == other.entity
            && self.d_lane == other.d_lane
            && self.offset.python_string() == other.offset.python_string()
            && self.ds.as_ref().map(NumericValue::python_string)
                == other.ds.as_ref().map(NumericValue::python_string)
            && self.ds_lane.as_ref().map(NumericValue::python_string)
                == other.ds_lane.as_ref().map(NumericValue::python_string)
            && self.orientation == other.orientation
    }
}
impl Eq for RelativeLanePosition {}

#[derive(Debug, Clone)]
pub struct GeoPosition {
    latitude: NumericValue,
    longitude: NumericValue,
    height: Option<NumericValue>,
    orientation: Orientation,
    vertical_road_selection: Option<String>,
}

impl GeoPosition {
    pub fn new(
        latitude: NumericValue,
        longitude: NumericValue,
        height: Option<NumericValue>,
        orientation: Orientation,
        vertical_road_selection: Option<String>,
    ) -> Self {
        Self {
            latitude,
            longitude,
            height,
            orientation,
            vertical_road_selection,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if version == OpenScenarioVersion::new(1, 1) {
            attributes.push(("longitude".to_owned(), self.longitude.python_string()));
            attributes.push(("latitude".to_owned(), self.latitude.python_string()));
            if let Some(height) = &self.height {
                attributes.push(("height".to_owned(), height.python_string()));
            }
        } else {
            attributes.push(("longitudeDeg".to_owned(), self.longitude.python_string()));
            attributes.push(("latitudeDeg".to_owned(), self.latitude.python_string()));
            if let Some(height) = &self.height {
                attributes.push(("altitude".to_owned(), height.python_string()));
            }
            if 1 <= version.major()
                && 3 <= version.minor()
                && let Some(selection) = &self.vertical_road_selection
            {
                attributes.push(("verticalRoadSelection".to_owned(), selection.clone()));
            }
        }
        attributes
    }

    pub fn latitude(&self) -> &NumericValue {
        &self.latitude
    }

    pub fn longitude(&self) -> &NumericValue {
        &self.longitude
    }

    pub fn height(&self) -> Option<&NumericValue> {
        self.height.as_ref()
    }

    pub fn orientation(&self) -> &Orientation {
        &self.orientation
    }

    pub fn vertical_road_selection(&self) -> Option<&str> {
        self.vertical_road_selection.as_deref()
    }

    pub fn to_xml(
        &self,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer, element_name, version)?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        element_name: &str,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "GeoPosition was introduced in OpenSCENARIO V1.1",
            ));
        }
        write_wrapped(
            writer,
            element_name,
            "GeoPosition",
            &self.attributes(version),
            Some((&self.orientation, true)),
            version,
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(find_child(document.root_element(), "GeoPosition")?)
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let longitude = node
            .attribute("longitude")
            .or_else(|| node.attribute("longitudeDeg"))
            .ok_or_else(|| {
                Error::named_exception("KeyError", "Cannot find valid longitude for GeoPosition")
            })?;
        let latitude = node
            .attribute("latitude")
            .or_else(|| node.attribute("latitudeDeg"))
            .ok_or_else(|| {
                Error::named_exception("KeyError", "Cannot find valid latitude for GeoPosition")
            })?;
        let height = node
            .attribute("height")
            .or_else(|| node.attribute("altitude"))
            .map(NumericValue::parse)
            .transpose()?;
        Ok(Self::new(
            NumericValue::parse(latitude)?,
            NumericValue::parse(longitude)?,
            height,
            optional_orientation(node)?,
            node.attribute("verticalRoadSelection").map(str::to_owned),
        ))
    }
}

impl PartialEq for GeoPosition {
    fn eq(&self, other: &Self) -> bool {
        self.latitude.python_string() == other.latitude.python_string()
            && self.longitude.python_string() == other.longitude.python_string()
            && self.height.as_ref().map(NumericValue::python_string)
                == other.height.as_ref().map(NumericValue::python_string)
            && self.orientation == other.orientation
            && self.vertical_road_selection == other.vertical_road_selection
    }
}
impl Eq for GeoPosition {}
