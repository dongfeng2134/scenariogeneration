use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::actions::CoordinateSystem;
use super::super::diagnostics::Warning;
use super::super::entity_ref::EntityRef;
use super::super::enums::{
    AngleType, DirectionalDimension, ObjectType, RelativeDistanceType, RoutingAlgorithm, Rule,
    StoryboardElementState, StoryboardElementType,
};
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::position_basic::Position;
use super::super::version::OpenScenarioVersion;
use super::AttributeResult;
use super::xml::{
    append_position, element_root, find_child, find_condition, finish, render_node, write_empty,
    write_end, write_start,
};

fn bool_string(value: bool) -> String {
    if value {
        "true".to_owned()
    } else {
        "false".to_owned()
    }
}

fn parse_bool(value: &str, name: &str) -> Result<bool, Error> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(Error::invalid_attribute(name, value, "a boolean")),
    }
}

fn push_wire(
    warnings: &mut Vec<Warning>,
    result: Result<(&str, Vec<Warning>), Error>,
) -> Result<String, Error> {
    let (name, new_warnings) = result?;
    warnings.extend(new_warnings);
    Ok(name.to_owned())
}

fn wrap_entity_condition<F>(body: F) -> Result<(String, Vec<Warning>), Error>
where
    F: FnOnce(&mut Writer<Vec<u8>>, &mut Vec<Warning>) -> Result<(), Error>,
{
    let mut writer = Writer::new(Vec::new());
    let mut warnings = Vec::new();
    write_start(&mut writer, "EntityCondition", &[])?;
    body(&mut writer, &mut warnings)?;
    write_end(&mut writer, "EntityCondition")?;
    finish(writer, warnings)
}

fn parse_entity_xml<T, F>(
    xml: &str,
    tag: &str,
    version: OpenScenarioVersion,
    parser: F,
) -> Result<T, Error>
where
    F: FnOnce(roxmltree::Node<'_, '_>, OpenScenarioVersion) -> Result<T, Error>,
{
    let document = element_root(xml)?;
    let condition = find_condition(document.root_element(), tag)?;
    parser(condition, version)
}

fn parse_value_xml<T, F>(xml: &str, tag: &str, parser: F) -> Result<T, Error>
where
    F: FnOnce(roxmltree::Node<'_, '_>) -> Result<T, Error>,
{
    let document = element_root(xml)?;
    let condition = find_condition(document.root_element(), tag)?;
    parser(condition)
}

/// All supported entity trigger conditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityCondition {
    EndOfRoad(EndOfRoadCondition),
    Collision(CollisionCondition),
    Offroad(OffroadCondition),
    TimeHeadway(TimeHeadwayCondition),
    TimeToCollision(TimeToCollisionCondition),
    Acceleration(AccelerationCondition),
    StandStill(StandStillCondition),
    Speed(SpeedCondition),
    RelativeSpeed(RelativeSpeedCondition),
    TraveledDistance(TraveledDistanceCondition),
    ReachPosition(ReachPositionCondition),
    Distance(DistanceCondition),
    RelativeDistance(RelativeDistanceCondition),
    RelativeClearance(RelativeClearanceCondition),
    Angle(AngleCondition),
    RelativeAngle(RelativeAngleCondition),
}

impl EntityCondition {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        match self {
            Self::EndOfRoad(value) => value.to_xml_with_warnings(version),
            Self::Collision(value) => value.to_xml_with_warnings(version),
            Self::Offroad(value) => value.to_xml_with_warnings(version),
            Self::TimeHeadway(value) => value.to_xml_with_warnings(version),
            Self::TimeToCollision(value) => value.to_xml_with_warnings(version),
            Self::Acceleration(value) => value.to_xml_with_warnings(version),
            Self::StandStill(value) => value.to_xml_with_warnings(version),
            Self::Speed(value) => value.to_xml_with_warnings(version),
            Self::RelativeSpeed(value) => value.to_xml_with_warnings(version),
            Self::TraveledDistance(value) => value.to_xml_with_warnings(version),
            Self::ReachPosition(value) => value.to_xml_with_warnings(version),
            Self::Distance(value) => value.to_xml_with_warnings(version),
            Self::RelativeDistance(value) => value.to_xml_with_warnings(version),
            Self::RelativeClearance(value) => value.to_xml_with_warnings(version),
            Self::Angle(value) => value.to_xml_with_warnings(version),
            Self::RelativeAngle(value) => value.to_xml_with_warnings(version),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let condition = if wrapper.has_tag_name("EntityCondition") {
            wrapper
                .children()
                .find(roxmltree::Node::is_element)
                .ok_or_else(|| {
                    Error::named_exception(
                        "NotAValidElement",
                        "element is not a valid entity condition",
                    )
                })?
        } else {
            wrapper
        };
        match condition.tag_name().name() {
            "EndOfRoadCondition" => EndOfRoadCondition::parse_node(condition).map(Self::EndOfRoad),
            "CollisionCondition" => CollisionCondition::parse_node(condition).map(Self::Collision),
            "OffroadCondition" => OffroadCondition::parse_node(condition).map(Self::Offroad),
            "TimeHeadwayCondition" => {
                TimeHeadwayCondition::parse_node(condition).map(Self::TimeHeadway)
            }
            "TimeToCollisionCondition" => {
                TimeToCollisionCondition::parse_node(condition, version).map(Self::TimeToCollision)
            }
            "AccelerationCondition" => {
                AccelerationCondition::parse_node(condition).map(Self::Acceleration)
            }
            "StandStillCondition" => {
                StandStillCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::StandStill)
            }
            "SpeedCondition" => SpeedCondition::parse_node(condition).map(Self::Speed),
            "RelativeSpeedCondition" => {
                RelativeSpeedCondition::parse_node(condition).map(Self::RelativeSpeed)
            }
            "TraveledDistanceCondition" => {
                TraveledDistanceCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::TraveledDistance)
            }
            "ReachPositionCondition" => {
                ReachPositionCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::ReachPosition)
            }
            "DistanceCondition" => {
                DistanceCondition::parse_xml(&render_node(condition)?, version).map(Self::Distance)
            }
            "RelativeDistanceCondition" => {
                RelativeDistanceCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::RelativeDistance)
            }
            "RelativeClearanceCondition" => {
                RelativeClearanceCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::RelativeClearance)
            }
            "AngleCondition" => {
                AngleCondition::parse_xml(&render_node(condition)?, version).map(Self::Angle)
            }
            "RelativeAngleCondition" => {
                RelativeAngleCondition::parse_xml(&render_node(condition)?, version)
                    .map(Self::RelativeAngle)
            }
            name => Err(Error::named_exception(
                "NotAValidElement",
                format!("element {name} is not a valid entity condition"),
            )),
        }
    }
}

/// All supported value trigger conditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueCondition {
    Parameter(ParameterCondition),
    Variable(VariableCondition),
    TimeOfDay(TimeOfDayCondition),
    SimulationTime(SimulationTimeCondition),
    StoryboardElementState(StoryboardElementStateCondition),
    UserDefinedValue(UserDefinedValueCondition),
    TrafficSignal(TrafficSignalCondition),
    TrafficSignalController(TrafficSignalControllerCondition),
}

impl ValueCondition {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        match self {
            Self::Parameter(value) => value.to_xml_with_warnings(version),
            Self::Variable(value) => value.to_xml_with_warnings(version),
            Self::TimeOfDay(value) => value.to_xml_with_warnings(version),
            Self::SimulationTime(value) => value.to_xml_with_warnings(version),
            Self::StoryboardElementState(value) => value.to_xml_with_warnings(version),
            Self::UserDefinedValue(value) => value.to_xml_with_warnings(version),
            Self::TrafficSignal(value) => value.to_xml_with_warnings(version),
            Self::TrafficSignalController(value) => value.to_xml_with_warnings(version),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        Self::parse_node(document.root_element(), version)
    }

    pub(crate) fn parse_node(
        wrapper: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let condition = if wrapper.has_tag_name("ByValueCondition") {
            wrapper
                .children()
                .find(roxmltree::Node::is_element)
                .ok_or_else(|| {
                    Error::named_exception(
                        "NotAValidElement",
                        "element is not a valid value condition",
                    )
                })?
        } else {
            wrapper
        };
        match condition.tag_name().name() {
            "ParameterCondition" => {
                ParameterCondition::parse_xml(&render_node(condition)?).map(Self::Parameter)
            }
            "VariableCondition" => {
                VariableCondition::parse_xml(&render_node(condition)?).map(Self::Variable)
            }
            "TimeOfDayCondition" => {
                TimeOfDayCondition::parse_xml(&render_node(condition)?).map(Self::TimeOfDay)
            }
            "SimulationTimeCondition" => {
                SimulationTimeCondition::parse_xml(&render_node(condition)?)
                    .map(Self::SimulationTime)
            }
            "StoryboardElementStateCondition" => {
                StoryboardElementStateCondition::parse_xml(&render_node(condition)?)
                    .map(Self::StoryboardElementState)
            }
            "UserDefinedValueCondition" => {
                UserDefinedValueCondition::parse_xml(&render_node(condition)?)
                    .map(Self::UserDefinedValue)
            }
            "TrafficSignalCondition" => {
                TrafficSignalCondition::parse_xml(&render_node(condition)?).map(Self::TrafficSignal)
            }
            "TrafficSignalControllerCondition" => {
                TrafficSignalControllerCondition::parse_xml(&render_node(condition)?)
                    .map(Self::TrafficSignalController)
            }
            name => Err(Error::named_exception(
                "NotAValidElement",
                format!("element {name} is not a valid value condition"),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndOfRoadCondition {
    duration: NumericValue,
}

impl EndOfRoadCondition {
    pub fn new(duration: NumericValue) -> Self {
        Self { duration }
    }
    pub fn duration(&self) -> &NumericValue {
        &self.duration
    }
    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("duration".to_owned(), self.duration.python_string())]
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        wrap_entity_condition(|writer, _| {
            write_empty(writer, "EndOfRoadCondition", &self.attributes())
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "EndOfRoadCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(NumericValue::parse(required_attribute(
            node, "duration",
        )?)?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollisionTarget {
    EntityRef(String),
    ObjectType(ObjectType),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionCondition {
    target: CollisionTarget,
}

impl CollisionCondition {
    pub fn new(target: CollisionTarget) -> Self {
        Self { target }
    }
    pub fn entity_ref(entity: impl Into<String>) -> Self {
        Self::new(CollisionTarget::EntityRef(entity.into()))
    }
    pub fn object_type(object_type: ObjectType) -> Self {
        Self::new(CollisionTarget::ObjectType(object_type))
    }
    pub fn target(&self) -> &CollisionTarget {
        &self.target
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        wrap_entity_condition(|writer, warnings| {
            write_start(writer, "CollisionCondition", &[])?;
            match &self.target {
                CollisionTarget::EntityRef(entity) => {
                    EntityRef::new(entity.clone()).write_to(writer, "EntityRef")?;
                }
                CollisionTarget::ObjectType(object_type) => {
                    let value = push_wire(warnings, object_type.wire_name(version))?;
                    write_empty(writer, "ByType", &[("type".to_owned(), value)])?;
                }
            }
            write_end(writer, "CollisionCondition")
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "CollisionCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if let Some(by_type) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ByType"))
        {
            return ObjectType::parse(required_attribute(by_type, "type")?).map(Self::object_type);
        }
        let reference = find_child(node, "EntityRef")?;
        Ok(Self::entity_ref(required_attribute(
            reference,
            "entityRef",
        )?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffroadCondition {
    duration: NumericValue,
}

impl OffroadCondition {
    pub fn new(duration: NumericValue) -> Self {
        Self { duration }
    }
    pub fn duration(&self) -> &NumericValue {
        &self.duration
    }
    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("duration".to_owned(), self.duration.python_string())]
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        wrap_entity_condition(|writer, _| {
            write_empty(writer, "OffroadCondition", &self.attributes())
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "OffroadCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(NumericValue::parse(required_attribute(
            node, "duration",
        )?)?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeHeadwayCondition {
    entity: String,
    value: NumericValue,
    rule: Rule,
    along_route: bool,
    free_space: bool,
    relative_distance_type: RelativeDistanceType,
    coordinate_system: CoordinateSystem,
    routing_algorithm: Option<RoutingAlgorithm>,
}

impl TimeHeadwayCondition {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the OpenSCENARIO condition fields"
    )]
    pub fn new(
        entity: impl Into<String>,
        value: NumericValue,
        rule: Rule,
        along_route: bool,
        free_space: bool,
        relative_distance_type: RelativeDistanceType,
        coordinate_system: CoordinateSystem,
        routing_algorithm: Option<RoutingAlgorithm>,
    ) -> Self {
        Self {
            entity: entity.into(),
            value,
            rule,
            along_route,
            free_space,
            relative_distance_type,
            coordinate_system,
            routing_algorithm,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("value".to_owned(), self.value.python_string()),
        ];
        if version == OpenScenarioVersion::new(1, 0) {
            attributes.push(("alongRoute".to_owned(), bool_string(self.along_route)));
        } else {
            attributes.push((
                "relativeDistanceType".to_owned(),
                push_wire(
                    &mut warnings,
                    self.relative_distance_type.wire_name(version),
                )?,
            ));
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, self.coordinate_system.wire_name(version))?,
            ));
        }
        attributes.push(("freespace".to_owned(), bool_string(self.free_space)));
        attributes.push((
            "rule".to_owned(),
            push_wire(&mut warnings, self.rule.wire_name(version))?,
        ));
        if let Some(routing) = &self.routing_algorithm {
            if version.minor() < 2 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "RoutingAlgorithm in TimeHeadwayCondition was added in OSC V1.2",
                ));
            }
            attributes.push((
                "routingAlgorithm".to_owned(),
                push_wire(&mut warnings, routing.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "TimeHeadwayCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "TimeHeadwayCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let along_route = node
            .attribute("alongRoute")
            .map(|value| parse_bool(value, "alongRoute"))
            .transpose()?
            .unwrap_or(true);
        let relative_distance_type = node
            .attribute("relativeDistanceType")
            .map(RelativeDistanceType::parse)
            .transpose()?
            .unwrap_or_else(RelativeDistanceType::longitudinal);
        let coordinate_system = node
            .attribute("coordinateSystem")
            .map(CoordinateSystem::parse)
            .transpose()?
            .unwrap_or_else(CoordinateSystem::road);
        let routing_algorithm = node
            .attribute("routingAlgorithm")
            .map(RoutingAlgorithm::parse)
            .transpose()?;
        Ok(Self::new(
            required_attribute(node, "entityRef")?,
            NumericValue::parse(required_attribute(node, "value")?)?,
            Rule::parse(required_attribute(node, "rule")?)?,
            along_route,
            parse_bool(required_attribute(node, "freespace")?, "freespace")?,
            relative_distance_type,
            coordinate_system,
            routing_algorithm,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeToCollisionTarget {
    EntityRef(String),
    Position(Box<Position>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeToCollisionCondition {
    value: NumericValue,
    rule: Rule,
    along_route: bool,
    free_space: bool,
    target: TimeToCollisionTarget,
    relative_distance_type: RelativeDistanceType,
    coordinate_system: CoordinateSystem,
    routing_algorithm: Option<RoutingAlgorithm>,
}

impl TimeToCollisionCondition {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the OpenSCENARIO condition fields"
    )]
    pub fn new(
        value: NumericValue,
        rule: Rule,
        target: TimeToCollisionTarget,
        along_route: bool,
        free_space: bool,
        relative_distance_type: RelativeDistanceType,
        coordinate_system: CoordinateSystem,
        routing_algorithm: Option<RoutingAlgorithm>,
    ) -> Self {
        Self {
            value,
            rule,
            along_route,
            free_space,
            target,
            relative_distance_type,
            coordinate_system,
            routing_algorithm,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![("value".to_owned(), self.value.python_string())];
        if version == OpenScenarioVersion::new(1, 0) {
            attributes.push(("alongRoute".to_owned(), bool_string(self.along_route)));
        } else {
            attributes.push((
                "relativeDistanceType".to_owned(),
                push_wire(
                    &mut warnings,
                    self.relative_distance_type.wire_name(version),
                )?,
            ));
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, self.coordinate_system.wire_name(version))?,
            ));
        }
        attributes.push(("freespace".to_owned(), bool_string(self.free_space)));
        attributes.push((
            "rule".to_owned(),
            push_wire(&mut warnings, self.rule.wire_name(version))?,
        ));
        if let Some(routing) = &self.routing_algorithm {
            if version.minor() < 2 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "RoutingAlgorithm in TimeHeadwayCondition was added in OSC V1.2",
                ));
            }
            attributes.push((
                "routingAlgorithm".to_owned(),
                push_wire(&mut warnings, routing.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_start(writer, "TimeToCollisionCondition", &attributes)?;
            write_start(writer, "TimeToCollisionConditionTarget", &[])?;
            match &self.target {
                TimeToCollisionTarget::EntityRef(entity) => {
                    EntityRef::new(entity.clone()).write_to(writer, "EntityRef")?;
                }
                TimeToCollisionTarget::Position(position) => {
                    append_position(writer, position, version, warnings)?;
                }
            }
            write_end(writer, "TimeToCollisionConditionTarget")?;
            write_end(writer, "TimeToCollisionCondition")
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "TimeToCollisionCondition", version, Self::parse_node)
    }
    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let along_route = node
            .attribute("alongRoute")
            .map(|value| parse_bool(value, "alongRoute"))
            .transpose()?
            .unwrap_or(true);
        let relative_distance_type = node
            .attribute("relativeDistanceType")
            .map(RelativeDistanceType::parse)
            .transpose()?
            .unwrap_or_else(RelativeDistanceType::longitudinal);
        let coordinate_system = node
            .attribute("coordinateSystem")
            .map(CoordinateSystem::parse)
            .transpose()?
            .unwrap_or_else(CoordinateSystem::road);
        let routing_algorithm = node
            .attribute("routingAlgorithm")
            .map(RoutingAlgorithm::parse)
            .transpose()?;
        let target_node = find_child(node, "TimeToCollisionConditionTarget")?;
        let target = if let Some(entity) = target_node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("EntityRef"))
        {
            TimeToCollisionTarget::EntityRef(required_attribute(entity, "entityRef")?.to_owned())
        } else if let Some(position) = target_node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Position"))
        {
            TimeToCollisionTarget::Position(Box::new(Position::parse_node(position, version)?))
        } else {
            return Err(Error::validation(
                "No TimeToCollisionConditionTarget found while parsing TimeToCollisionCondition.",
            ));
        };
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "value")?)?,
            Rule::parse(required_attribute(node, "rule")?)?,
            target,
            along_route,
            parse_bool(required_attribute(node, "freespace")?, "freespace")?,
            relative_distance_type,
            coordinate_system,
            routing_algorithm,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccelerationCondition {
    value: NumericValue,
    rule: Rule,
    direction: Option<DirectionalDimension>,
}

impl AccelerationCondition {
    pub fn new(value: NumericValue, rule: Rule, direction: Option<DirectionalDimension>) -> Self {
        Self {
            value,
            rule,
            direction,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("value".to_owned(), self.value.python_string()),
            (
                "rule".to_owned(),
                push_wire(&mut warnings, self.rule.wire_name(version))?,
            ),
        ];
        if let Some(direction) = &self.direction {
            if version.major() == 1 && version.minor() <= 1 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "Direction was introduced in OSC 1.2",
                ));
            }
            attributes.push((
                "direction".to_owned(),
                push_wire(&mut warnings, direction.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "AccelerationCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "AccelerationCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "value")?)?,
            Rule::parse(required_attribute(node, "rule")?)?,
            node.attribute("direction")
                .map(DirectionalDimension::parse)
                .transpose()?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandStillCondition {
    duration: NumericValue,
}

impl StandStillCondition {
    pub fn new(duration: NumericValue) -> Self {
        Self { duration }
    }
    pub fn duration(&self) -> &NumericValue {
        &self.duration
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        wrap_entity_condition(|writer, _| {
            write_empty(
                writer,
                "StandStillCondition",
                &[("duration".to_owned(), self.duration.python_string())],
            )
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "StandStillCondition", version, |node, _| {
            Ok(Self::new(NumericValue::parse(required_attribute(
                node, "duration",
            )?)?))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedCondition {
    value: NumericValue,
    rule: Rule,
    directional_dimension: Option<DirectionalDimension>,
}

impl SpeedCondition {
    pub fn new(
        value: NumericValue,
        rule: Rule,
        directional_dimension: Option<DirectionalDimension>,
    ) -> Self {
        Self {
            value,
            rule,
            directional_dimension,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("value".to_owned(), self.value.python_string()),
            (
                "rule".to_owned(),
                push_wire(&mut warnings, self.rule.wire_name(version))?,
            ),
        ];
        if let Some(direction) = &self.directional_dimension {
            if version.major() == 1 && version.minor() <= 1 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "Direction was introduced in OSC 1.2",
                ));
            }
            attributes.push((
                "direction".to_owned(),
                push_wire(&mut warnings, direction.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "SpeedCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "SpeedCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "value")?)?,
            Rule::parse(required_attribute(node, "rule")?)?,
            node.attribute("direction")
                .map(DirectionalDimension::parse)
                .transpose()?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeSpeedCondition {
    value: NumericValue,
    rule: Rule,
    entity: String,
    directional_dimension: Option<DirectionalDimension>,
}

impl RelativeSpeedCondition {
    pub fn new(
        value: NumericValue,
        rule: Rule,
        entity: impl Into<String>,
        directional_dimension: Option<DirectionalDimension>,
    ) -> Self {
        Self {
            value,
            rule,
            entity: entity.into(),
            directional_dimension,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("value".to_owned(), self.value.python_string()),
            (
                "rule".to_owned(),
                push_wire(&mut warnings, self.rule.wire_name(version))?,
            ),
            ("entityRef".to_owned(), self.entity.clone()),
        ];
        if let Some(direction) = &self.directional_dimension {
            if version.major() == 1 && version.minor() <= 1 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "Direction was introduced in OSC 1.2",
                ));
            }
            attributes.push((
                "direction".to_owned(),
                push_wire(&mut warnings, direction.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "RelativeSpeedCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "RelativeSpeedCondition", version, |node, _| {
            Self::parse_node(node)
        })
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "value")?)?,
            Rule::parse(required_attribute(node, "rule")?)?,
            required_attribute(node, "entityRef")?,
            node.attribute("direction")
                .map(DirectionalDimension::parse)
                .transpose()?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraveledDistanceCondition {
    value: NumericValue,
}

impl TraveledDistanceCondition {
    pub fn new(value: NumericValue) -> Self {
        Self { value }
    }
    pub fn value(&self) -> &NumericValue {
        &self.value
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        wrap_entity_condition(|writer, _| {
            write_empty(
                writer,
                "TraveledDistanceCondition",
                &[("value".to_owned(), self.value.python_string())],
            )
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "TraveledDistanceCondition", version, |node, _| {
            Ok(Self::new(NumericValue::parse(required_attribute(
                node, "value",
            )?)?))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachPositionCondition {
    position: Box<Position>,
    tolerance: NumericValue,
}

impl ReachPositionCondition {
    pub fn new(position: Position, tolerance: NumericValue) -> Self {
        Self {
            position: Box::new(position),
            tolerance,
        }
    }
    pub fn position(&self) -> &Position {
        &self.position
    }
    pub fn tolerance(&self) -> &NumericValue {
        &self.tolerance
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if version.major() >= 1 && version.minor() >= 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "ReachPositionCondition is deprecrated, please use DistanceCondition instead",
            ));
        }
        wrap_entity_condition(|writer, warnings| {
            write_start(
                writer,
                "ReachPositionCondition",
                &[("tolerance".to_owned(), self.tolerance.python_string())],
            )?;
            append_position(writer, &self.position, version, warnings)?;
            write_end(writer, "ReachPositionCondition")
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "ReachPositionCondition", version, |node, version| {
            let position = Position::parse_node(find_child(node, "Position")?, version)?;
            Ok(Self::new(
                position,
                NumericValue::parse(required_attribute(node, "tolerance")?)?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceCondition {
    value: String,
    rule: Rule,
    position: Box<Position>,
    along_route: bool,
    free_space: bool,
    relative_distance_type: RelativeDistanceType,
    coordinate_system: CoordinateSystem,
    routing_algorithm: Option<RoutingAlgorithm>,
}

impl DistanceCondition {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the OpenSCENARIO condition fields"
    )]
    pub fn new(
        value: impl Into<String>,
        rule: Rule,
        position: Position,
        along_route: bool,
        free_space: bool,
        relative_distance_type: RelativeDistanceType,
        coordinate_system: CoordinateSystem,
        routing_algorithm: Option<RoutingAlgorithm>,
    ) -> Self {
        Self {
            value: value.into(),
            rule,
            position: Box::new(position),
            along_route,
            free_space,
            relative_distance_type,
            coordinate_system,
            routing_algorithm,
        }
    }
    pub fn position(&self) -> &Position {
        &self.position
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("value".to_owned(), self.value.clone()),
            ("freespace".to_owned(), bool_string(self.free_space)),
            (
                "rule".to_owned(),
                push_wire(&mut warnings, self.rule.wire_name(version))?,
            ),
        ];
        if version == OpenScenarioVersion::new(1, 0) {
            attributes.push(("alongRoute".to_owned(), bool_string(self.along_route)));
        } else {
            attributes.push((
                "relativeDistanceType".to_owned(),
                push_wire(
                    &mut warnings,
                    self.relative_distance_type.wire_name(version),
                )?,
            ));
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, self.coordinate_system.wire_name(version))?,
            ));
        }
        if let Some(routing) = &self.routing_algorithm {
            if version.major() == 1 && version.minor() <= 1 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "routing algorithm was introduced in OSC 1.2",
                ));
            }
            attributes.push((
                "routingAlgorithm".to_owned(),
                push_wire(&mut warnings, routing.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_start(writer, "DistanceCondition", &attributes)?;
            append_position(writer, &self.position, version, warnings)?;
            write_end(writer, "DistanceCondition")
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "DistanceCondition", version, |node, version| {
            let along_route = node
                .attribute("alongRoute")
                .map(|value| parse_bool(value, "alongRoute"))
                .transpose()?
                .unwrap_or(true);
            let relative_distance_type = node
                .attribute("relativeDistanceType")
                .map(RelativeDistanceType::parse)
                .transpose()?
                .unwrap_or_else(RelativeDistanceType::longitudinal);
            let coordinate_system = node
                .attribute("coordinateSystem")
                .map(CoordinateSystem::parse)
                .transpose()?
                .unwrap_or_else(CoordinateSystem::road);
            let position = Position::parse_node(find_child(node, "Position")?, version)?;
            Ok(Self::new(
                required_attribute(node, "value")?,
                Rule::parse(required_attribute(node, "rule")?)?,
                position,
                along_route,
                parse_bool(required_attribute(node, "freespace")?, "freespace")?,
                relative_distance_type,
                coordinate_system,
                node.attribute("routingAlgorithm")
                    .map(RoutingAlgorithm::parse)
                    .transpose()?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeDistanceCondition {
    value: String,
    rule: Rule,
    dist_type: RelativeDistanceType,
    entity: String,
    along_route: bool,
    free_space: bool,
    coordinate_system: CoordinateSystem,
    routing_algorithm: Option<RoutingAlgorithm>,
}

impl RelativeDistanceCondition {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the OpenSCENARIO condition fields"
    )]
    pub fn new(
        value: impl Into<String>,
        rule: Rule,
        dist_type: RelativeDistanceType,
        entity: impl Into<String>,
        along_route: bool,
        free_space: bool,
        coordinate_system: CoordinateSystem,
        routing_algorithm: Option<RoutingAlgorithm>,
    ) -> Self {
        Self {
            value: value.into(),
            rule,
            dist_type,
            entity: entity.into(),
            along_route,
            free_space,
            coordinate_system,
            routing_algorithm,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("value".to_owned(), self.value.clone()),
            ("freespace".to_owned(), bool_string(self.free_space)),
            ("entityRef".to_owned(), self.entity.clone()),
            (
                "rule".to_owned(),
                push_wire(&mut warnings, self.rule.wire_name(version))?,
            ),
            (
                "relativeDistanceType".to_owned(),
                push_wire(&mut warnings, self.dist_type.wire_name(version))?,
            ),
        ];
        if version != OpenScenarioVersion::new(1, 0) {
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, self.coordinate_system.wire_name(version))?,
            ));
        }
        if let Some(routing) = &self.routing_algorithm {
            if !(version.major() >= 1 && version.minor() >= 2) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "RoutingAlgorithm was introduced in V1.2",
                ));
            }
            attributes.push((
                "routingAlgorithm".to_owned(),
                push_wire(&mut warnings, routing.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "RelativeDistanceCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "RelativeDistanceCondition", version, |node, _| {
            let along_route = node
                .attribute("alongRoute")
                .map(|value| parse_bool(value, "alongRoute"))
                .transpose()?
                .unwrap_or(true);
            let dist_type = node
                .attribute("relativeDistanceType")
                .map(RelativeDistanceType::parse)
                .transpose()?
                .unwrap_or_else(RelativeDistanceType::longitudinal);
            let coordinate_system = node
                .attribute("coordinateSystem")
                .map(CoordinateSystem::parse)
                .transpose()?
                .unwrap_or_else(CoordinateSystem::road);
            Ok(Self::new(
                required_attribute(node, "value")?,
                Rule::parse(required_attribute(node, "rule")?)?,
                dist_type,
                required_attribute(node, "entityRef")?,
                along_route,
                parse_bool(required_attribute(node, "freespace")?, "freespace")?,
                coordinate_system,
                node.attribute("routingAlgorithm")
                    .map(RoutingAlgorithm::parse)
                    .transpose()?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeClearanceCondition {
    opposite_lanes: bool,
    distance_backward: Option<NumericValue>,
    distance_forward: Option<NumericValue>,
    free_space: bool,
    entities: Vec<String>,
    lane_ranges: Vec<(i32, i32)>,
}

impl RelativeClearanceCondition {
    pub fn new(
        opposite_lanes: bool,
        distance_backward: Option<NumericValue>,
        distance_forward: Option<NumericValue>,
        free_space: bool,
    ) -> Self {
        Self {
            opposite_lanes,
            distance_backward,
            distance_forward,
            free_space,
            entities: Vec::new(),
            lane_ranges: Vec::new(),
        }
    }
    pub fn add_entity(&mut self, entity: impl Into<String>) -> &mut Self {
        self.entities.push(entity.into());
        self
    }
    pub fn add_relative_lane_range(&mut self, from: i32, to: i32) -> &mut Self {
        self.lane_ranges.push((from, to));
        self
    }
    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("oppositeLanes".to_owned(), bool_string(self.opposite_lanes)),
            ("freeSpace".to_owned(), bool_string(self.free_space)),
        ];
        if let Some(distance) = &self.distance_backward {
            attributes.push(("distanceBackward".to_owned(), distance.python_string()));
        }
        if let Some(distance) = &self.distance_forward {
            attributes.push(("distanceForward".to_owned(), distance.python_string()));
        }
        attributes
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if version.major() == 1 && version.minor() <= 1 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "RelativeClearanceCondition was added in OSC 1.2",
            ));
        }
        wrap_entity_condition(|writer, _| {
            write_start(writer, "RelativeClearanceCondition", &self.attributes())?;
            for (from, to) in &self.lane_ranges {
                write_empty(
                    writer,
                    "RelativeLaneRange",
                    &[
                        ("from".to_owned(), from.to_string()),
                        ("to".to_owned(), to.to_string()),
                    ],
                )?;
            }
            for entity in &self.entities {
                EntityRef::new(entity.clone()).write_to(writer, "EntityRef")?;
            }
            write_end(writer, "RelativeClearanceCondition")
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "RelativeClearanceCondition", version, |node, _| {
            let free_space = match node
                .attribute("freespace")
                .or_else(|| node.attribute("freeSpace"))
            {
                Some(value) => parse_bool(value, "freeSpace")?,
                None => true,
            };
            let mut result = Self::new(
                parse_bool(required_attribute(node, "oppositeLanes")?, "oppositeLanes")?,
                node.attribute("distanceBackward")
                    .map(NumericValue::parse)
                    .transpose()?,
                node.attribute("distanceForward")
                    .map(NumericValue::parse)
                    .transpose()?,
                free_space,
            );
            for entity in node
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("EntityRef"))
            {
                result
                    .entities
                    .push(required_attribute(entity, "entityRef")?.to_owned());
            }
            for lane_range in node
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("RelativeLaneRange"))
            {
                let from = required_attribute(lane_range, "from")?
                    .parse::<i32>()
                    .map_err(|_| {
                        Error::invalid_attribute(
                            "from",
                            lane_range.attribute("from").unwrap_or(""),
                            "an integer",
                        )
                    })?;
                let to = required_attribute(lane_range, "to")?
                    .parse::<i32>()
                    .map_err(|_| {
                        Error::invalid_attribute(
                            "to",
                            lane_range.attribute("to").unwrap_or(""),
                            "an integer",
                        )
                    })?;
                result.lane_ranges.push((from, to));
            }
            Ok(result)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AngleCondition {
    angle: NumericValue,
    angle_tolerance: NumericValue,
    angle_type: AngleType,
    coordinate_system: Option<CoordinateSystem>,
}

impl AngleCondition {
    pub fn new(
        angle: NumericValue,
        angle_tolerance: NumericValue,
        angle_type: AngleType,
        coordinate_system: Option<CoordinateSystem>,
    ) -> Self {
        Self {
            angle,
            angle_tolerance,
            angle_type,
            coordinate_system,
        }
    }
    pub fn angle(&self) -> &NumericValue {
        &self.angle
    }
    pub fn set_angle(&mut self, value: NumericValue) {
        self.angle = value;
    }
    pub fn angle_tolerance(&self) -> &NumericValue {
        &self.angle_tolerance
    }
    pub fn angle_type(&self) -> &AngleType {
        &self.angle_type
    }
    pub fn set_angle_type(&mut self, value: AngleType) {
        self.angle_type = value;
    }
    pub fn coordinate_system(&self) -> Option<&CoordinateSystem> {
        self.coordinate_system.as_ref()
    }
    pub fn set_coordinate_system(&mut self, value: Option<CoordinateSystem>) {
        self.coordinate_system = value;
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("angle".to_owned(), self.angle.python_string()),
            (
                "angleTolerance".to_owned(),
                self.angle_tolerance.python_string(),
            ),
            (
                "angleType".to_owned(),
                push_wire(&mut warnings, self.angle_type.wire_name(version))?,
            ),
        ];
        if let Some(coordinate_system) = &self.coordinate_system {
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, coordinate_system.wire_name(version))?,
            ));
        }
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if version.major() == 1 && version.minor() <= 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "AngleCondition was added in OSC 1.3",
            ));
        }
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "AngleCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "AngleCondition", version, |node, _| {
            Ok(Self::new(
                NumericValue::parse(required_attribute(node, "angle")?)?,
                NumericValue::parse(required_attribute(node, "angleTolerance")?)?,
                AngleType::parse(required_attribute(node, "angleType")?)?,
                node.attribute("coordinateSystem")
                    .map(CoordinateSystem::parse)
                    .transpose()?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeAngleCondition {
    angle: NumericValue,
    angle_tolerance: NumericValue,
    angle_type: AngleType,
    entity_ref: String,
    coordinate_system: Option<CoordinateSystem>,
}

impl RelativeAngleCondition {
    pub fn new(
        angle: NumericValue,
        angle_tolerance: NumericValue,
        angle_type: AngleType,
        entity_ref: impl Into<String>,
        coordinate_system: Option<CoordinateSystem>,
    ) -> Self {
        Self {
            angle,
            angle_tolerance,
            angle_type,
            entity_ref: entity_ref.into(),
            coordinate_system,
        }
    }
    pub fn angle(&self) -> &NumericValue {
        &self.angle
    }
    pub fn set_angle(&mut self, value: NumericValue) {
        self.angle = value;
    }
    pub fn angle_tolerance(&self) -> &NumericValue {
        &self.angle_tolerance
    }
    pub fn angle_type(&self) -> &AngleType {
        &self.angle_type
    }
    pub fn set_angle_type(&mut self, value: AngleType) {
        self.angle_type = value;
    }
    pub fn coordinate_system(&self) -> Option<&CoordinateSystem> {
        self.coordinate_system.as_ref()
    }
    pub fn set_coordinate_system(&mut self, value: Option<CoordinateSystem>) {
        self.coordinate_system = value;
    }
    pub fn entity_ref(&self) -> &str {
        &self.entity_ref
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let mut attributes = vec![
            ("angle".to_owned(), self.angle.python_string()),
            (
                "angleTolerance".to_owned(),
                self.angle_tolerance.python_string(),
            ),
            (
                "angleType".to_owned(),
                push_wire(&mut warnings, self.angle_type.wire_name(version))?,
            ),
        ];
        if let Some(coordinate_system) = &self.coordinate_system {
            attributes.push((
                "coordinateSystem".to_owned(),
                push_wire(&mut warnings, coordinate_system.wire_name(version))?,
            ));
        }
        attributes.push(("entityRef".to_owned(), self.entity_ref.clone()));
        Ok((attributes, warnings))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if version.major() == 1 && version.minor() <= 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "RelativeAngleCondition was added in OSC 1.3",
            ));
        }
        let (attributes, attribute_warnings) = self.attributes(version)?;
        wrap_entity_condition(|writer, warnings| {
            warnings.extend(attribute_warnings);
            write_empty(writer, "RelativeAngleCondition", &attributes)
        })
    }
    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        parse_entity_xml(xml, "RelativeAngleCondition", version, |node, _| {
            Ok(Self::new(
                NumericValue::parse(required_attribute(node, "angle")?)?,
                NumericValue::parse(required_attribute(node, "angleTolerance")?)?,
                AngleType::parse(required_attribute(node, "angleType")?)?,
                required_attribute(node, "entityRef")?,
                node.attribute("coordinateSystem")
                    .map(CoordinateSystem::parse)
                    .transpose()?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterCondition {
    parameter: String,
    value: String,
    rule: Rule,
}

impl ParameterCondition {
    pub fn new(parameter: impl Into<String>, value: impl Into<String>, rule: Rule) -> Self {
        Self {
            parameter: parameter.into(),
            value: value.into(),
            rule,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        Ok((
            vec![
                ("parameterRef".to_owned(), self.parameter.clone()),
                ("value".to_owned(), self.value.clone()),
                (
                    "rule".to_owned(),
                    push_wire(&mut warnings, self.rule.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "ParameterCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "ParameterCondition", Self::parse_node)
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "parameterRef")?,
            required_attribute(node, "value")?,
            Rule::parse(required_attribute(node, "rule")?)?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableCondition {
    variable: String,
    value: String,
    rule: Rule,
}

impl VariableCondition {
    pub fn new(variable: impl Into<String>, value: impl Into<String>, rule: Rule) -> Self {
        Self {
            variable: variable.into(),
            value: value.into(),
            rule,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        Ok((
            vec![
                ("variableRef".to_owned(), self.variable.clone()),
                ("value".to_owned(), self.value.clone()),
                (
                    "rule".to_owned(),
                    push_wire(&mut warnings, self.rule.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if version.major() == 1 && version.minor() <= 1 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "VariableCondition was added in OSC 1.2",
            ));
        }
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "VariableCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "VariableCondition", Self::parse_node)
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "variableRef")?,
            required_attribute(node, "value")?,
            Rule::parse(required_attribute(node, "rule")?)?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeOfDayCondition {
    rule: Rule,
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    minute: i32,
    second: i32,
}

impl TimeOfDayCondition {
    pub fn new(
        rule: Rule,
        year: i32,
        month: i32,
        day: i32,
        hour: i32,
        minute: i32,
        second: i32,
    ) -> Self {
        Self {
            rule,
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        let date_time = format!(
            "{}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        );
        Ok((
            vec![
                ("dateTime".to_owned(), date_time),
                (
                    "rule".to_owned(),
                    push_wire(&mut warnings, self.rule.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "TimeOfDayCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "TimeOfDayCondition", Self::parse_node)
    }
    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let date_time = required_attribute(node, "dateTime")?;
        let value = |start: usize, end: usize| -> Result<i32, Error> {
            date_time
                .get(start..end)
                .ok_or_else(|| Error::invalid_attribute("dateTime", date_time, "an ISO date-time"))?
                .parse::<i32>()
                .map_err(|_| Error::invalid_attribute("dateTime", date_time, "an ISO date-time"))
        };
        Ok(Self::new(
            Rule::parse(required_attribute(node, "rule")?)?,
            value(0, 4)?,
            value(5, 7)?,
            value(8, 10)?,
            value(11, 13)?,
            value(14, 16)?,
            value(17, 19)?,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationTimeCondition {
    value: NumericValue,
    rule: Rule,
}

impl SimulationTimeCondition {
    pub fn new(value: NumericValue, rule: Rule) -> Self {
        Self { value, rule }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        Ok((
            vec![
                ("value".to_owned(), self.value.python_string()),
                (
                    "rule".to_owned(),
                    push_wire(&mut warnings, self.rule.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "SimulationTimeCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "SimulationTimeCondition", |node| {
            Ok(Self::new(
                NumericValue::parse(required_attribute(node, "value")?)?,
                Rule::parse(required_attribute(node, "rule")?)?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoryboardElementStateCondition {
    element: StoryboardElementType,
    reference: String,
    state: StoryboardElementState,
}

impl StoryboardElementStateCondition {
    pub fn new(
        element: StoryboardElementType,
        reference: impl Into<String>,
        state: StoryboardElementState,
    ) -> Self {
        Self {
            element,
            reference: reference.into(),
            state,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        Ok((
            vec![
                (
                    "storyboardElementType".to_owned(),
                    push_wire(&mut warnings, self.element.wire_name(version))?,
                ),
                ("storyboardElementRef".to_owned(), self.reference.clone()),
                (
                    "state".to_owned(),
                    push_wire(&mut warnings, self.state.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "StoryboardElementStateCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "StoryboardElementStateCondition", |node| {
            Ok(Self::new(
                StoryboardElementType::parse(required_attribute(node, "storyboardElementType")?)?,
                required_attribute(node, "storyboardElementRef")?,
                StoryboardElementState::parse(required_attribute(node, "state")?)?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDefinedValueCondition {
    name: String,
    value: String,
    rule: Rule,
}

impl UserDefinedValueCondition {
    pub fn new(name: impl Into<String>, value: impl Into<String>, rule: Rule) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            rule,
        }
    }
    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let mut warnings = Vec::new();
        Ok((
            vec![
                ("name".to_owned(), self.name.clone()),
                ("value".to_owned(), self.value.clone()),
                (
                    "rule".to_owned(),
                    push_wire(&mut warnings, self.rule.wire_name(version))?,
                ),
            ],
            warnings,
        ))
    }
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (attributes, warnings) = self.attributes(version)?;
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "UserDefinedValueCondition", &attributes)?;
        finish(writer, warnings)
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "UserDefinedValueCondition", |node| {
            Ok(Self::new(
                required_attribute(node, "name")?,
                required_attribute(node, "value")?,
                Rule::parse(required_attribute(node, "rule")?)?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalCondition {
    name: String,
    state: String,
}

impl TrafficSignalCondition {
    pub fn new(name: impl Into<String>, state: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            state: state.into(),
        }
    }
    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("name".to_owned(), self.name.clone()),
            ("state".to_owned(), self.state.clone()),
        ]
    }
    pub fn to_xml(&self, _version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "TrafficSignalCondition", &self.attributes())?;
        finish(writer, Vec::new()).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "TrafficSignalCondition", &self.attributes())?;
        finish(writer, Vec::new())
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "TrafficSignalCondition", |node| {
            Ok(Self::new(
                required_attribute(node, "name")?,
                required_attribute(node, "state")?,
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrafficSignalControllerCondition {
    trafficsignalref: String,
    phase: String,
}

impl TrafficSignalControllerCondition {
    pub fn new(traffic_signal_ref: impl Into<String>, phase: impl Into<String>) -> Self {
        Self {
            trafficsignalref: traffic_signal_ref.into(),
            phase: phase.into(),
        }
    }
    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "trafficSignalControllerRef".to_owned(),
                self.trafficsignalref.clone(),
            ),
            ("phase".to_owned(), self.phase.clone()),
        ]
    }
    pub fn to_xml(&self, _version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(
            &mut writer,
            "TrafficSignalControllerCondition",
            &self.attributes(),
        )?;
        finish(writer, Vec::new()).map(|(xml, _)| xml)
    }
    pub fn to_xml_with_warnings(
        &self,
        _version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(
            &mut writer,
            "TrafficSignalControllerCondition",
            &self.attributes(),
        )?;
        finish(writer, Vec::new())
    }
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        parse_value_xml(xml, "TrafficSignalControllerCondition", |node| {
            Ok(Self::new(
                required_attribute(node, "trafficSignalControllerRef")?,
                required_attribute(node, "phase")?,
            ))
        })
    }
}
