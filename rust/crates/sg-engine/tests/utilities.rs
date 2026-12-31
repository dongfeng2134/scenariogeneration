use sg_engine::ErrorCode;
use sg_engine::xosc::actions::{LightMode, PedestrianMotionType, VehicleComponentType};
use sg_engine::xosc::{
    AbsoluteSpeed, AnimationFile, AnimationType, CatalogFile, CloudState, Color, ColorRGB,
    ColorType, ComponentAnimation, DirectionOfTravelDistribution, Environment, FinalSpeed, Fog,
    FractionalCloudCover, LightState, Monitor, MonitorDeclarations, NumericValue,
    OpenScenarioVersion, PedestrianAnimation, PedestrianGestureType, Precipitation,
    PrecipitationType, RoadCondition, SteadyState, Sun, TargetTimeSteadyState, TimeOfDay,
    VehicleComponent, Weather, Wetness, Wind,
};

const V14: OpenScenarioVersion = OpenScenarioVersion::new(1, 4);

#[test]
fn public_environment_api_round_trips() {
    let weather = Weather::new()
        .with_cloud_cover(FractionalCloudCover::seven_oktas())
        .with_temperature(20)
        .with_atmospheric_pressure(100)
        .with_sun(Sun::new(1, 2, 3))
        .with_fog(Fog::new(100, None))
        .with_precipitation(Precipitation::new(
            PrecipitationType::rain(),
            NumericValue::number(3.0),
        ))
        .with_wind(Wind::new(1, 2));
    let environment = Environment::new(
        "env",
        Some(TimeOfDay::new(true, 2020, 10, 1, 18, 30, 30)),
        Some(weather),
        Some(RoadCondition::new(
            NumericValue::number(1.0),
            None,
            Some(Wetness::wet_with_puddles()),
        )),
        None,
    );
    let xml = environment.to_xml(V14).unwrap();
    assert!(xml.contains("<Environment name=\"env\">"));
    assert!(xml.contains("fractionalCloudCover=\"sevenOktas\""));
    assert_eq!(Environment::parse_xml(&xml, V14).unwrap(), environment);
}

#[test]
fn public_color_light_and_speed_api_round_trips() {
    let color = Color::new(ColorType::red(), ColorRGB::new(0.1, 0.2, 0.3));
    assert_eq!(
        Color::parse_xml(&color.to_xml(V14).unwrap(), V14).unwrap(),
        color
    );

    let light = LightState::new(
        LightMode::flashing(),
        Some(color),
        Some(NumericValue::number(2.0)),
        None,
        None,
    );
    assert_eq!(
        LightState::parse_xml(&light.to_xml(V14).unwrap(), V14).unwrap(),
        light
    );

    let final_speed = FinalSpeed::Absolute(AbsoluteSpeed::new(
        5,
        Some(SteadyState::Time(TargetTimeSteadyState::new(2))),
    ));
    let speed_xml = final_speed.to_xml(V14).unwrap();
    assert_eq!(FinalSpeed::parse_xml(&speed_xml, V14).unwrap(), final_speed);
}

#[test]
fn public_animation_and_monitor_api_round_trips() {
    let file = AnimationType::AnimationFile(AnimationFile::new(
        "vehicle.osgb",
        Some(NumericValue::number(0.5)),
    ));
    assert_eq!(
        AnimationType::parse_xml(&file.to_xml(V14).unwrap(), V14).unwrap(),
        file
    );

    let direction =
        DirectionOfTravelDistribution::new(NumericValue::number(0.4), NumericValue::number(0.6));
    assert_eq!(
        DirectionOfTravelDistribution::parse_xml(&direction.to_xml(V14).unwrap(), V14).unwrap(),
        direction
    );

    let component = ComponentAnimation::new(VehicleComponent::new(
        VehicleComponentType::door_front_right(),
    ));
    assert_eq!(
        ComponentAnimation::parse_xml(&component.to_xml(V14).unwrap(), V14).unwrap(),
        component
    );

    let mut pedestrian = PedestrianAnimation::new(Some(PedestrianMotionType::walking()), None);
    pedestrian.add_gesture(PedestrianGestureType::waving_right_arm());
    assert_eq!(
        PedestrianAnimation::parse_xml(&pedestrian.to_xml(V14).unwrap(), V14).unwrap(),
        pedestrian
    );

    let mut declarations = MonitorDeclarations::new();
    declarations.add_monitor(Monitor::new("monitor", true));
    assert_eq!(
        MonitorDeclarations::parse_xml(&declarations.to_xml(V14).unwrap(), V14).unwrap(),
        declarations
    );
    assert_eq!(
        declarations
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .code(),
        ErrorCode::VersionFeature
    );
}

#[test]
fn catalog_file_round_trips_public_xml() {
    let directory =
        std::env::temp_dir().join(format!("sg-rust-utility-catalog-{}", std::process::id()));
    let path = directory.join("catalog.xosc");
    let mut file = CatalogFile::new().with_version(V14).with_prettyprint(false);
    file.create_catalog(&path, "EnvironmentCatalog", "catalog", "author")
        .unwrap();
    file.add_xml_to_catalog("<Environment name=\"env\"/>".to_owned(), V14)
        .unwrap();
    file.dump().unwrap();

    let mut reopened = CatalogFile::new();
    reopened.open_catalog(&path).unwrap();
    assert_eq!(reopened.catalog_name(), Some("EnvironmentCatalog"));
    assert!(
        reopened
            .to_xml()
            .unwrap()
            .contains("<Environment name=\"env\"/>")
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn unexpected_cloud_state_switch_is_explicit() {
    let weather = Weather::new().with_cloud_cover(CloudState::rainy());
    assert_eq!(
        weather
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "Cloudstate is replaced with FractionalCloudCover for OSC versions > 1.1"
    );
}
