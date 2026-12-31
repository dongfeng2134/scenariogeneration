use sg_engine::xosc::{
    AbsoluteSpeedAction, Act, ActionBody, Actors, ConditionEdge, CustomCommandAction,
    DynamicsDimension, DynamicsShapes, Event, Init, Maneuver, ManeuverGroup, NumericValue,
    OpenScenarioVersion, ParameterDeclarations, Position, Priority, PrivateAction, Rule,
    SetMonitorAction, SimulationTimeCondition, Story, StoryBoard, TeleportAction,
    TransitionDynamics, Trigger, TriggerCondition, TriggeringPoint, ValueCondition, ValueTrigger,
    WorldPosition,
};

fn world() -> WorldPosition {
    WorldPosition::new(
        NumericValue::number(1.0),
        NumericValue::number(2.0),
        None,
        None,
        None,
        None,
    )
}

fn start_trigger() -> Trigger {
    let mut trigger = Trigger::new(TriggeringPoint::Start);
    let mut group = sg_engine::xosc::ConditionGroup::new(TriggeringPoint::Start);
    group.add_condition(TriggerCondition::Value(ValueTrigger::new(
        "starttrigger",
        NumericValue::number(0.0),
        ConditionEdge::rising(),
        ValueCondition::SimulationTime(SimulationTimeCondition::new(
            NumericValue::number(3.0),
            Rule::greater_than(),
        )),
        TriggeringPoint::Start,
    )));
    trigger.add_conditiongroup(group);
    trigger
}

#[test]
fn actors_and_init_round_trip() {
    let mut actors = Actors::new(false);
    actors.add_actor("Ego").add_actor("Target");
    let xml = actors.to_xml().unwrap();
    assert_eq!(
        xml,
        "<Actors selectTriggeringEntities=\"false\">\
         <EntityRef entityRef=\"Ego\"/><EntityRef entityRef=\"Target\"/></Actors>"
    );
    assert_eq!(Actors::parse_xml(&xml).unwrap(), actors);

    let mut init = Init::new();
    let dynamics = TransitionDynamics::new(
        DynamicsShapes::step(),
        DynamicsDimension::time(),
        NumericValue::number(0.5),
        None,
    );
    init.add_init_action(
        "Ego",
        PrivateAction::AbsoluteSpeed(AbsoluteSpeedAction::new(
            NumericValue::number(10.0),
            dynamics.clone(),
        )),
    );
    init.add_init_action(
        "Ego",
        PrivateAction::Teleport(TeleportAction::new(Position::World(world()))),
    );
    init.add_global_action(sg_engine::xosc::GlobalAction::SetMonitor(
        SetMonitorAction::new("monitor", true),
    ));
    init.add_user_defined_action(sg_engine::xosc::UserDefinedAction::new(
        CustomCommandAction::new("command", "payload"),
    ));
    let xml = init.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(xml.starts_with("<Init><Actions><GlobalAction>"));
    assert!(xml.contains("<UserDefinedAction>"));
    assert!(xml.contains("<Private entityRef=\"Ego\"><PrivateAction>"));
    assert_eq!(
        Init::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        init
    );
}

#[test]
fn event_maneuver_and_act_round_trip() {
    let dynamics = TransitionDynamics::new(
        DynamicsShapes::linear(),
        DynamicsDimension::rate(),
        NumericValue::number(3.0),
        None,
    );
    let mut event = Event::new("event", Priority::override_priority(), Some(1));
    event.add_action(
        "speed",
        ActionBody::Private(Box::new(PrivateAction::AbsoluteSpeed(
            AbsoluteSpeedAction::new(NumericValue::number(10.0), dynamics),
        ))),
    );
    event.add_trigger(start_trigger());
    let xml = event.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(
        xml.starts_with("<Event name=\"event\" priority=\"override\" maximumExecutionCount=\"1\">")
    );
    assert_eq!(
        Event::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        event
    );

    let mut maneuver = Maneuver::new("maneuver", ParameterDeclarations::new());
    maneuver.add_event(event);
    let mut group = ManeuverGroup::new("group", 2, true);
    group.add_actor("Ego").add_maneuver(maneuver);
    let mut act = Act::new(
        "act",
        Some(start_trigger()),
        Some(Trigger::new(TriggeringPoint::Stop)),
    )
    .unwrap();
    act.add_maneuver_group(group);
    let xml = act.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert_eq!(
        Act::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        act
    );
}

#[test]
fn event_without_start_trigger_is_optional_after_open_scenario_1_0() {
    let dynamics = TransitionDynamics::new(
        DynamicsShapes::linear(),
        DynamicsDimension::rate(),
        NumericValue::number(3.0),
        None,
    );
    let mut event = Event::new("event", Priority::override_priority(), None);
    event.add_action(
        "speed",
        ActionBody::Private(Box::new(PrivateAction::AbsoluteSpeed(
            AbsoluteSpeedAction::new(NumericValue::number(10.0), dynamics),
        ))),
    );
    assert!(event.trigger().is_none());

    let xml = event.to_xml(OpenScenarioVersion::latest()).unwrap();
    let parsed = Event::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap();
    assert_eq!(parsed, event);
    assert!(parsed.trigger().is_none());

    let error = Event::parse_xml(&xml, OpenScenarioVersion::new(1, 0)).unwrap_err();
    assert_eq!(error.code(), sg_engine::ErrorCode::XmlStructure);
}

#[test]
fn story_and_storyboard_round_trip_with_version_defaults() {
    let mut event = Event::new("event", Priority::parallel(), Some(1));
    event.add_action(
        "teleport",
        PrivateAction::Teleport(TeleportAction::new(Position::World(world()))),
    );
    event.add_trigger(start_trigger());
    let mut maneuver = Maneuver::new("maneuver", ParameterDeclarations::new());
    maneuver.add_event(event);
    let mut group = ManeuverGroup::new("group", 1, false);
    group.add_actor("Ego").add_maneuver(maneuver);
    let mut act = Act::new("act", Some(start_trigger()), None).unwrap();
    act.add_maneuver_group(group);
    let mut story = Story::new("story", ParameterDeclarations::new());
    story.add_act(act);
    let mut storyboard = StoryBoard::new(Init::new(), None).unwrap();
    storyboard.add_story(story);
    let xml = storyboard.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(xml.starts_with("<Storyboard><Init>"));
    assert_eq!(
        StoryBoard::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        storyboard
    );

    let empty = StoryBoard::new(Init::new(), None).unwrap();
    let v1 = empty.to_xml(OpenScenarioVersion::new(1, 0)).unwrap();
    assert!(v1.contains("<Story name=\"story_act_empty\">"));
    let v3 = empty.to_xml(OpenScenarioVersion::new(1, 3)).unwrap();
    assert!(!v3.contains("<Story "));
}

#[test]
fn storyboard_reports_empty_and_version_errors() {
    let event = Event::new("event", Priority::override_priority(), Some(1));
    assert_eq!(
        event
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "no action(s) set"
    );
    let mut maneuver = Maneuver::new("maneuver", ParameterDeclarations::new());
    assert_eq!(
        maneuver
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "no events added to the maneuver"
    );
    let mut event = Event::new("event", Priority::override_priority(), Some(1));
    event.add_action(
        "teleport",
        PrivateAction::Teleport(TeleportAction::new(Position::World(world()))),
    );
    event.add_trigger(start_trigger());
    maneuver.add_event(event);
    let mut act = Act::new("act", None, None).unwrap();
    assert_eq!(
        act.to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "no maneuver group added to the act"
    );
    let mut group = ManeuverGroup::new("group", 1, false);
    group.add_maneuver(maneuver);
    act.add_maneuver_group(group);
    let mut story = Story::new("story", ParameterDeclarations::new());
    story.add_act(act);
    let v3 = story.to_xml(OpenScenarioVersion::new(1, 3)).unwrap();
    assert!(v3.contains("<Act name=\"act\"><ManeuverGroup"));
    let v2 = story.to_xml(OpenScenarioVersion::new(1, 2)).unwrap();
    assert!(v2.contains("</ManeuverGroup><StartTrigger>"));
}
