mod conditions;
mod xml;

pub use conditions::{
    AccelerationCondition, AngleCondition, CollisionCondition, CollisionTarget, DistanceCondition,
    EndOfRoadCondition, EntityCondition, OffroadCondition, ParameterCondition,
    ReachPositionCondition, RelativeAngleCondition, RelativeClearanceCondition,
    RelativeDistanceCondition, RelativeSpeedCondition, SimulationTimeCondition, SpeedCondition,
    StandStillCondition, StoryboardElementStateCondition, TimeHeadwayCondition, TimeOfDayCondition,
    TimeToCollisionCondition, TimeToCollisionTarget, TrafficSignalCondition,
    TrafficSignalControllerCondition, TraveledDistanceCondition, UserDefinedValueCondition,
    ValueCondition, VariableCondition,
};

use quick_xml::Writer;

use crate::error::Error;

use super::diagnostics::Warning;
use super::entity_ref::EntityRef;
use super::enums::{ConditionEdge, TriggeringEntitiesRule};
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;
use xml::{
    append_rendered, element_root, find_child, find_condition, finish, write_end, write_start,
};

type AttributeResult = Result<(Vec<(String, String)>, Vec<Warning>), Error>;

/// Start or stop trigger wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggeringPoint {
    Start,
    Stop,
}

impl TriggeringPoint {
    pub fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "start" | "StartTrigger" => Ok(Self::Start),
            "stop" | "StopTrigger" => Ok(Self::Stop),
            _ => Err(Error::validation(
                "not a valid triggering point, valid start or stop",
            )),
        }
    }

    pub fn element_name(self) -> &'static str {
        match self {
            Self::Start => "StartTrigger",
            Self::Stop => "StopTrigger",
        }
    }
}

/// Selects whether any or all triggering entities must satisfy the condition.
#[derive(Debug, Clone)]
pub struct TriggeringEntities {
    rule: TriggeringEntitiesRule,
    entities: Vec<EntityRef>,
}

impl TriggeringEntities {
    pub fn new(rule: TriggeringEntitiesRule) -> Self {
        Self {
            rule,
            entities: Vec::new(),
        }
    }

    pub fn add_entity(&mut self, entity: impl Into<String>) -> &mut Self {
        self.entities.push(EntityRef::new(entity));
        self
    }

    pub fn entities(&self) -> &[EntityRef] {
        &self.entities
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let (value, warnings) = self.rule.wire_name(version)?;
        Ok((
            vec![("triggeringEntitiesRule".to_owned(), value.to_owned())],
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
        if self.entities.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No TriggereingEntities has been added",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "TriggeringEntities", &attributes)?;
        for entity in &self.entities {
            entity.write_to(&mut writer, "EntityRef")?;
        }
        write_end(&mut writer, "TriggeringEntities")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = element_root(xml)?;
        Self::parse_node(find_condition(
            document.root_element(),
            "TriggeringEntities",
        )?)
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut result = Self::new(TriggeringEntitiesRule::parse(required_attribute(
            node,
            "triggeringEntitiesRule",
        )?)?);
        for entity in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("EntityRef"))
        {
            result.add_entity(required_attribute(entity, "entityRef")?);
        }
        Ok(result)
    }
}

impl PartialEq for TriggeringEntities {
    fn eq(&self, other: &Self) -> bool {
        self.rule == other.rule && self.entities == other.entities
    }
}
impl Eq for TriggeringEntities {}

/// Trigger condition anchored to one or more entities.
#[derive(Debug, Clone)]
pub struct EntityTrigger {
    name: String,
    delay: NumericValue,
    condition_edge: ConditionEdge,
    condition: EntityCondition,
    triggering_entities: TriggeringEntities,
    triggering_point: TriggeringPoint,
}

impl EntityTrigger {
    pub fn new(
        name: impl Into<String>,
        delay: NumericValue,
        condition_edge: ConditionEdge,
        condition: EntityCondition,
        triggering_entities: TriggeringEntities,
        triggering_point: TriggeringPoint,
    ) -> Self {
        Self {
            name: name.into(),
            delay,
            condition_edge,
            condition,
            triggering_entities,
            triggering_point,
        }
    }

    pub fn with_entity(
        name: impl Into<String>,
        delay: NumericValue,
        condition_edge: ConditionEdge,
        condition: EntityCondition,
        rule: TriggeringEntitiesRule,
        entity: impl Into<String>,
        triggering_point: TriggeringPoint,
    ) -> Self {
        let mut entities = TriggeringEntities::new(rule);
        entities.add_entity(entity);
        Self::new(
            name,
            delay,
            condition_edge,
            condition,
            entities,
            triggering_point,
        )
    }

    pub fn add_triggering_entity(&mut self, entity: impl Into<String>) -> &mut Self {
        self.triggering_entities.add_entity(entity);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn delay(&self) -> &NumericValue {
        &self.delay
    }
    pub fn condition_edge(&self) -> &ConditionEdge {
        &self.condition_edge
    }
    pub fn condition(&self) -> &EntityCondition {
        &self.condition
    }
    pub fn triggering_entities(&self) -> &TriggeringEntities {
        &self.triggering_entities
    }
    pub fn triggering_point(&self) -> TriggeringPoint {
        self.triggering_point
    }

    fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let (edge, warnings) = self.condition_edge.wire_name(version)?;
        Ok((
            vec![
                ("name".to_owned(), self.name.clone()),
                ("delay".to_owned(), self.delay.python_string()),
                ("conditionEdge".to_owned(), edge.to_owned()),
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
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(&mut writer, self.triggering_point.element_name(), &[])?;
        write_start(&mut writer, "ConditionGroup", &[])?;
        self.write_condition_node(&mut writer, version, &mut warnings)?;
        write_end(&mut writer, "ConditionGroup")?;
        write_end(&mut writer, self.triggering_point.element_name())?;
        finish(writer, warnings)
    }

    pub fn to_condition_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_condition_xml_with_warnings(version)
            .map(|(xml, _)| xml)
    }

    pub fn to_condition_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_condition_node(&mut writer, version, &mut warnings)?;
        finish(writer, warnings)
    }

    fn write_condition_node(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let (attributes, mut attribute_warnings) = self.attributes(version)?;
        warnings.append(&mut attribute_warnings);
        write_start(writer, "Condition", &attributes)?;
        write_start(writer, "ByEntityCondition", &[])?;
        let (triggering_xml, mut triggering_warnings) =
            self.triggering_entities.to_xml_with_warnings(version)?;
        warnings.append(&mut triggering_warnings);
        append_rendered(writer, &triggering_xml)?;
        let (condition_xml, mut condition_warnings) =
            self.condition.to_xml_with_warnings(version)?;
        warnings.append(&mut condition_warnings);
        append_rendered(writer, &condition_xml)?;
        write_end(writer, "ByEntityCondition")?;
        write_end(writer, "Condition")
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        let root = document.root_element();
        let condition = if root.has_tag_name("Condition") {
            root
        } else {
            let group = find_condition(root, "ConditionGroup")?;
            find_child(group, "Condition")?
        };
        Self::parse_node(condition, version)
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let body = find_child(node, "ByEntityCondition")?;
        let triggering_entities =
            TriggeringEntities::parse_node(find_child(body, "TriggeringEntities")?)?;
        let condition_node = find_child(body, "EntityCondition")?;
        let condition = EntityCondition::parse_node(condition_node, version)?;
        Ok(Self::new(
            required_attribute(node, "name")?,
            NumericValue::parse(required_attribute(node, "delay")?)?,
            ConditionEdge::parse(required_attribute(node, "conditionEdge")?)?,
            condition,
            triggering_entities,
            TriggeringPoint::Start,
        ))
    }
}

impl PartialEq for EntityTrigger {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.delay.python_string() == other.delay.python_string()
            && self.condition_edge == other.condition_edge
            && self.condition == other.condition
            && self.triggering_entities == other.triggering_entities
            && self.triggering_point == other.triggering_point
    }
}
impl Eq for EntityTrigger {}

/// Trigger condition driven by a value condition.
#[derive(Debug, Clone)]
pub struct ValueTrigger {
    name: String,
    delay: NumericValue,
    condition_edge: ConditionEdge,
    condition: ValueCondition,
    triggering_point: TriggeringPoint,
}

impl ValueTrigger {
    pub fn new(
        name: impl Into<String>,
        delay: NumericValue,
        condition_edge: ConditionEdge,
        condition: ValueCondition,
        triggering_point: TriggeringPoint,
    ) -> Self {
        Self {
            name: name.into(),
            delay,
            condition_edge,
            condition,
            triggering_point,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn delay(&self) -> &NumericValue {
        &self.delay
    }
    pub fn condition_edge(&self) -> &ConditionEdge {
        &self.condition_edge
    }
    pub fn condition(&self) -> &ValueCondition {
        &self.condition
    }
    pub fn triggering_point(&self) -> TriggeringPoint {
        self.triggering_point
    }

    fn attributes(&self, version: OpenScenarioVersion) -> AttributeResult {
        let (edge, warnings) = self.condition_edge.wire_name(version)?;
        Ok((
            vec![
                ("name".to_owned(), self.name.clone()),
                ("delay".to_owned(), self.delay.python_string()),
                ("conditionEdge".to_owned(), edge.to_owned()),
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
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(&mut writer, self.triggering_point.element_name(), &[])?;
        write_start(&mut writer, "ConditionGroup", &[])?;
        self.write_condition_node(&mut writer, version, &mut warnings)?;
        write_end(&mut writer, "ConditionGroup")?;
        write_end(&mut writer, self.triggering_point.element_name())?;
        finish(writer, warnings)
    }

    pub fn to_condition_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_condition_xml_with_warnings(version)
            .map(|(xml, _)| xml)
    }

    pub fn to_condition_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_condition_node(&mut writer, version, &mut warnings)?;
        finish(writer, warnings)
    }

    fn write_condition_node(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let (attributes, mut attribute_warnings) = self.attributes(version)?;
        warnings.append(&mut attribute_warnings);
        write_start(writer, "Condition", &attributes)?;
        write_start(writer, "ByValueCondition", &[])?;
        let (condition_xml, mut condition_warnings) =
            self.condition.to_xml_with_warnings(version)?;
        warnings.append(&mut condition_warnings);
        append_rendered(writer, &condition_xml)?;
        write_end(writer, "ByValueCondition")?;
        write_end(writer, "Condition")
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        let root = document.root_element();
        let condition = if root.has_tag_name("Condition") {
            root
        } else {
            let group = find_condition(root, "ConditionGroup")?;
            find_child(group, "Condition")?
        };
        Self::parse_node(condition, version)
    }

    fn parse_node(
        condition: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let body = find_child(condition, "ByValueCondition")?;
        let value_node = body
            .children()
            .find(roxmltree::Node::is_element)
            .ok_or_else(|| Error::missing_field("ByValueCondition", "ByValueCondition"))?;
        Ok(Self::new(
            required_attribute(condition, "name")?,
            NumericValue::parse(required_attribute(condition, "delay")?)?,
            ConditionEdge::parse(required_attribute(condition, "conditionEdge")?)?,
            ValueCondition::parse_node(value_node, version)?,
            TriggeringPoint::Start,
        ))
    }
}

impl PartialEq for ValueTrigger {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.delay.python_string() == other.delay.python_string()
            && self.condition_edge == other.condition_edge
            && self.condition == other.condition
            && self.triggering_point == other.triggering_point
    }
}
impl Eq for ValueTrigger {}

/// One condition in a condition group.
#[expect(
    clippy::large_enum_variant,
    reason = "schema variants stay inline to preserve the public model API"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerCondition {
    Entity(EntityTrigger),
    Value(ValueTrigger),
}

impl TriggerCondition {
    fn set_triggering_point(&mut self, point: TriggeringPoint) {
        match self {
            Self::Entity(trigger) => trigger.triggering_point = point,
            Self::Value(trigger) => trigger.triggering_point = point,
        }
    }

    fn write_condition_node(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::Entity(trigger) => trigger.write_condition_node(writer, version, warnings),
            Self::Value(trigger) => trigger.write_condition_node(writer, version, warnings),
        }
    }
}

impl From<EntityTrigger> for TriggerCondition {
    fn from(value: EntityTrigger) -> Self {
        Self::Entity(value)
    }
}

impl From<ValueTrigger> for TriggerCondition {
    fn from(value: ValueTrigger) -> Self {
        Self::Value(value)
    }
}

/// Condition group whose conditions are combined with AND logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionGroup {
    triggering_point: TriggeringPoint,
    conditions: Vec<TriggerCondition>,
}

impl ConditionGroup {
    pub fn new(triggering_point: TriggeringPoint) -> Self {
        Self {
            triggering_point,
            conditions: Vec::new(),
        }
    }

    pub fn add_condition(&mut self, mut condition: TriggerCondition) -> &mut Self {
        condition.set_triggering_point(self.triggering_point);
        self.conditions.push(condition);
        self
    }

    pub fn conditions(&self) -> &[TriggerCondition] {
        &self.conditions
    }

    pub fn triggering_point(&self) -> TriggeringPoint {
        self.triggering_point
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_group_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_group_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_group_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_group_node(&mut writer, version, &mut warnings)?;
        finish(writer, warnings)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.conditions.is_empty() {
            return Err(Error::validation(
                "No conditions were added to the ConditionGroup",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(&mut writer, self.triggering_point.element_name(), &[])?;
        self.write_group_node(&mut writer, version, &mut warnings)?;
        write_end(&mut writer, self.triggering_point.element_name())?;
        finish(writer, warnings)
    }

    fn write_group_node(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if self.conditions.is_empty() {
            return Err(Error::validation(
                "No conditions were added to the ConditionGroup",
            ));
        }
        write_start(writer, "ConditionGroup", &[])?;
        for condition in &self.conditions {
            condition.write_condition_node(writer, version, warnings)?;
        }
        write_end(writer, "ConditionGroup")
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        let root = document.root_element();
        let (group_node, point) = if root.has_tag_name("ConditionGroup") {
            (root, TriggeringPoint::Start)
        } else {
            (
                find_condition(root, "ConditionGroup")?,
                TriggeringPoint::parse(root.tag_name().name())?,
            )
        };
        Self::parse_node(group_node, point, version)
    }

    fn parse_node(
        group_node: roxmltree::Node<'_, '_>,
        point: TriggeringPoint,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut group = Self::new(point);
        for condition in group_node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Condition"))
        {
            if condition
                .children()
                .any(|child| child.is_element() && child.has_tag_name("ByEntityCondition"))
            {
                let mut trigger = EntityTrigger::parse_node(condition, version)?;
                trigger.triggering_point = point;
                group.conditions.push(TriggerCondition::Entity(trigger));
            } else if condition
                .children()
                .any(|child| child.is_element() && child.has_tag_name("ByValueCondition"))
            {
                let mut trigger = ValueTrigger::parse_node(condition, version)?;
                trigger.triggering_point = point;
                group.conditions.push(TriggerCondition::Value(trigger));
            } else {
                return Err(Error::named_exception(
                    "NotAValidElement",
                    "element is not a valid condition",
                ));
            }
        }
        Ok(group)
    }
}

/// Trigger container whose condition groups are combined with OR logic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    triggering_point: TriggeringPoint,
    condition_groups: Vec<ConditionGroup>,
}

impl Trigger {
    pub fn new(triggering_point: TriggeringPoint) -> Self {
        Self {
            triggering_point,
            condition_groups: Vec::new(),
        }
    }

    pub fn add_conditiongroup(&mut self, mut group: ConditionGroup) -> &mut Self {
        group.triggering_point = self.triggering_point;
        for condition in &mut group.conditions {
            condition.set_triggering_point(self.triggering_point);
        }
        self.condition_groups.push(group);
        self
    }

    pub fn condition_groups(&self) -> &[ConditionGroup] {
        &self.condition_groups
    }

    pub fn triggering_point(&self) -> TriggeringPoint {
        self.triggering_point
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
        write_start(&mut writer, self.triggering_point.element_name(), &[])?;
        for group in &self.condition_groups {
            group.write_group_node(&mut writer, version, &mut warnings)?;
        }
        write_end(&mut writer, self.triggering_point.element_name())?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = element_root(xml)?;
        let root = document.root_element();
        let point = TriggeringPoint::parse(root.tag_name().name())?;
        let mut trigger = Self::new(point);
        for group in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ConditionGroup"))
        {
            trigger
                .condition_groups
                .push(ConditionGroup::parse_node(group, point, version)?);
        }
        Ok(trigger)
    }
}

/// Deprecated empty trigger compatibility wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyTrigger {
    trigger: Trigger,
}

impl EmptyTrigger {
    pub fn new(triggering_point: TriggeringPoint) -> Self {
        Self {
            trigger: Trigger::new(triggering_point),
        }
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let (xml, mut warnings) = self.trigger.to_xml_with_warnings(version)?;
        warnings.push(Warning::deprecated(
            "The EmptyTrigger class will be deprecated soon, please use Trigger instead",
        ));
        Ok((xml, warnings))
    }
}
