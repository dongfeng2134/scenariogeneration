use sg_engine::xosc::{
    Clothoid, ClothoidSpline, ClothoidSplineSegment, ControlPoint, GeoPosition, LaneLayerType,
    LanePosition, Motion, NumericValue, Nurbs, Orientation, Parameter, ParameterType, Polygon,
    Polyline, Position, RelativeLanePosition, RoadCursor, RoadRange, Route,
    RoutePositionInLaneCoordinates, RoutePositionInRoadCoordinates, RoutePositionOfCurrentEntity,
    RouteStrategy, Trajectory, TrajectoryPosition, TrajectoryShape, Waypoint, WorldPosition,
};
use sg_engine::{ErrorCode, xosc::OpenScenarioVersion};

fn world(x: f64) -> WorldPosition {
    WorldPosition::new(
        NumericValue::number(x),
        NumericValue::number(0.0),
        None,
        None,
        None,
        None,
    )
}

fn make_route() -> Route {
    let mut route = Route::new("route", false);
    route.add_waypoint(world(0.0).into_position(), RouteStrategy::shortest());
    route.add_waypoint(world(10.0).into_position(), RouteStrategy::shortest());
    route
}

trait IntoPosition {
    fn into_position(self) -> Position;
}

impl IntoPosition for WorldPosition {
    fn into_position(self) -> Position {
        Position::World(self)
    }
}

#[test]
fn serializes_world_and_relative_positions_like_the_python_api() {
    assert_eq!(
        Position::World(world(1.0))
            .to_xml("Position", OpenScenarioVersion::latest())
            .unwrap(),
        "<Position><WorldPosition x=\"1.0\" y=\"0.0\"/></Position>"
    );
    let position = Position::RelativeLane(
        RelativeLanePosition::new(
            "1",
            "Ego",
            NumericValue::number(0.0),
            Some(NumericValue::number(1.0)),
            None,
            Orientation::default(),
        )
        .unwrap(),
    );
    let xml = position
        .to_xml("Position", OpenScenarioVersion::latest())
        .unwrap();
    assert_eq!(
        xml,
        "<Position><RelativeLanePosition entityRef=\"Ego\" ds=\"1.0\" \
         offset=\"0.0\" dLane=\"1\"/></Position>"
    );
    assert_eq!(
        Position::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        position
    );
}

#[test]
fn preserves_geo_and_lane_version_switches() {
    let geo = GeoPosition::new(
        NumericValue::number(52.1),
        NumericValue::number(13.4),
        Some(NumericValue::number(100.0)),
        Orientation::default(),
        Some("2".to_owned()),
    );
    assert_eq!(
        geo.to_xml("Position", OpenScenarioVersion::new(1, 1))
            .unwrap(),
        "<Position><GeoPosition longitude=\"13.4\" latitude=\"52.1\" \
         height=\"100.0\"><Orientation/></GeoPosition></Position>"
    );
    assert_eq!(
        geo.to_xml("Position", OpenScenarioVersion::new(1, 3))
            .unwrap(),
        "<Position><GeoPosition longitudeDeg=\"13.4\" latitudeDeg=\"52.1\" \
         altitude=\"100.0\" verticalRoadSelection=\"2\">\
         <Orientation/></GeoPosition></Position>"
    );
    assert_eq!(
        geo.to_xml("Position", OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .code(),
        ErrorCode::VersionFeature
    );

    let lane = LanePosition::new(
        NumericValue::number(1.0),
        NumericValue::number(2.0),
        "1",
        "2",
        Orientation::default(),
        Some(LaneLayerType::temporary()),
    );
    assert_eq!(
        lane.to_xml("Position", OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "Lane layers require OpenSCENARIO 1.4"
    );
    assert!(
        lane.to_xml("Position", OpenScenarioVersion::latest())
            .unwrap()
            .contains("layer=\"temporary\"")
    );
}

#[test]
fn enforces_relative_lane_and_motion_constraints() {
    assert_eq!(
        RelativeLanePosition::new(
            "1",
            "Ego",
            NumericValue::number(0.0),
            None,
            None,
            Orientation::default(),
        )
        .unwrap_err()
        .detail(),
        Some(&sg_engine::ErrorDetail::NamedException {
            class_name: "NotEnoughInputArguments".to_owned()
        })
    );
    assert_eq!(
        Motion::new(None, None).unwrap_err().message(),
        "Motion needs a speed or an acceleration"
    );
    let motion = Motion::new(Some(NumericValue::number(0.0)), None).unwrap();
    let polyline = Polyline::new(
        vec![NumericValue::number(0.0), NumericValue::number(2.0)],
        vec![Position::World(world(0.0)), Position::World(world(10.0))],
        Some(vec![Some(motion), None]),
    )
    .unwrap();
    assert_eq!(
        TrajectoryShape::Polyline(polyline.clone())
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "Motion requires OpenSCENARIO 1.4"
    );
    assert_eq!(
        TrajectoryShape::Polyline(polyline)
            .to_xml(OpenScenarioVersion::latest())
            .unwrap(),
        "<Shape><Polyline><Vertex time=\"0.0\"><Position>\
         <WorldPosition x=\"0.0\" y=\"0.0\"/></Position>\
         <Motion speed_longitudinal=\"0.0\"/></Vertex>\
         <Vertex time=\"2.0\"><Position><WorldPosition x=\"10.0\" y=\"0.0\"/>\
         </Position></Vertex></Polyline></Shape>"
    );
}

#[test]
fn parses_routes_trajectories_and_route_positions() {
    let mut route = make_route();
    route.add_parameter(Parameter::new("legacy", ParameterType::integer(), "1"));
    let (route_xml, warnings) = route
        .to_xml_with_warnings(OpenScenarioVersion::new(1, 2))
        .unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(
        route_xml.starts_with("<Route name=\"route\" closed=\"false\"><ParameterDeclarations>")
    );
    assert_eq!(
        Route::parse_xml(&route_xml, OpenScenarioVersion::new(1, 2)).unwrap(),
        route
    );

    let route = make_route();
    let route_position = RoutePositionInRoadCoordinates::new(
        sg_engine::xosc::RouteRef::route(route.clone()),
        NumericValue::number(1.0),
        NumericValue::number(3.0),
        Orientation::default(),
    );
    let xml = route_position
        .to_xml("Position", OpenScenarioVersion::latest())
        .unwrap();
    assert_eq!(
        RoutePositionInRoadCoordinates::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        route_position
    );
    assert_eq!(
        Position::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        Position::RouteRoad(route_position)
    );

    let trajectory = Trajectory::new("traj", false);
    let trajectory_position = TrajectoryPosition::new(
        sg_engine::xosc::TrajectoryRef::trajectory(trajectory),
        NumericValue::number(10.0),
        None,
        Orientation::default(),
    );
    assert_eq!(
        trajectory_position
            .to_xml("Position", OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .message(),
        "TrajectoryPosition was introduced in OpenSCENARIO V1.1"
    );
}

#[test]
fn handles_shapes_polygons_and_road_ranges() {
    let control_points = (1..=3)
        .map(|index| {
            ControlPoint::new(
                Position::World(world(index as f64)),
                Some(NumericValue::number(index as f64)),
                Some(NumericValue::number(index as f64 / 10.0)),
            )
        })
        .collect::<Vec<_>>();
    let mut nurbs = Nurbs::new(2);
    for point in control_points {
        nurbs.add_control_point(point);
    }
    nurbs.add_knots(vec![
        "5".to_owned(),
        "4".to_owned(),
        "3".to_owned(),
        "2".to_owned(),
        "1".to_owned(),
    ]);
    let xml = nurbs.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert_eq!(
        nurbs,
        Nurbs::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap()
    );

    let polygon = Polygon::new(vec![
        Position::World(world(0.0)),
        Position::World(world(1.0)),
        Position::World(world(2.0)),
    ])
    .unwrap();
    assert_eq!(
        Polygon::parse_xml(
            &polygon.to_xml(OpenScenarioVersion::new(1, 3)).unwrap(),
            OpenScenarioVersion::new(1, 3)
        )
        .unwrap(),
        polygon
    );
    assert_eq!(
        polygon
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "Polygon was introduced in OpenSCENARIO V1.3"
    );

    let range = RoadRange::new(
        Some(NumericValue::number(10.0)),
        vec![
            RoadCursor::new("0", "0.0", Vec::new()),
            RoadCursor::new("1", "10.0", vec!["1".to_owned()]),
        ],
    );
    assert_eq!(
        RoadRange::parse_xml(&range.to_xml(OpenScenarioVersion::new(1, 3)).unwrap()).unwrap(),
        range
    );
}

#[test]
fn supports_clothoid_and_clothoid_spline_shapes() {
    let clothoid = Clothoid::new(
        NumericValue::number(1.0),
        NumericValue::number(0.1),
        NumericValue::number(10.0),
        Position::World(world(0.0)),
        Some(NumericValue::number(0.0)),
        Some(NumericValue::number(1.0)),
    )
    .unwrap();
    assert!(
        clothoid
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap()
            .contains("curvatureDot=\"0.1\"")
    );
    assert_eq!(
        Clothoid::parse_xml(
            &clothoid.to_xml(OpenScenarioVersion::latest()).unwrap(),
            OpenScenarioVersion::latest()
        )
        .unwrap(),
        clothoid
    );

    let segment = ClothoidSplineSegment::new(
        NumericValue::number(0.0),
        NumericValue::number(0.1),
        NumericValue::number(50.0),
        Some(NumericValue::number(0.0)),
        Some(NumericValue::number(0.0)),
        vec![Position::World(world(0.0))],
    )
    .unwrap();
    let spline = ClothoidSpline::new(vec![segment], Some(NumericValue::number(5.0)));
    assert_eq!(
        ClothoidSpline::parse_xml(
            &spline.to_xml(OpenScenarioVersion::new(1, 3)).unwrap(),
            OpenScenarioVersion::new(1, 3)
        )
        .unwrap(),
        spline
    );
    assert_eq!(
        spline
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "ClothoidSpline was introduced in OpenSCENARIO V1.3"
    );
}

#[test]
fn waypoint_and_route_position_variants_round_trip() {
    let waypoint = Waypoint::new(Position::World(world(1.0)), RouteStrategy::fastest());
    assert_eq!(
        Waypoint::parse_xml(
            &waypoint.to_xml(OpenScenarioVersion::latest()).unwrap(),
            OpenScenarioVersion::latest()
        )
        .unwrap(),
        waypoint
    );
    let route = make_route();
    let current = RoutePositionOfCurrentEntity::new(
        sg_engine::xosc::RouteRef::route(route.clone()),
        "Ego",
        Orientation::default(),
    );
    let lane = RoutePositionInLaneCoordinates::new(
        sg_engine::xosc::RouteRef::route(route),
        NumericValue::number(1.0),
        sg_engine::xosc::IntegerValue::number(-1),
        NumericValue::number(2.0),
        Orientation::default(),
    );
    for position in [Position::RouteCurrent(current), Position::RouteLane(lane)] {
        let xml = position
            .to_xml("Position", OpenScenarioVersion::latest())
            .unwrap();
        assert_eq!(
            Position::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
            position
        );
    }
}

#[test]
fn route_parameters_surface_warnings_during_serialization() {
    let mut route = make_route();
    route.add_parameter(Parameter::new("legacy", ParameterType::integer(), "1"));
    let (_, warnings) = route
        .to_xml_with_warnings(OpenScenarioVersion::new(1, 2))
        .unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(
        warnings[0].message(),
        "ParameterType.integer is not part of OpenSCENARIO V1.2, \
         was deprecated in V1.1 and replaced with: int"
    );
}
