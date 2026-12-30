use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event as XmlEvent};

use crate::error::Error;

use super::actions::{Action, ActionBody, GlobalAction, PrivateAction, UserDefinedAction};
use super::catalog_reference::CatalogReference;
use super::diagnostics::Warning;
use super::entity_ref::EntityRef;
use super::enums::{ConditionEdge, Rule};
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter_declarations::ParameterDeclarations;
use super::triggers::{
    ConditionGroup, SimulationTimeCondition, Trigger, TriggerCondition, TriggeringPoint,
    ValueCondition, ValueTrigger,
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

fn bool_string(value: bool) -> String {
    if value { "true" } else { "false" }.to_owned()
}

fn parse_bool(value: &str, name: &str) -> Result<bool, Error> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(Error::invalid_attribute(name, value, "a boolean")),
    }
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

/// Actor list used by maneuver groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actors {
    select_triggering_entities: bool,
    actors: Vec<EntityRef>,
}

impl Actors {
    pub fn new(select_triggering_entities: bool) -> Self {
        Self {
            select_triggering_entities,
            actors: Vec::new(),
        }
    }

    pub fn add_actor(&mut self, entity: impl Into<String>) -> &mut Self {
        self.actors.push(EntityRef::new(entity));
        self
    }

    pub fn actors(&self) -> &[EntityRef] {
        &self.actors
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![(
            "selectTriggeringEntities".to_owned(),
            bool_string(self.select_triggering_entities),
        )]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "Actors", &self.attributes())?;
        for actor in &self.actors {
            actor.write_to(&mut writer, "EntityRef")?;
        }
        write_end(&mut writer, "Actors")?;
        finish(writer, Vec::new()).map(|(xml, _)| xml)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut actors = Self::new(parse_bool(
            required_attribute(node, "selectTriggeringEntities")?,
            "selectTriggeringEntities",
        )?);
        for child in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("EntityRef"))
        {
            actors.add_actor(required_attribute(child, "entityRef")?);
        }
        Ok(actors)
    }
}

/// Named storyboard event.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    name: String,
    priority: super::enums::Priority,
    max_execution: Option<i64>,
    actions: Vec<Action>,
    trigger: Option<Trigger>,
}

impl Event {
    pub fn new(
        name: impl Into<String>,
        priority: super::enums::Priority,
        max_execution: Option<i64>,
    ) -> Self {
        Self {
            name: name.into(),
            priority,
            max_execution,
            actions: Vec::new(),
            trigger: None,
        }
    }

    pub fn add_action(
        &mut self,
        name: impl Into<String>,
        action: impl Into<ActionBody>,
    ) -> &mut Self {
        self.actions.push(Action::new(name, action));
        self
    }

    pub fn add_trigger(&mut self, trigger: Trigger) -> &mut Self {
        self.trigger = Some(trigger);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn priority(&self) -> &super::enums::Priority {
        &self.priority
    }
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }
    pub fn trigger(&self) -> Option<&Trigger> {
        self.trigger.as_ref()
    }
    pub fn max_execution(&self) -> Option<i64> {
        self.max_execution
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.actions.is_empty() {
            return Err(Error::validation("no action(s) set"));
        }
        if version == OpenScenarioVersion::new(1, 0) && self.trigger.is_none() {
            return Err(Error::validation("no trigger set"));
        }
        let mut warnings = Vec::new();
        let (priority, priority_warnings) = self.priority.wire_name(version)?;
        warnings.extend(priority_warnings);
        let mut attributes = vec![
            ("name".to_owned(), self.name.clone()),
            ("priority".to_owned(), priority.to_owned()),
        ];
        if let Some(max_execution) = self.max_execution {
            attributes.push((
                "maximumExecutionCount".to_owned(),
                max_execution.to_string(),
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "Event", &attributes)?;
        for action in &self.actions {
            let (xml, mut action_warnings) = action.to_xml_with_warnings(version)?;
            warnings.append(&mut action_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        if let Some(trigger) = &self.trigger {
            let (xml, mut trigger_warnings) = trigger.to_xml_with_warnings(version)?;
            warnings.append(&mut trigger_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        write_end(&mut writer, "Event")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let max_execution = node
            .attribute("maximumExecutionCount")
            .map(|value| {
                value.parse::<i64>().map_err(|_| {
                    Error::invalid_attribute("maximumExecutionCount", value, "an integer")
                })
            })
            .transpose()?;
        let mut event = Self::new(
            required_attribute(node, "name")?,
            super::enums::Priority::parse(required_attribute(node, "priority")?)?,
            max_execution,
        );
        for action in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Action"))
        {
            event
                .actions
                .push(Action::parse_xml(&render_node(action)?, version)?);
        }
        if let Some(trigger) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("StartTrigger"))
        {
            event.trigger = Some(Trigger::parse_xml(&render_node(trigger)?, version)?);
        }
        Ok(event)
    }
}

/// Initial actions executed before the storyboard begins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Init {
    private_actions: Vec<(String, Vec<PrivateAction>)>,
    global_actions: Vec<GlobalAction>,
    user_defined_actions: Vec<UserDefinedAction>,
}

impl Init {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_init_action(
        &mut self,
        entity: impl Into<String>,
        action: PrivateAction,
    ) -> &mut Self {
        let entity = entity.into();
        if let Some((_, actions)) = self
            .private_actions
            .iter_mut()
            .find(|(name, _)| *name == entity)
        {
            actions.push(action);
        } else {
            self.private_actions.push((entity, vec![action]));
        }
        self
    }

    pub fn add_global_action(&mut self, action: GlobalAction) -> &mut Self {
        self.global_actions.push(action);
        self
    }

    pub fn add_user_defined_action(&mut self, action: UserDefinedAction) -> &mut Self {
        self.user_defined_actions.push(action);
        self
    }

    pub fn private_actions(&self) -> &[(String, Vec<PrivateAction>)] {
        &self.private_actions
    }
    pub fn global_actions(&self) -> &[GlobalAction] {
        &self.global_actions
    }
    pub fn user_defined_actions(&self) -> &[UserDefinedAction] {
        &self.user_defined_actions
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
        write_start(&mut writer, "Init", &[])?;
        write_start(&mut writer, "Actions", &[])?;
        for action in &self.global_actions {
            let (xml, mut action_warnings) = action.to_xml_with_warnings(version)?;
            warnings.append(&mut action_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        for action in &self.user_defined_actions {
            let (xml, mut action_warnings) = action.to_xml_with_warnings(version)?;
            warnings.append(&mut action_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        for (entity, actions) in &self.private_actions {
            write_start(
                &mut writer,
                "Private",
                &[("entityRef".to_owned(), entity.clone())],
            )?;
            for action in actions {
                let (xml, mut action_warnings) = action.to_xml_with_warnings(version)?;
                warnings.append(&mut action_warnings);
                append_rendered(&mut writer, &xml)?;
            }
            write_end(&mut writer, "Private")?;
        }
        write_end(&mut writer, "Actions")?;
        write_end(&mut writer, "Init")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let actions = find_child(root, "Actions")?;
        let mut init = Self::new();
        for child in actions.children().filter(roxmltree::Node::is_element) {
            match child.tag_name().name() {
                "GlobalAction" => init
                    .global_actions
                    .push(GlobalAction::parse_xml(&render_node(child)?, version)?),
                "UserDefinedAction" => init
                    .user_defined_actions
                    .push(UserDefinedAction::parse_xml(&render_node(child)?, version)?),
                "Private" => {
                    let entity = required_attribute(child, "entityRef")?.to_owned();
                    for private in child.children().filter(|action| {
                        action.is_element() && action.has_tag_name("PrivateAction")
                    }) {
                        init.add_init_action(
                            entity.clone(),
                            PrivateAction::parse_xml(&render_node(private)?, version)?,
                        );
                    }
                }
                _ => {}
            }
        }
        Ok(init)
    }
}

/// Storyboard maneuver containing events.
#[derive(Debug, Clone, PartialEq)]
pub struct Maneuver {
    name: String,
    parameters: ParameterDeclarations,
    events: Vec<Event>,
}

impl Maneuver {
    pub fn new(name: impl Into<String>, parameters: ParameterDeclarations) -> Self {
        Self {
            name: name.into(),
            parameters,
            events: Vec::new(),
        }
    }

    pub fn add_event(&mut self, event: Event) -> &mut Self {
        self.events.push(event);
        self
    }

    pub fn add_parameter(&mut self, parameter: super::Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.events.is_empty() {
            return Err(Error::validation("no events added to the maneuver"));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(
            &mut writer,
            "Maneuver",
            &[("name".to_owned(), self.name.clone())],
        )?;
        if let Some(parameters) = self.parameters.to_xml(version)? {
            let (xml, mut parameter_warnings) = parameters.into_parts();
            warnings.append(&mut parameter_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        for event in &self.events {
            let (xml, mut event_warnings) = event.to_xml_with_warnings(version)?;
            warnings.append(&mut event_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        write_end(&mut writer, "Maneuver")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let parameters = if let Some(node) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
        {
            ParameterDeclarations::parse_xml(&render_node(node)?)?
        } else {
            ParameterDeclarations::new()
        };
        let mut maneuver = Self::new(required_attribute(root, "name")?, parameters);
        for event in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Event"))
        {
            maneuver
                .events
                .push(Event::parse_xml(&render_node(event)?, version)?);
        }
        Ok(maneuver)
    }
}

/// Maneuver or catalog reference in a maneuver group.
#[derive(Debug, Clone, PartialEq)]
pub enum ManeuverReference {
    Maneuver(Box<Maneuver>),
    CatalogReference(CatalogReference),
}

/// Group of maneuvers executed by selected actors.
#[derive(Debug, Clone, PartialEq)]
pub struct ManeuverGroup {
    name: String,
    max_execution: i64,
    actors: Actors,
    maneuvers: Vec<ManeuverReference>,
}

impl ManeuverGroup {
    pub fn new(
        name: impl Into<String>,
        max_execution: i64,
        select_triggering_entities: bool,
    ) -> Self {
        Self {
            name: name.into(),
            max_execution,
            actors: Actors::new(select_triggering_entities),
            maneuvers: Vec::new(),
        }
    }

    pub fn add_actor(&mut self, actor: impl Into<String>) -> &mut Self {
        self.actors.add_actor(actor);
        self
    }

    pub fn add_maneuver(&mut self, maneuver: Maneuver) -> &mut Self {
        self.maneuvers
            .push(ManeuverReference::Maneuver(Box::new(maneuver)));
        self
    }

    pub fn add_catalog_reference(&mut self, reference: CatalogReference) -> &mut Self {
        self.maneuvers
            .push(ManeuverReference::CatalogReference(reference));
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn actors(&self) -> &Actors {
        &self.actors
    }
    pub fn maneuvers(&self) -> &[ManeuverReference] {
        &self.maneuvers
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
        write_start(
            &mut writer,
            "ManeuverGroup",
            &[
                ("name".to_owned(), self.name.clone()),
                (
                    "maximumExecutionCount".to_owned(),
                    self.max_execution.to_string(),
                ),
            ],
        )?;
        append_rendered(&mut writer, &self.actors.to_xml()?)?;
        for maneuver in &self.maneuvers {
            match maneuver {
                ManeuverReference::Maneuver(maneuver) => {
                    let (xml, mut maneuver_warnings) = maneuver.to_xml_with_warnings(version)?;
                    warnings.append(&mut maneuver_warnings);
                    append_rendered(&mut writer, &xml)?;
                }
                ManeuverReference::CatalogReference(reference) => {
                    reference.write_to(&mut writer, "CatalogReference")?;
                }
            }
        }
        write_end(&mut writer, "ManeuverGroup")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let max_execution = required_attribute(root, "maximumExecutionCount")?
            .parse::<i64>()
            .map_err(|_| {
                Error::invalid_attribute(
                    "maximumExecutionCount",
                    root.attribute("maximumExecutionCount").unwrap_or(""),
                    "an integer",
                )
            })?;
        let actors = Actors::parse_node(find_child(root, "Actors")?)?;
        let mut group = Self::new(required_attribute(root, "name")?, max_execution, false);
        group.actors = actors;
        for child in root.children().filter(roxmltree::Node::is_element) {
            match child.tag_name().name() {
                "Maneuver" => group.maneuvers.push(ManeuverReference::Maneuver(Box::new(
                    Maneuver::parse_xml(&render_node(child)?, version)?,
                ))),
                "CatalogReference" => group.maneuvers.push(ManeuverReference::CatalogReference(
                    CatalogReference::parse_xml(&render_node(child)?)?,
                )),
                _ => {}
            }
        }
        Ok(group)
    }
}

fn default_act_start_trigger(edge: ConditionEdge) -> Trigger {
    let mut trigger = Trigger::new(TriggeringPoint::Start);
    let mut group = ConditionGroup::new(TriggeringPoint::Start);
    group.add_condition(TriggerCondition::Value(ValueTrigger::new(
        "act_start",
        NumericValue::number(0.0),
        edge,
        ValueCondition::SimulationTime(SimulationTimeCondition::new(
            NumericValue::number(0.0),
            Rule::greater_than(),
        )),
        TriggeringPoint::Start,
    )));
    trigger.add_conditiongroup(group);
    trigger
}

/// Act containing maneuver groups and optional start trigger.
#[derive(Debug, Clone, PartialEq)]
pub struct Act {
    name: String,
    start_trigger: Option<Trigger>,
    stop_trigger: Trigger,
    maneuver_groups: Vec<ManeuverGroup>,
}

impl Act {
    pub fn new(
        name: impl Into<String>,
        start_trigger: Option<Trigger>,
        stop_trigger: Option<Trigger>,
    ) -> Result<Self, Error> {
        if let Some(trigger) = &start_trigger
            && trigger.triggering_point() != TriggeringPoint::Start
        {
            return Err(Error::validation(
                "the starttrigger provided does not have start as the triggeringpoint",
            ));
        }
        let stop_trigger = match stop_trigger {
            Some(trigger) => {
                if trigger.triggering_point() != TriggeringPoint::Stop {
                    return Err(Error::validation(
                        "the stoptrigger provided is not of type StopTrigger",
                    ));
                }
                trigger
            }
            None => Trigger::new(TriggeringPoint::Stop),
        };
        Ok(Self {
            name: name.into(),
            start_trigger,
            stop_trigger,
            maneuver_groups: Vec::new(),
        })
    }

    pub fn add_maneuver_group(&mut self, group: ManeuverGroup) -> &mut Self {
        self.maneuver_groups.push(group);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn start_trigger(&self) -> Option<&Trigger> {
        self.start_trigger.as_ref()
    }
    pub fn set_start_trigger(&mut self, trigger: Option<Trigger>) {
        self.start_trigger = trigger;
    }
    pub fn set_stop_trigger(&mut self, trigger: Trigger) {
        self.stop_trigger = trigger;
    }
    pub fn stop_trigger(&self) -> &Trigger {
        &self.stop_trigger
    }
    pub fn maneuver_groups(&self) -> &[ManeuverGroup] {
        &self.maneuver_groups
    }

    pub fn effective_start_trigger(&self, version: OpenScenarioVersion) -> Option<Trigger> {
        if let Some(trigger) = &self.start_trigger {
            Some(trigger.clone())
        } else if version.major() == 1 && version.minor() >= 3 {
            None
        } else {
            Some(default_act_start_trigger(ConditionEdge::none()))
        }
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.maneuver_groups.is_empty() {
            return Err(Error::validation("no maneuver group added to the act"));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(
            &mut writer,
            "Act",
            &[("name".to_owned(), self.name.clone())],
        )?;
        for group in &self.maneuver_groups {
            let (xml, mut group_warnings) = group.to_xml_with_warnings(version)?;
            warnings.append(&mut group_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        if let Some(trigger) = self.effective_start_trigger(version) {
            let (xml, mut trigger_warnings) = trigger.to_xml_with_warnings(version)?;
            warnings.append(&mut trigger_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        let (xml, mut stop_warnings) = self.stop_trigger.to_xml_with_warnings(version)?;
        warnings.append(&mut stop_warnings);
        append_rendered(&mut writer, &xml)?;
        write_end(&mut writer, "Act")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let start_trigger = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("StartTrigger"))
            .map(|node| Trigger::parse_xml(&render_node(node)?, version))
            .transpose()?;
        let stop_trigger = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("StopTrigger"))
            .map(|node| Trigger::parse_xml(&render_node(node)?, version))
            .transpose()?;
        let mut act = Self::new(
            required_attribute(root, "name")?,
            start_trigger,
            stop_trigger,
        )?;
        for group in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ManeuverGroup"))
        {
            act.maneuver_groups
                .push(ManeuverGroup::parse_xml(&render_node(group)?, version)?);
        }
        Ok(act)
    }
}

/// Named story containing acts.
#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    name: String,
    parameters: ParameterDeclarations,
    acts: Vec<Act>,
}

impl Story {
    pub fn new(name: impl Into<String>, parameters: ParameterDeclarations) -> Self {
        Self {
            name: name.into(),
            parameters,
            acts: Vec::new(),
        }
    }

    pub fn add_act(&mut self, act: Act) -> &mut Self {
        self.acts.push(act);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }
    pub fn acts(&self) -> &[Act] {
        &self.acts
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        if self.acts.is_empty() {
            return Err(Error::validation("no acts added to the story"));
        }
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(
            &mut writer,
            "Story",
            &[("name".to_owned(), self.name.clone())],
        )?;
        if let Some(parameters) = self.parameters.to_xml(version)? {
            let (xml, mut parameter_warnings) = parameters.into_parts();
            warnings.append(&mut parameter_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        for act in &self.acts {
            let (xml, mut act_warnings) = act.to_xml_with_warnings(version)?;
            warnings.append(&mut act_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        write_end(&mut writer, "Story")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let parameters = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
            .map(|node| ParameterDeclarations::parse_xml(&render_node(node)?))
            .transpose()?
            .unwrap_or_else(ParameterDeclarations::new);
        let mut story = Self::new(required_attribute(root, "name")?, parameters);
        for act in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Act"))
        {
            story
                .acts
                .push(Act::parse_xml(&render_node(act)?, version)?);
        }
        Ok(story)
    }
}

/// Top-level storyboard containing init, stories and stop trigger.
#[derive(Debug, Clone, PartialEq)]
pub struct StoryBoard {
    init: Init,
    stop_trigger: Option<Trigger>,
    stories: Vec<Story>,
}

impl StoryBoard {
    pub fn new(init: Init, stop_trigger: Option<Trigger>) -> Result<Self, Error> {
        if let Some(trigger) = &stop_trigger
            && trigger.triggering_point() != TriggeringPoint::Stop
        {
            return Err(Error::validation(
                "the stoptrigger provided does not have stop as the triggeringpoint",
            ));
        }
        Ok(Self {
            init,
            stop_trigger,
            stories: Vec::new(),
        })
    }

    pub fn init(&self) -> &Init {
        &self.init
    }
    pub fn stop_trigger_stored(&self) -> Option<&Trigger> {
        self.stop_trigger.as_ref()
    }

    pub fn set_stop_trigger(&mut self, trigger: Option<Trigger>) -> Result<(), Error> {
        if let Some(trigger) = &trigger
            && trigger.triggering_point() != TriggeringPoint::Stop
        {
            return Err(Error::validation(
                "the stoptrigger provided does not have stop as the triggeringpoint",
            ));
        }
        self.stop_trigger = trigger;
        Ok(())
    }
    pub fn stories(&self) -> &[Story] {
        &self.stories
    }

    pub fn add_story(&mut self, story: Story) -> &mut Self {
        self.stories.push(story);
        self
    }

    pub fn add_act(
        &mut self,
        act: Act,
        parameters: ParameterDeclarations,
    ) -> Result<&mut Self, Error> {
        let name = format!("story_{}", act.name());
        let mut story = Story::new(name, parameters);
        story.add_act(act);
        self.stories.push(story);
        Ok(self)
    }

    pub fn add_maneuver_group(
        &mut self,
        maneuver_group: ManeuverGroup,
        start_trigger: Option<Trigger>,
        stop_trigger: Option<Trigger>,
        parameters: ParameterDeclarations,
    ) -> Result<&mut Self, Error> {
        let start_trigger = match start_trigger {
            Some(trigger) => {
                if trigger.triggering_point() != TriggeringPoint::Start {
                    return Err(Error::validation(
                        "the starttrigger provided does not have start as the triggeringpoint",
                    ));
                }
                Some(trigger)
            }
            None => Some(default_act_start_trigger(ConditionEdge::rising())),
        };
        let stop_trigger = match stop_trigger {
            Some(trigger) => {
                if trigger.triggering_point() != TriggeringPoint::Stop {
                    return Err(Error::validation(
                        "the stoptrigger provided is not of type StopTrigger",
                    ));
                }
                Some(trigger)
            }
            None => Some(Trigger::new(TriggeringPoint::Stop)),
        };
        let name = format!("act_{}", maneuver_group.name());
        let mut act = Act::new(name, start_trigger, stop_trigger)?;
        act.add_maneuver_group(maneuver_group);
        self.add_act(act, parameters)
    }

    pub fn add_maneuver(
        &mut self,
        maneuver: Maneuver,
        actors: Vec<String>,
        start_trigger: Option<Trigger>,
        stop_trigger: Option<Trigger>,
        parameters: ParameterDeclarations,
    ) -> Result<&mut Self, Error> {
        let name = maneuver.name().to_owned();
        let mut group = ManeuverGroup::new(name, 1, false);
        for actor in actors {
            group.add_actor(actor);
        }
        group.add_maneuver(maneuver);
        self.add_maneuver_group(group, start_trigger, stop_trigger, parameters)
    }

    pub fn effective_stop_trigger(&self, version: OpenScenarioVersion) -> Option<Trigger> {
        if let Some(trigger) = &self.stop_trigger {
            Some(trigger.clone())
        } else if version.major() == 1 && version.minor() <= 2 {
            Some(Trigger::new(TriggeringPoint::Stop))
        } else {
            None
        }
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut normalized = self.clone();
        if normalized.stories.is_empty() && version.major() == 1 && version.minor() <= 1 {
            let group = ManeuverGroup::new("empty", 1, false);
            let start = Trigger::new(TriggeringPoint::Start);
            let mut act = Act::new(
                "act_empty",
                Some(start),
                Some(Trigger::new(TriggeringPoint::Stop)),
            )?;
            act.add_maneuver_group(group);
            let mut story = Story::new("story_act_empty", ParameterDeclarations::new());
            story.add_act(act);
            normalized.stories.push(story);
        }

        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        write_start(&mut writer, "Storyboard", &[])?;
        let (xml, mut init_warnings) = normalized.init.to_xml_with_warnings(version)?;
        warnings.append(&mut init_warnings);
        append_rendered(&mut writer, &xml)?;
        for story in &normalized.stories {
            let (xml, mut story_warnings) = story.to_xml_with_warnings(version)?;
            warnings.append(&mut story_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        if let Some(trigger) = normalized.effective_stop_trigger(version) {
            let (xml, mut trigger_warnings) = trigger.to_xml_with_warnings(version)?;
            warnings.append(&mut trigger_warnings);
            append_rendered(&mut writer, &xml)?;
        }
        write_end(&mut writer, "Storyboard")?;
        finish(writer, warnings)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let init = Init::parse_xml(&render_node(find_child(root, "Init")?)?, version)?;
        let stop_trigger = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("StopTrigger"))
            .map(|node| Trigger::parse_xml(&render_node(node)?, version))
            .transpose()?;
        let mut storyboard = Self::new(init, stop_trigger)?;
        for story in root
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Story"))
        {
            storyboard
                .stories
                .push(Story::parse_xml(&render_node(story)?, version)?);
        }
        Ok(storyboard)
    }
}
