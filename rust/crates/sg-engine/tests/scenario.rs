use sg_engine::ErrorCode;
use sg_engine::xosc::{
    Catalog, Entities, FileHeader, Init, Monitor, MonitorDeclarations, NumericValue,
    OpenScenarioVersion, ParameterDeclarations, ParameterType, Position, RoadNetwork, Scenario,
    StoryBoard, Variable, VariableDeclarations, WorldPosition,
};

const DATE: &str = "2026-12-29T12:34:56.789000";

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

#[test]
fn scenario_round_trips_a_complete_document() {
    let header = FileHeader::new("Mandolin", "my scenario", OpenScenarioVersion::new(1, 4))
        .with_creation_date(DATE);
    let mut variables = VariableDeclarations::new();
    variables.add_variable(Variable::new("v_test", ParameterType::int(), "7"));
    let mut monitors = MonitorDeclarations::new();
    monitors.add_monitor(Monitor::new("monitor", true));
    let mut catalog = Catalog::new();
    catalog
        .add_catalog("VehicleCatalog", "Catalogs/VehicleCatalogs")
        .unwrap();
    let road_network = RoadNetwork::new(Some("road.xodr"), None::<String>);
    let storyboard = StoryBoard::new(Init::new(), None).unwrap();
    let scenario = Scenario::new(
        header,
        ParameterDeclarations::new(),
        Entities::new(),
        storyboard,
        road_network,
        catalog,
        Some(variables),
        Some(monitors),
    )
    .unwrap();

    let xml = scenario.to_xml(OpenScenarioVersion::new(1, 4)).unwrap();
    assert!(xml.starts_with(
        "<OpenSCENARIO xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xsi:noNamespaceSchemaLocation=\"OpenScenario.xsd\"><FileHeader"
    ));
    let variable_index = xml.find("<VariableDeclarations>").unwrap();
    let monitor_index = xml.find("<MonitorDeclarations>").unwrap();
    let catalog_index = xml.find("<CatalogLocations>").unwrap();
    assert!(variable_index < monitor_index && monitor_index < catalog_index);
    assert!(xml.find("<RoadNetwork>").unwrap() < xml.find("<Entities").unwrap());
    assert!(xml.find("<Entities").unwrap() < xml.find("<Storyboard>").unwrap());
    assert_eq!(Scenario::parse_xml(&xml).unwrap(), scenario);
}

#[test]
fn road_network_validates_used_area() {
    let mut network = RoadNetwork::new(Some("road.xodr"), Some("scene.obj"));
    network.add_used_area_position(Position::World(world(0.0)));
    assert_eq!(
        network
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "To use \"usedArea\" more than 1 used_area_position is needed."
    );
    network.add_used_area_position(Position::World(world(1.0)));
    assert_eq!(
        network
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .code(),
        ErrorCode::VersionFeature
    );
    let xml = network.to_xml(OpenScenarioVersion::new(1, 1)).unwrap();
    assert!(xml.contains("<UsedArea><Position>"));
    assert_eq!(
        RoadNetwork::parse_xml(&xml, OpenScenarioVersion::new(1, 1)).unwrap(),
        network
    );
}

#[test]
fn scenario_rejects_unsupported_versions() {
    let header = FileHeader::new("Ada", "Future", OpenScenarioVersion::new(1, 5));
    let error = Scenario::new(
        header,
        ParameterDeclarations::new(),
        Entities::new(),
        StoryBoard::new(Init::new(), None).unwrap(),
        RoadNetwork::default(),
        Catalog::new(),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code(), ErrorCode::VersionFeature);
    assert_eq!(
        error.message(),
        "OpenSCENARIO V1.5 is not supported. Max supported version is V1.4."
    );
}
