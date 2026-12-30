use sg_engine::ErrorDetail;
use sg_engine::xosc::actions::{
    AbsoluteLaneChangeAction, AbsoluteLaneOffsetAction, AbsoluteSpeedAction, AcquirePositionAction,
    ActivateControllerAction, AddEntityAction, AnimationAction, AssignControllerAction,
    AssignRouteAction, AssignableController, AutomaticGearType, ConnectTrailerAction,
    ControllerAction, CoordinateSystem, CustomCommandAction, DeleteEntityAction,
    DisconnectTrailerAction, EnvironmentAction, GearValue, GlobalAction, LateralDistanceAction,
    LightMode, LightStateAction, LightType, LongitudinalDisplacement, LongitudinalDistanceAction,
    ObjectController, ObjectControllerSource, OverrideControllerValueAction, ParameterAddAction,
    ParameterMultiplyAction, ParameterSetAction, PedestrianMotionType, PreferredLaneLayerAction,
    PrivateAction, RandomRouteAction, RelativeLaneChangeAction, RelativeLaneOffsetAction,
    RelativeSpeedAction, SetMonitorAction, SpeedProfileAction, SpeedTargetValueType,
    SynchronizeAction, TeleportAction, TrafficArea, TrafficAreaAction, TrafficProvider,
    TrafficSignalControllerAction, TrafficSignalStateAction, TrafficSinkAction,
    TrafficSourceAction, TrafficStopAction, TrafficSwarmAction, TrafficSwarmVelocity,
    UserDefinedAction, VariableAddAction, VariableMultiplyAction, VariableSetAction,
    VehicleLightType, VisibilityAction,
};
use sg_engine::xosc::{
    AbsoluteSpeed, AnimationType, CatalogReference, Clothoid, Color, ColorRGB, ColorType,
    ComponentAnimation, Controller, ControllerEntry, DirectionOfTravelDistribution,
    DynamicsConstraints, DynamicsDimension, DynamicsShapes, EntityDistribution, Environment,
    FinalSpeed, FollowingMode, LaneLayerType, NumericValue, OpenScenarioVersion, Parameter,
    PedestrianAnimation, PedestrianGestureType, Polygon, Position, ReferenceContext,
    RelativeSpeedToMaster, Route, RouteRef, RouteStrategy, TargetDistanceSteadyState,
    TargetTimeSteadyState, TrafficDefinition, TrafficDistribution, Trajectory, TrajectoryRef,
    TrajectoryShape, TransitionDynamics, UserDefinedLight, VehicleCategory, VehicleComponent,
    WorldPosition,
};

fn transition() -> TransitionDynamics {
    TransitionDynamics::new(
        DynamicsShapes::step(),
        DynamicsDimension::rate(),
        NumericValue::number(1.0),
        None,
    )
}

fn position() -> Position {
    Position::World(WorldPosition::new(
        NumericValue::number(1.0),
        NumericValue::number(2.0),
        None,
        None,
        None,
        None,
    ))
}

fn dynamics() -> DynamicsConstraints {
    DynamicsConstraints::new(
        Some(NumericValue::number(1.0)),
        Some(NumericValue::number(2.0)),
        Some(NumericValue::number(3.0)),
        None,
        None,
    )
}

fn catalog_reference() -> CatalogReference {
    CatalogReference::new("VehicleCatalog", "car")
}

fn traffic_definition() -> TrafficDefinition {
    let mut definition = TrafficDefinition::new("traffic");
    definition.add_controller(
        ControllerEntry::CatalogReference(CatalogReference::new("ControllerCatalog", "controller")),
        "0.5",
    );
    definition.add_vehicle(VehicleCategory::car(), "0.9");
    definition
}

fn traffic_distribution() -> TrafficDistribution {
    let mut entity_distribution = EntityDistribution::new();
    entity_distribution
        .add_entry(
            NumericValue::number(0.5),
            sg_engine::xosc::DistributionEntity::CatalogReference(catalog_reference()),
            Vec::new(),
        )
        .unwrap();
    let mut distribution = TrafficDistribution::new();
    distribution
        .add_entry("0.5", entity_distribution, None)
        .unwrap();
    distribution
}

fn route() -> Route {
    let mut route = Route::new("route", false);
    route.add_waypoint(position(), RouteStrategy::shortest());
    route.add_waypoint(
        Position::World(WorldPosition::new(
            NumericValue::number(3.0),
            NumericValue::number(4.0),
            None,
            None,
            None,
            None,
        )),
        RouteStrategy::shortest(),
    );
    route
}

fn trajectory() -> Trajectory {
    let mut trajectory = Trajectory::new("trajectory", false);
    trajectory.add_shape(TrajectoryShape::Clothoid(
        Clothoid::new(
            NumericValue::number(0.1),
            NumericValue::number(0.01),
            NumericValue::number(10.0),
            position(),
            None,
            None,
        )
        .unwrap(),
    ));
    trajectory
}

fn assert_private_roundtrip(action: PrivateAction, version: OpenScenarioVersion) {
    let xml = action.to_xml(version).unwrap();
    let parsed = PrivateAction::parse_xml(&xml, version).unwrap();
    assert_eq!(parsed, action, "{xml}");
}

fn assert_global_roundtrip(action: GlobalAction, version: OpenScenarioVersion) {
    let xml = action.to_xml(version).unwrap();
    let parsed = GlobalAction::parse_xml(&xml, version).unwrap();
    assert_eq!(parsed, action, "{xml}");
}

fn compact_xml(xml: &str) -> String {
    xml.replace(" />", "/>")
}

#[test]
fn serializes_and_round_trips_all_private_action_families() {
    let version = OpenScenarioVersion::latest();
    let td = transition();
    let actions = vec![
        PrivateAction::AbsoluteSpeed(AbsoluteSpeedAction::new(
            NumericValue::number(50.0),
            td.clone(),
        )),
        PrivateAction::RelativeSpeed(
            RelativeSpeedAction::new(NumericValue::number(1.0), "Ego", td.clone())
                .with_value_type(sg_engine::xosc::actions::SpeedTargetValueType::factor())
                .with_continuous(false),
        ),
        PrivateAction::LongitudinalDistance(
            LongitudinalDistanceAction::new(
                "Ego",
                true,
                true,
                dynamics(),
                Some(NumericValue::number(1.0)),
                None,
                CoordinateSystem::entity(),
                LongitudinalDisplacement::any(),
            )
            .unwrap(),
        ),
        PrivateAction::SpeedProfile(
            SpeedProfileAction::new(
                vec![NumericValue::number(5.0), NumericValue::number(4.0)],
                FollowingMode::follow(),
                Some(vec![NumericValue::number(1.0), NumericValue::number(2.0)]),
                Some(dynamics()),
                Some("Ego".to_owned()),
            )
            .unwrap(),
        ),
        PrivateAction::PreferredLaneLayer(
            PreferredLaneLayerAction::new(LaneLayerType::temporary()),
        ),
        PrivateAction::AbsoluteLaneChange(AbsoluteLaneChangeAction::new(
            sg_engine::xosc::IntegerValue::number(1),
            td.clone(),
            Some(NumericValue::number(0.2)),
            Some(LaneLayerType::temporary()),
        )),
        PrivateAction::RelativeLaneChange(RelativeLaneChangeAction::new(
            sg_engine::xosc::IntegerValue::number(-1),
            "Ego",
            td.clone(),
            None,
            None,
        )),
        PrivateAction::AbsoluteLaneOffset(AbsoluteLaneOffsetAction::new(
            NumericValue::number(1.0),
            DynamicsShapes::step(),
            Some(NumericValue::number(3.0)),
            false,
        )),
        PrivateAction::RelativeLaneOffset(RelativeLaneOffsetAction::new(
            NumericValue::number(1.0),
            "Ego",
            DynamicsShapes::step(),
            Some(NumericValue::number(3.0)),
            false,
        )),
        PrivateAction::LateralDistance(LateralDistanceAction::new(
            "Ego",
            Some(NumericValue::number(3.0)),
            true,
            true,
            dynamics(),
            CoordinateSystem::entity(),
            sg_engine::xosc::actions::LateralDisplacement::any(),
        )),
        PrivateAction::Teleport(TeleportAction::new(position())),
        PrivateAction::RandomRoute(RandomRouteAction),
        PrivateAction::AssignRoute(AssignRouteAction::new(RouteRef::route(route()))),
        PrivateAction::AcquirePosition(AcquirePositionAction::new(position())),
        PrivateAction::FollowTrajectory(
            sg_engine::xosc::actions::FollowTrajectoryAction::with_timing(
                TrajectoryRef::trajectory(trajectory()),
                FollowingMode::position(),
                Some(ReferenceContext::absolute()),
                Some(NumericValue::number(4.0)),
                Some(NumericValue::number(3.0)),
                None,
            )
            .unwrap(),
        ),
        PrivateAction::Controller(ControllerAction::new(
            Some(AssignControllerAction::new(
                AssignableController::ObjectController(ObjectController::new(
                    "obj",
                    ObjectControllerSource::Controller(Controller::new("c")),
                )),
            )),
            Some({
                let mut override_action = OverrideControllerValueAction::new();
                override_action.set_brake(
                    true,
                    NumericValue::number(2.0),
                    Some(NumericValue::number(0.5)),
                    false,
                );
                override_action.set_gear(false, GearValue::Manual(NumericValue::number(0.0)));
                override_action
            }),
            Some(ActivateControllerAction::new(
                Some(true),
                Some(false),
                None,
                None,
                None,
            )),
        )),
        PrivateAction::ActivateController(ActivateControllerAction::new(
            Some(true),
            Some(true),
            None,
            None,
            None,
        )),
        PrivateAction::AssignController(AssignControllerAction::new(
            AssignableController::ObjectController(ObjectController::with_catalog_reference(
                "obj",
                catalog_reference(),
            )),
        )),
        PrivateAction::OverrideControllerValue({
            let mut action = OverrideControllerValueAction::new();
            action
                .set_throttle(
                    true,
                    NumericValue::number(1.0),
                    Some(NumericValue::number(0.1)),
                )
                .set_brake(true, NumericValue::number(2.0), None, true)
                .set_clutch(false, NumericValue::number(0.0), None)
                .set_parking_brake(false, NumericValue::number(0.0), None, false)
                .set_steering_wheel(
                    true,
                    NumericValue::number(0.2),
                    None,
                    Some(NumericValue::number(1.0)),
                )
                .set_gear(true, GearValue::Automatic(AutomaticGearType::drive()));
            action
        }),
        PrivateAction::Visibility({
            let mut action = VisibilityAction::new(true, false, true);
            action.add_sensor_reference("sensor");
            action
        }),
        PrivateAction::Synchronize(SynchronizeAction::new(
            "Ego",
            position(),
            position(),
            Some(NumericValue::number(2.0)),
            Some(NumericValue::number(1.0)),
            Some(FinalSpeed::Absolute(AbsoluteSpeed::new(
                5.0,
                Some(TargetTimeSteadyState::new(2.0)),
            ))),
        )),
        PrivateAction::LightState(LightStateAction::from_parts(
            LightType::Vehicle(VehicleLightType::brake_lights()),
            LightMode::on(),
            NumericValue::number(0.1),
            None,
            None,
            None,
            Some(Color::new(ColorType::black(), ColorRGB::new(0, 0, 0))),
        )),
        PrivateAction::Animation(AnimationAction::new(
            AnimationType::ComponentAnimation(ComponentAnimation::new(VehicleComponent::new(
                sg_engine::xosc::actions::VehicleComponentType::door_front_right(),
            ))),
            Some(NumericValue::number(1.0)),
            Some(false),
            Some(NumericValue::number(1.0)),
        )),
        PrivateAction::ConnectTrailer(ConnectTrailerAction::new("trailer")),
        PrivateAction::DisconnectTrailer(DisconnectTrailerAction),
    ];
    for action in actions {
        assert_private_roundtrip(action, version);
    }
}

#[test]
fn serializes_and_round_trips_all_global_action_families() {
    let version = OpenScenarioVersion::latest();
    let actions = vec![
        (
            GlobalAction::Environment(EnvironmentAction::new(Environment::new(
                "env", None, None, None, None,
            ))),
            version,
        ),
        (
            GlobalAction::AddEntity(AddEntityAction::new("new", position())),
            version,
        ),
        (
            GlobalAction::DeleteEntity(DeleteEntityAction::new("old")),
            version,
        ),
        (
            GlobalAction::ParameterAdd(ParameterAddAction::new("p", NumericValue::number(1.0))),
            OpenScenarioVersion::new(1, 1),
        ),
        (
            GlobalAction::ParameterMultiply(ParameterMultiplyAction::new(
                "p",
                NumericValue::number(2.0),
            )),
            OpenScenarioVersion::new(1, 1),
        ),
        (
            GlobalAction::ParameterSet(ParameterSetAction::new("p", "3")),
            OpenScenarioVersion::new(1, 1),
        ),
        (
            GlobalAction::VariableAdd(VariableAddAction::new("v", "1")),
            version,
        ),
        (
            GlobalAction::VariableMultiply(VariableMultiplyAction::new("v", "2")),
            version,
        ),
        (
            GlobalAction::VariableSet(VariableSetAction::new("v", "3")),
            version,
        ),
        (
            GlobalAction::TrafficSignalState(TrafficSignalStateAction::new("signal", "red")),
            version,
        ),
        (
            GlobalAction::TrafficSignalController(TrafficSignalControllerAction::new(
                "phase",
                "controller",
            )),
            version,
        ),
        (
            GlobalAction::TrafficSource(TrafficSourceAction::new(
                NumericValue::number(1.0),
                NumericValue::number(10.0),
                position(),
                TrafficProvider::Distribution(traffic_distribution()),
                Some(NumericValue::number(5.0)),
                Some("traffic".to_owned()),
            )),
            version,
        ),
        (
            GlobalAction::TrafficSink(TrafficSinkAction::new(
                NumericValue::number(10.0),
                position(),
                None,
                Some(NumericValue::number(1.0)),
                None,
            )),
            version,
        ),
        (
            GlobalAction::TrafficSwarm(TrafficSwarmAction::new(
                NumericValue::number(10.0),
                NumericValue::number(20.0),
                NumericValue::number(10.0),
                NumericValue::number(2.0),
                10,
                "Ego",
                TrafficProvider::Distribution(traffic_distribution()),
                Some(TrafficSwarmVelocity::Range(sg_engine::xosc::Range::new(
                    NumericValue::number(1.0),
                    NumericValue::number(2.0),
                ))),
                None,
                Some(DirectionOfTravelDistribution::new(
                    NumericValue::number(0.5),
                    NumericValue::number(0.5),
                )),
            )),
            version,
        ),
        (
            GlobalAction::TrafficArea(TrafficAreaAction::new(
                false,
                2,
                traffic_distribution(),
                TrafficArea::Polygon(
                    Polygon::new(vec![
                        position(),
                        Position::World(WorldPosition::new(
                            NumericValue::number(2.0),
                            NumericValue::number(0.0),
                            None,
                            None,
                            None,
                            None,
                        )),
                        Position::World(WorldPosition::new(
                            NumericValue::number(2.0),
                            NumericValue::number(2.0),
                            None,
                            None,
                            None,
                            None,
                        )),
                    ])
                    .unwrap(),
                ),
                Some("area".to_owned()),
            )),
            version,
        ),
        (
            GlobalAction::TrafficStop(TrafficStopAction::new(Some("traffic".to_owned()))),
            version,
        ),
        (
            GlobalAction::SetMonitor(SetMonitorAction::new("monitor", true)),
            version,
        ),
    ];
    for (action, version) in actions {
        assert_global_roundtrip(action, version);
    }
}

#[test]
fn action_wrapper_handles_private_global_and_user_defined_bodies() {
    let version = OpenScenarioVersion::latest();
    let actions = [
        sg_engine::xosc::actions::Action::new(
            "speed",
            PrivateAction::AbsoluteSpeed(AbsoluteSpeedAction::new(
                NumericValue::number(5.0),
                transition(),
            )),
        ),
        sg_engine::xosc::actions::Action::new(
            "monitor",
            GlobalAction::SetMonitor(SetMonitorAction::new("m", true)),
        ),
        sg_engine::xosc::actions::Action::new(
            "custom",
            UserDefinedAction::new(CustomCommandAction::new("command", "content")),
        ),
    ];
    for action in actions {
        let xml = action.to_xml(version).unwrap();
        assert_eq!(
            sg_engine::xosc::actions::Action::parse_xml(&xml, version).unwrap(),
            action
        );
    }
}

#[test]
fn preserves_exact_xml_order_for_representative_actions() {
    let version = OpenScenarioVersion::latest();
    let speed = AbsoluteSpeedAction::new(NumericValue::number(50.0), transition());
    assert_eq!(
        speed.to_xml(version).unwrap(),
        "<PrivateAction><LongitudinalAction><SpeedAction>\
         <SpeedActionDynamics dynamicsShape=\"step\" value=\"1.0\" \
         dynamicsDimension=\"rate\"/><SpeedActionTarget>\
         <AbsoluteTargetSpeed value=\"50.0\"/></SpeedActionTarget>\
         </SpeedAction></LongitudinalAction></PrivateAction>"
    );
    let teleport = TeleportAction::new(position());
    assert_eq!(
        teleport.to_xml(version).unwrap(),
        "<PrivateAction><TeleportAction><Position><WorldPosition \
         x=\"1.0\" y=\"2.0\"/></Position></TeleportAction></PrivateAction>"
    );
    let custom = CustomCommandAction::new("custom_command", "content");
    assert_eq!(
        custom.to_xml(version).unwrap(),
        "<CustomCommandAction type=\"custom_command\">content\
         </CustomCommandAction>"
    );
}

#[test]
fn enforces_action_version_gates_and_domain_errors() {
    let td = transition();
    assert_eq!(
        RandomRouteAction
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "RandomRouteAction was introduced in OSC V1.3"
    );
    assert_eq!(
        SpeedProfileAction::new(
            vec![NumericValue::number(1.0)],
            FollowingMode::follow(),
            None,
            None,
            None,
        )
        .unwrap()
        .to_xml(OpenScenarioVersion::new(1, 1))
        .unwrap_err()
        .message(),
        "SpeedProfileAction was introduced in OpenSCENARIO V1.2"
    );
    assert_eq!(
        ParameterAddAction::new("p", NumericValue::number(1.0))
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "ParameterAddAction was deprecated in OSC 1.2, please use VariableAddAction instead"
    );
    assert_eq!(
        VariableAddAction::new("v", "1")
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap_err()
            .message(),
        "VariableActions were added in OSC 1.2"
    );
    assert_eq!(
        TrafficStopAction::new(None)
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .message(),
        "TrafficStopAction was introduced in OpenSCENARIO V1.1"
    );
    assert_eq!(
        SetMonitorAction::new("m", true)
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "SetMonitorAction was introduced in OpenSCENARIO V1.3"
    );
    assert_eq!(
        LongitudinalDistanceAction::new(
            "Ego",
            true,
            true,
            DynamicsConstraints::default(),
            None,
            None,
            CoordinateSystem::entity(),
            LongitudinalDisplacement::any(),
        )
        .unwrap_err()
        .detail(),
        Some(&ErrorDetail::NamedException {
            class_name: "NotEnoughInputArguments".to_owned(),
        })
    );
    let empty_override = OverrideControllerValueAction::new();
    assert_eq!(
        empty_override
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .detail(),
        Some(&ErrorDetail::NamedException {
            class_name: "NoActionsDefinedError".to_owned(),
        })
    );
    let mut sensor_visibility = VisibilityAction::new(true, true, true);
    sensor_visibility.add_sensor_reference("sensor");
    assert_eq!(
        sensor_visibility
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap_err()
            .message(),
        "SensorReference was added in OSC V1.2"
    );
    let _ = td;
}

#[test]
fn traffic_actions_switch_between_definitions_and_distributions() {
    let position = position();
    let definition_source = TrafficSourceAction::new(
        NumericValue::number(1.0),
        NumericValue::number(10.0),
        position.clone(),
        TrafficProvider::Definition(traffic_definition()),
        Some(NumericValue::number(10.0)),
        None,
    );
    assert!(
        definition_source
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap()
            .contains("velocity=\"10.0\"")
    );
    assert!(
        definition_source
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap()
            .contains("speed=\"10.0\"")
    );
    assert_eq!(
        definition_source
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "TrafficSourceAction with TrafficDefinition was deprecated in OSC 1.3"
    );
    let distribution_source = TrafficSourceAction::new(
        NumericValue::number(1.0),
        NumericValue::number(10.0),
        position,
        TrafficProvider::Distribution(traffic_distribution()),
        Some(NumericValue::number(10.0)),
        None,
    );
    assert_eq!(
        distribution_source
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "TrafficSourceAction with TrafficDistribution was first introduced in OSC 1.3"
    );
    assert!(
        distribution_source
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap()
            .contains("speed=\"10.0\"")
    );
}

#[test]
fn synchronize_light_animation_and_override_round_trip_variants() {
    let version = OpenScenarioVersion::latest();
    let sync = SynchronizeAction::new(
        "Ego",
        position(),
        position(),
        None,
        None,
        Some(FinalSpeed::Relative(RelativeSpeedToMaster::new(
            1.0,
            SpeedTargetValueType::delta(),
            Some(TargetDistanceSteadyState::new(5.0)),
        ))),
    );
    let xml = sync.to_xml(version).unwrap();
    assert_eq!(SynchronizeAction::parse_xml(&xml, version).unwrap(), sync);

    let light = LightStateAction::from_parts(
        LightType::UserDefined(UserDefinedLight::new("custom")),
        LightMode::flashing(),
        NumericValue::number(0.2),
        None,
        None,
        None,
        Some(Color::new(
            ColorType::blue(),
            sg_engine::xosc::ColorCMYK::new("0", "0", "1", "0"),
        )),
    );
    let xml = light.to_xml(version).unwrap();
    assert_eq!(LightStateAction::parse_xml(&xml, version).unwrap(), light);

    let animation = AnimationAction::new(
        AnimationType::PedestrianAnimation({
            let mut animation =
                PedestrianAnimation::new(Some(PedestrianMotionType::squatting()), None);
            animation.add_gesture(PedestrianGestureType::waving_left_arm());
            animation
        }),
        Some(NumericValue::number(1.0)),
        Some(true),
        None,
    );
    let xml = animation.to_xml(version).unwrap();
    assert_eq!(
        AnimationAction::parse_xml(&xml, version).unwrap(),
        animation
    );

    let mut overridden = OverrideControllerValueAction::new();
    overridden
        .set_throttle(
            true,
            NumericValue::number(1.0),
            Some(NumericValue::number(0.5)),
        )
        .set_brake(true, NumericValue::number(2.0), None, true)
        .set_clutch(true, NumericValue::number(1.0), None)
        .set_steering_wheel(
            true,
            NumericValue::number(1.0),
            None,
            Some(NumericValue::number(2.0)),
        )
        .set_parking_brake(false, NumericValue::number(0.0), None, false)
        .set_gear(false, GearValue::Automatic(AutomaticGearType::reverse()));
    let xml = overridden.to_xml(version).unwrap();
    assert_eq!(
        OverrideControllerValueAction::parse_xml(&xml, version).unwrap(),
        overridden
    );
}

#[test]
fn route_and_trajectory_position_warnings_flow_through_actions() {
    let version = OpenScenarioVersion::new(1, 2);
    let mut route = route();
    route.add_parameter(Parameter::new(
        "legacy",
        sg_engine::xosc::ParameterType::integer(),
        "1",
    ));
    let action = AssignRouteAction::new(RouteRef::route(route));
    let (_, warnings) = action.to_xml_with_warnings(version).unwrap();
    assert_eq!(warnings.len(), 1);
}

#[test]
fn matches_the_original_python_xml_for_rich_action_families() {
    let version = OpenScenarioVersion::latest();

    let relative_lane = RelativeLaneChangeAction::new(
        sg_engine::xosc::IntegerValue::number(-1),
        "Ego",
        transition(),
        Some(NumericValue::number(0.2)),
        Some(LaneLayerType::temporary()),
    );
    assert_eq!(
        compact_xml(&relative_lane.to_xml(version).unwrap()),
        compact_xml(
            "<PrivateAction><LateralAction><LaneChangeAction \
             targetLaneOffset=\"0.2\"><LaneChangeActionDynamics \
             dynamicsShape=\"step\" value=\"1.0\" dynamicsDimension=\"rate\" />\
             <LaneChangeTarget><RelativeTargetLane value=\"-1\" entityRef=\"Ego\" \
             layer=\"temporary\" /></LaneChangeTarget></LaneChangeAction>\
             </LateralAction></PrivateAction>"
        )
    );

    let follow = sg_engine::xosc::actions::FollowTrajectoryAction::with_timing(
        TrajectoryRef::trajectory(trajectory()),
        FollowingMode::position(),
        Some(ReferenceContext::absolute()),
        Some(NumericValue::number(4.0)),
        Some(NumericValue::number(3.0)),
        None,
    )
    .unwrap();
    assert_eq!(
        compact_xml(&follow.to_xml(version).unwrap()),
        compact_xml(
            "<PrivateAction><RoutingAction><FollowTrajectoryAction>\
             <TrajectoryRef><Trajectory name=\"trajectory\" closed=\"false\">\
             <Shape><Clothoid curvature=\"0.1\" curvaturePrime=\"0.01\" \
             length=\"10.0\"><Position><WorldPosition x=\"1.0\" y=\"2.0\" />\
             </Position></Clothoid></Shape></Trajectory></TrajectoryRef>\
             <TimeReference><Timing domainAbsoluteRelative=\"absolute\" \
             scale=\"4.0\" offset=\"3.0\" /></TimeReference>\
             <TrajectoryFollowingMode followingMode=\"position\" />\
             </FollowTrajectoryAction></RoutingAction></PrivateAction>"
        )
    );
    assert!(
        follow
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap()
            .contains("<FollowTrajectoryAction><Trajectory name=\"trajectory\"")
    );

    let mut controller = Controller::new("mycontroller");
    controller.add_property("mything", "2");
    let object_controller = ObjectController::new(
        "my_obj_controller",
        ObjectControllerSource::Controller(controller),
    );
    let mut override_action = OverrideControllerValueAction::new();
    override_action
        .set_brake(true, NumericValue::number(2.0), None, false)
        .set_throttle(false, NumericValue::number(0.0), None)
        .set_clutch(true, NumericValue::number(1.0), None)
        .set_parking_brake(false, NumericValue::number(1.0), None, false)
        .set_steering_wheel(true, NumericValue::number(1.0), None, None)
        .set_gear(false, GearValue::Manual(NumericValue::number(0.0)));
    let controller_action = ControllerAction::new(
        Some(AssignControllerAction::new(
            AssignableController::ObjectController(object_controller),
        )),
        Some(override_action),
        Some(ActivateControllerAction::new(
            Some(true),
            Some(false),
            None,
            None,
            None,
        )),
    );
    let xml = controller_action.to_xml(version).unwrap();
    assert!(xml.starts_with(
        "<PrivateAction><ControllerAction><ActivateControllerAction \
         lateral=\"true\" longitudinal=\"false\"/>"
    ));
    assert!(xml.contains(
        "<OverrideControllerValueAction><Throttle active=\"false\" \
         value=\"0.0\"/><Brake active=\"true\"><BrakePercent \
         value=\"2.0\"/></Brake>"
    ));
    assert!(xml.ends_with("</AssignControllerAction></ControllerAction></PrivateAction>"));

    let synchronize = SynchronizeAction::new(
        "Ego",
        position(),
        position(),
        Some(NumericValue::number(2.0)),
        Some(NumericValue::number(1.0)),
        Some(FinalSpeed::Absolute(AbsoluteSpeed::new(
            "5",
            Some(TargetTimeSteadyState::new("2")),
        ))),
    );
    assert_eq!(
        compact_xml(&synchronize.to_xml(version).unwrap()),
        compact_xml(
            "<PrivateAction><SynchronizeAction masterEntityRef=\"Ego\" \
             targetToleranceMaster=\"2.0\" targetTolerance=\"1.0\">\
             <TargetPositionMaster><WorldPosition x=\"1.0\" y=\"2.0\" />\
             </TargetPositionMaster><TargetPosition><WorldPosition \
             x=\"1.0\" y=\"2.0\" /></TargetPosition><FinalSpeed>\
             <AbsoluteSpeed value=\"5\"><TargetTimeSteadyState time=\"2\" />\
             </AbsoluteSpeed></FinalSpeed></SynchronizeAction></PrivateAction>"
        )
    );

    let light = LightStateAction::from_parts(
        LightType::Vehicle(VehicleLightType::brake_lights()),
        LightMode::on(),
        NumericValue::number(0.1),
        None,
        None,
        None,
        Some(Color::new(ColorType::black(), ColorRGB::new(0, 0, 0))),
    );
    assert_eq!(
        compact_xml(&light.to_xml(version).unwrap()),
        compact_xml(
            "<PrivateAction><AppearanceAction><LightStateAction \
             transitionTime=\"0.1\"><LightState mode=\"on\"><Color \
             colorType=\"black\"><ColorRgb red=\"0\" green=\"0\" blue=\"0\" />\
             </Color></LightState><LightType><VehicleLight \
             vehicleLightType=\"brakeLights\" /></LightType>\
             </LightStateAction></AppearanceAction></PrivateAction>"
        )
    );

    let animation = AnimationAction::new(
        AnimationType::PedestrianAnimation(PedestrianAnimation::new(
            Some(PedestrianMotionType::squatting()),
            None,
        )),
        Some(NumericValue::number(1.0)),
        Some(false),
        Some(NumericValue::number(1.0)),
    );
    assert_eq!(
        compact_xml(&animation.to_xml(version).unwrap()),
        compact_xml(
            "<PrivateAction><AppearanceAction><AnimationAction \
             animationDuration=\"1.0\" loop=\"false\"><AnimationType>\
             <PedestrianAnimation motion=\"squatting\" \
             userDefinedPedestrianAnimation=\"None\" /></AnimationType>\
             <AnimationState state=\"1.0\" /></AnimationAction>\
             </AppearanceAction></PrivateAction>"
        )
    );

    let swarm = TrafficSwarmAction::new(
        NumericValue::number(10.0),
        NumericValue::number(20.0),
        NumericValue::number(10.0),
        NumericValue::number(2.0),
        10,
        "Ego",
        TrafficProvider::Distribution(traffic_distribution()),
        Some(TrafficSwarmVelocity::Range(sg_engine::xosc::Range::new(
            NumericValue::number(1.0),
            NumericValue::number(2.0),
        ))),
        None,
        Some(DirectionOfTravelDistribution::new(
            NumericValue::number(0.5),
            NumericValue::number(0.5),
        )),
    );
    let xml = swarm.to_xml(version).unwrap();
    assert!(xml.contains(
        "<CentralObject entityRef=\"Ego\"/><InitialSpeedRange \
         lowerLimit=\"1.0\" upperLimit=\"2.0\"/>\
         <DirectionOfTravelDistribution opposite=\"0.5\" same=\"0.5\"/>"
    ));
}

#[test]
fn matches_python_cross_type_equality_and_legacy_rules() {
    let controller_a = ObjectController::new(
        "same-name",
        ObjectControllerSource::Controller(Controller::new("a")),
    );
    let controller_b = ObjectController::new(
        "same-name",
        ObjectControllerSource::CatalogReference(catalog_reference()),
    );
    assert_eq!(controller_a, controller_b);

    let assign_a =
        AssignControllerAction::new(AssignableController::CatalogReference(catalog_reference()));
    let assign_b = assign_a.clone().with_activation(false, false, true, true);
    assert_eq!(assign_a, assign_b);

    let sink_a = TrafficSinkAction::new(
        NumericValue::number(10.0),
        position(),
        None,
        Some(NumericValue::number(1.0)),
        Some("a".to_owned()),
    );
    let sink_b = TrafficSinkAction::new(
        NumericValue::number(10.0),
        position(),
        None,
        Some(NumericValue::number(1.0)),
        Some("b".to_owned()),
    );
    assert_eq!(sink_a, sink_b);

    let swarm_a = TrafficSwarmAction::new(
        NumericValue::number(10.0),
        NumericValue::number(20.0),
        NumericValue::number(5.0),
        NumericValue::number(1.0),
        4,
        "Ego",
        TrafficProvider::Definition(traffic_definition()),
        Some(TrafficSwarmVelocity::Value(NumericValue::number(1.0))),
        Some("a".to_owned()),
        None,
    );
    let swarm_b = TrafficSwarmAction::new(
        NumericValue::number(10.0),
        NumericValue::number(20.0),
        NumericValue::number(5.0),
        NumericValue::number(1.0),
        4,
        "Ego",
        TrafficProvider::Definition(traffic_definition()),
        Some(TrafficSwarmVelocity::Value(NumericValue::number(1.0))),
        Some("b".to_owned()),
        None,
    );
    assert_eq!(swarm_a, swarm_b);
    assert!(
        swarm_a
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap()
            .contains("velocity=\"1.0\"")
    );
    assert_eq!(
        swarm_a
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "Range for TrafficSwarmAction was introduced in OSC V1.2, \
         velocity should not be used anymore."
    );
    assert_eq!(
        swarm_a
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "TrafficSourceAction with TrafficDefinition was depricated in OSC 1.3"
    );

    let mut override_action = OverrideControllerValueAction::new();
    override_action.set_gear(false, GearValue::Manual(NumericValue::number(0.0)));
    let v1_xml = override_action
        .to_xml(OpenScenarioVersion::new(1, 1))
        .unwrap();
    assert!(v1_xml.contains("<Gear active=\"false\" number=\"0\"/>"));
    assert!(!v1_xml.contains("ManualGear"));
    let empty_override = OverrideControllerValueAction::new();
    let controller_action = ControllerAction::new(
        Some(AssignControllerAction::new(
            AssignableController::CatalogReference(catalog_reference()),
        )),
        Some(empty_override),
        None,
    );
    assert_eq!(
        controller_action
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .detail(),
        Some(&ErrorDetail::NamedException {
            class_name: "NoActionsDefinedError".to_owned(),
        })
    );
    let mut populated_override = OverrideControllerValueAction::new();
    populated_override.set_throttle(false, NumericValue::number(0.0), None);
    let controller_action = ControllerAction::new(
        Some(AssignControllerAction::new(
            AssignableController::CatalogReference(catalog_reference()),
        )),
        Some(populated_override),
        None,
    );
    assert!(
        controller_action
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap()
            .contains("<AssignControllerAction>")
    );

    let activate = ActivateControllerAction::new(
        Some(true),
        Some(false),
        None,
        None,
        Some("controller".to_owned()),
    );
    assert!(
        activate
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap()
            .contains("controllerRef=\"controller\"")
    );
    assert!(
        activate
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap()
            .contains("objectControllerRef=\"controller\"")
    );
}
