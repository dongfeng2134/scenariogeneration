use sg_engine::ErrorCode;
use sg_engine::xosc::{
    AccelerationCondition, AngleCondition, AngleType, CollisionCondition, ConditionEdge,
    ConditionGroup, CoordinateSystem, DirectionalDimension, DistanceCondition, EndOfRoadCondition,
    EntityCondition, EntityTrigger, NumericValue, OffroadCondition, OpenScenarioVersion,
    ParameterCondition, ReachPositionCondition, RelativeAngleCondition, RelativeClearanceCondition,
    RelativeDistanceCondition, RelativeDistanceType, RelativeSpeedCondition, Rule,
    SimulationTimeCondition, SpeedCondition, StandStillCondition, StoryboardElementState,
    StoryboardElementStateCondition, StoryboardElementType, TimeHeadwayCondition,
    TimeOfDayCondition, TimeToCollisionCondition, TimeToCollisionTarget, TrafficSignalCondition,
    TrafficSignalControllerCondition, TraveledDistanceCondition, Trigger, TriggerCondition,
    TriggeringEntities, TriggeringEntitiesRule, TriggeringPoint, UserDefinedValueCondition,
    ValueCondition, ValueTrigger, VariableCondition, WorldPosition,
};

fn numeric(value: f64) -> NumericValue {
    NumericValue::number(value)
}

fn world() -> WorldPosition {
    WorldPosition::new(numeric(0.0), numeric(0.0), None, None, None, None)
}

#[test]
fn entity_conditions_round_trip_their_xml() {
    let version = OpenScenarioVersion::latest();
    let conditions = vec![
        EntityCondition::EndOfRoad(EndOfRoadCondition::new(numeric(2.0))),
        EntityCondition::Collision(CollisionCondition::entity_ref("Ego")),
        EntityCondition::Offroad(OffroadCondition::new(numeric(3.0))),
        EntityCondition::TimeHeadway(TimeHeadwayCondition::new(
            "target",
            numeric(2.0),
            Rule::greater_or_equal(),
            true,
            true,
            RelativeDistanceType::lateral(),
            CoordinateSystem::road(),
            None,
        )),
        EntityCondition::TimeToCollision(TimeToCollisionCondition::new(
            numeric(1.0),
            Rule::greater_or_equal(),
            TimeToCollisionTarget::EntityRef("target".to_owned()),
            true,
            false,
            RelativeDistanceType::longitudinal(),
            CoordinateSystem::road(),
            None,
        )),
        EntityCondition::Acceleration(AccelerationCondition::new(
            numeric(2.0),
            Rule::greater_or_equal(),
            Some(DirectionalDimension::longitudinal()),
        )),
        EntityCondition::StandStill(StandStillCondition::new(numeric(5.0))),
        EntityCondition::Speed(SpeedCondition::new(
            numeric(15.0),
            Rule::greater_or_equal(),
            None,
        )),
        EntityCondition::RelativeSpeed(RelativeSpeedCondition::new(
            numeric(1.0),
            Rule::greater_or_equal(),
            "target",
            Some(DirectionalDimension::lateral()),
        )),
        EntityCondition::TraveledDistance(TraveledDistanceCondition::new(numeric(59.0))),
        EntityCondition::Distance(DistanceCondition::new(
            "4",
            Rule::greater_or_equal(),
            sg_engine::xosc::Position::World(world()),
            true,
            true,
            RelativeDistanceType::lateral(),
            CoordinateSystem::road(),
            None,
        )),
        EntityCondition::RelativeDistance(RelativeDistanceCondition::new(
            "2",
            Rule::greater_or_equal(),
            RelativeDistanceType::lateral(),
            "target",
            true,
            true,
            CoordinateSystem::entity(),
            None,
        )),
        EntityCondition::Angle(AngleCondition::new(
            numeric(0.5),
            numeric(0.1),
            AngleType::heading(),
            Some(CoordinateSystem::world()),
        )),
        EntityCondition::RelativeAngle(RelativeAngleCondition::new(
            numeric(0.5),
            numeric(0.1),
            AngleType::heading(),
            "Ego",
            Some(CoordinateSystem::world()),
        )),
    ];

    for condition in conditions {
        let xml = condition.to_xml(version).unwrap();
        assert!(
            xml.starts_with("<EntityCondition><") && xml.ends_with("</EntityCondition>"),
            "unexpected XML: {xml}"
        );
        assert_eq!(
            EntityCondition::parse_xml(&xml, version).unwrap(),
            condition
        );
    }
}

#[test]
fn relative_clearance_condition_round_trips_children() {
    let mut condition =
        RelativeClearanceCondition::new(true, Some(numeric(-1.0)), Some(numeric(3.0)), false);
    condition.add_entity("ego").add_relative_lane_range(1, 2);
    let xml = condition.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert_eq!(
        xml,
        "<EntityCondition><RelativeClearanceCondition oppositeLanes=\"true\" \
         freeSpace=\"false\" distanceBackward=\"-1.0\" distanceForward=\"3.0\">\
         <RelativeLaneRange from=\"1\" to=\"2\"/>\
         <EntityRef entityRef=\"ego\"/></RelativeClearanceCondition></EntityCondition>"
    );
    assert_eq!(
        RelativeClearanceCondition::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        condition
    );
}

#[test]
fn reach_position_round_trips_before_deprecation_and_rejects_later_versions() {
    let condition =
        ReachPositionCondition::new(sg_engine::xosc::Position::World(world()), numeric(4.0));
    let xml = condition.to_xml(OpenScenarioVersion::new(1, 1)).unwrap();
    assert_eq!(
        ReachPositionCondition::parse_xml(&xml, OpenScenarioVersion::new(1, 1)).unwrap(),
        condition
    );
    assert_eq!(
        condition
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "ReachPositionCondition is deprecrated, please use DistanceCondition instead"
    );
}

#[test]
fn value_conditions_round_trip_their_xml() {
    let version = OpenScenarioVersion::latest();
    let conditions = vec![
        ValueCondition::Parameter(ParameterCondition::new(
            "asdf",
            "1",
            Rule::greater_or_equal(),
        )),
        ValueCondition::Variable(VariableCondition::new(
            "asdf",
            "1",
            Rule::greater_or_equal(),
        )),
        ValueCondition::TimeOfDay(TimeOfDayCondition::new(
            Rule::greater_or_equal(),
            2023,
            4,
            5,
            6,
            4,
            8,
        )),
        ValueCondition::SimulationTime(SimulationTimeCondition::new(
            numeric(2.0),
            Rule::greater_or_equal(),
        )),
        ValueCondition::StoryboardElementState(StoryboardElementStateCondition::new(
            StoryboardElementType::action(),
            "my action",
            StoryboardElementState::end_transition(),
        )),
        ValueCondition::UserDefinedValue(UserDefinedValueCondition::new(
            "myvalue",
            "2",
            Rule::greater_or_equal(),
        )),
        ValueCondition::TrafficSignal(TrafficSignalCondition::new("signal", "red")),
        ValueCondition::TrafficSignalController(TrafficSignalControllerCondition::new(
            "my signal",
            "myphase",
        )),
    ];
    for condition in conditions {
        let xml = condition.to_xml(version).unwrap();
        assert_eq!(ValueCondition::parse_xml(&xml, version).unwrap(), condition);
    }
    assert_eq!(
        TimeOfDayCondition::new(Rule::greater_or_equal(), 2023, 4, 5, 6, 4, 8)
            .to_xml(version)
            .unwrap(),
        "<TimeOfDayCondition dateTime=\"2023-04-05T06:04:08\" rule=\"greaterOrEqual\"/>"
    );
}

#[test]
fn triggers_and_condition_groups_round_trip() {
    let mut entities = TriggeringEntities::new(TriggeringEntitiesRule::any());
    entities.add_entity("Target_1");
    let entity_condition =
        EntityCondition::Speed(SpeedCondition::new(numeric(2.0), Rule::equal_to(), None));
    let entity_trigger = EntityTrigger::new(
        "firsttrigger",
        numeric(1.0),
        ConditionEdge::rising(),
        entity_condition,
        entities,
        TriggeringPoint::Start,
    );

    let mut group = ConditionGroup::new(TriggeringPoint::Start);
    group.add_condition(TriggerCondition::Entity(entity_trigger.clone()));
    let group_xml = group.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(
        group_xml.starts_with("<StartTrigger><ConditionGroup><Condition name=\"firsttrigger\"")
    );
    assert_eq!(
        ConditionGroup::parse_xml(&group_xml, OpenScenarioVersion::latest()).unwrap(),
        group
    );

    let mut trigger = Trigger::new(TriggeringPoint::Stop);
    trigger.add_conditiongroup(group);
    let trigger_xml = trigger.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(trigger_xml.starts_with("<StopTrigger><ConditionGroup>"));
    assert_eq!(
        Trigger::parse_xml(&trigger_xml, OpenScenarioVersion::latest()).unwrap(),
        trigger
    );
}

#[test]
fn value_trigger_round_trips() {
    let trigger = ValueTrigger::new(
        "myvaluetrigger",
        numeric(0.2),
        ConditionEdge::rising(),
        ValueCondition::Parameter(ParameterCondition::new("something", "2", Rule::equal_to())),
        TriggeringPoint::Start,
    );
    let xml = trigger.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert_eq!(
        ValueTrigger::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        trigger
    );
}

#[test]
fn trigger_errors_and_version_gates_are_structured() {
    assert_eq!(
        TriggeringEntities::new(TriggeringEntitiesRule::any())
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "No TriggereingEntities has been added"
    );
    assert_eq!(
        ConditionGroup::new(TriggeringPoint::Start)
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "No conditions were added to the ConditionGroup"
    );
    assert_eq!(
        AccelerationCondition::new(
            numeric(1.0),
            Rule::equal_to(),
            Some(DirectionalDimension::longitudinal()),
        )
        .to_xml(OpenScenarioVersion::new(1, 1))
        .unwrap_err()
        .code(),
        ErrorCode::VersionFeature
    );
    assert_eq!(
        VariableCondition::new("v", "1", Rule::equal_to())
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap_err()
            .message(),
        "VariableCondition was added in OSC 1.2"
    );
}
