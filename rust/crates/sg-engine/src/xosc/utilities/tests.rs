use crate::ErrorCode;
use crate::xosc::NumericValue;
use crate::xosc::OpenScenarioVersion;
use crate::xosc::actions::{
    LightMode, PedestrianMotionType, SpeedTargetValueType, VehicleComponentType,
};
use crate::xosc::utilities::{
    AnimationFile, AnimationType, CatalogFile, CloudCover, Color, ColorCMYK, ColorRGB, ColorType,
    ComponentAnimation, DirectionOfTravelDistribution, Environment, FinalSpeed, Fog,
    FractionalCloudCover, LightState, Monitor, MonitorDeclarations, PedestrianAnimation,
    PedestrianGestureType, Precipitation, PrecipitationType, RelativeSpeedToMaster, RoadCondition,
    SteadyState, Sun, TargetDistanceSteadyState, TargetTimeSteadyState, TimeOfDay,
    UserDefinedAnimation, UserDefinedComponent, UserDefinedLight, VehicleComponent, Weather,
    Wetness, Wind,
};

fn latest() -> OpenScenarioVersion {
    OpenScenarioVersion::latest()
}

fn expected(xml: &str) -> String {
    xml.replace(" />", "/>")
}

#[test]
fn environment_round_trips_like_python() {
    let time = TimeOfDay::new(true, 2020, 10, 1, 18, 30, 30);
    assert_eq!(
        time.to_xml(latest()).unwrap(),
        r#"<TimeOfDay animation="true" dateTime="2020-10-01T18:30:30"/>"#
    );
    let fog = Fog::new(
        100,
        Some(crate::xosc::BoundingBox::new(
            crate::xosc::Center::new(
                NumericValue::number(4.0),
                NumericValue::number(5.0),
                NumericValue::number(6.0),
            ),
            crate::xosc::Dimensions::new(
                NumericValue::number(1.0),
                NumericValue::number(2.0),
                NumericValue::number(3.0),
            ),
        )),
    );
    let sun = Sun::new(1, 2, 3);
    let precipitation = Precipitation::new(PrecipitationType::rain(), NumericValue::number(3.0));
    let wind = Wind::new(1, 2);
    let weather = Weather::new()
        .with_cloud_cover(FractionalCloudCover::seven_oktas())
        .with_temperature(20)
        .with_atmospheric_pressure(100)
        .with_sun(sun)
        .with_fog(fog)
        .with_precipitation(precipitation)
        .with_wind(wind)
        .with_dome_image("sky.jpg", Some(NumericValue::number(0.5)));
    assert_eq!(
        weather.to_xml(latest()).unwrap(),
        expected(concat!(
            r#"<Weather fractionalCloudCover="sevenOktas" temperature="20" "#,
            r#"atmosphericPressure="100">"#,
            r#"<Sun azimuth="2" illuminance="1" elevation="3" />"#,
            r#"<Fog visualRange="100"><BoundingBox><Center x="4.0" y="5.0" z="6.0" />"#,
            r#"<Dimensions width="1.0" length="2.0" height="3.0" /></BoundingBox></Fog>"#,
            r#"<Precipitation precipitationType="rain" precipitationIntensity="3.0" />"#,
            r#"<Wind direction="1" speed="2" />"#,
            r#"<DomeImage azimuthOffset="0.5"><DomeFile filepath="sky.jpg" />"#,
            r#"</DomeImage></Weather>"#
        ))
    );
    let road_condition = RoadCondition::new(
        NumericValue::number(1.0),
        None,
        Some(Wetness::wet_with_puddles()),
    );
    let environment = Environment::new("e", Some(time), Some(weather), Some(road_condition), None);
    let xml = environment.to_xml(latest()).unwrap();
    assert_eq!(Environment::parse_xml(&xml, latest()).unwrap(), environment);
}

#[test]
fn weather_enforces_cloud_and_version_rules() {
    let weather = Weather::new().with_cloud_cover(CloudCover::CloudState(
        crate::xosc::utilities::CloudState::free(),
    ));
    assert_eq!(
        weather
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .code(),
        ErrorCode::VersionFeature
    );
    assert_eq!(
        Weather::new()
            .with_cloud_cover(FractionalCloudCover::zero_oktas())
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap_err()
            .message(),
        "FractionalCloudCover was introduced in OSC 1.2"
    );
    assert_eq!(
        Weather::new()
            .with_cloud_cover(crate::xosc::utilities::CloudState::free())
            .with_sun(Sun::new(1, 1, 1))
            .with_fog(Fog::new(10, None))
            .with_precipitation(Precipitation::new(
                PrecipitationType::rain(),
                NumericValue::number(1.0),
            ))
            .with_wind(Wind::new(1, 2))
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .message(),
        "Wind was introduced in OSC 1.1"
    );
    let expression = Weather::new().with_cloud_cover_expression("$cloud");
    assert!(
        expression
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap()
            .contains("cloudState=\"$cloud\"")
    );
    let version_2_xml = expression.to_xml(OpenScenarioVersion::new(1, 2)).unwrap();
    assert!(version_2_xml.contains("fractionalCloudCover=\"$cloud\""));
    assert_eq!(
        Weather::parse_xml(&version_2_xml, OpenScenarioVersion::new(1, 2)).unwrap(),
        expression
    );

    assert_eq!(
        RoadCondition::new(
            NumericValue::number(1.0),
            None,
            Some(Wetness::wet_with_puddles()),
        )
        .to_xml(OpenScenarioVersion::new(1, 1))
        .unwrap_err()
        .code(),
        ErrorCode::VersionFeature
    );
}

#[test]
fn colors_lights_and_speeds_round_trip() {
    let rgb = ColorRGB::new(0.1, 0.2, 0.3);
    let color = Color::new(ColorType::red(), rgb);
    assert_eq!(
        color.to_xml(latest()).unwrap(),
        r#"<Color colorType="red"><ColorRgb red="0.1" green="0.2" blue="0.3"/></Color>"#
    );
    assert_eq!(
        Color::parse_xml(&color.to_xml(latest()).unwrap(), latest()).unwrap(),
        color
    );
    let cmyk = ColorCMYK::new(0.1, 0.2, 0.3, 0.4);
    assert_eq!(
        cmyk.to_xml(latest()).unwrap(),
        r#"<ColorCmyk cyan="0.1" magenta="0.2" yellow="0.3" key="0.4"/>"#
    );

    let light = LightState::new(
        LightMode::flashing(),
        Some(Color::new(ColorType::red(), ColorRGB::new(1, 0, 0))),
        Some(NumericValue::number(2.0)),
        None,
        None,
    );
    assert!(
        light
            .to_xml(latest())
            .unwrap()
            .contains("flashingOnDuration=\"0.5\"")
    );
    assert_eq!(
        LightState::parse_xml(&light.to_xml(latest()).unwrap(), latest()).unwrap(),
        light
    );
    let user_light = UserDefinedLight::new("x");
    assert_eq!(
        user_light.to_xml(latest()).unwrap(),
        r#"<UserDefinedLight userDefinedLightType="x"/>"#
    );

    let steady = SteadyState::Time(TargetTimeSteadyState::new(2));
    let absolute = crate::xosc::utilities::AbsoluteSpeed::new(5, Some(steady));
    assert_eq!(
        absolute.to_xml(latest()).unwrap(),
        r#"<FinalSpeed><AbsoluteSpeed value="5"><TargetTimeSteadyState time="2"/></AbsoluteSpeed></FinalSpeed>"#
    );
    let relative = RelativeSpeedToMaster::new(
        3,
        SpeedTargetValueType::factor(),
        Some(TargetDistanceSteadyState::new(4)),
    );
    let final_speed = FinalSpeed::Relative(relative);
    let xml = final_speed.to_xml(latest()).unwrap();
    assert_eq!(FinalSpeed::parse_xml(&xml, latest()).unwrap(), final_speed);

    assert_eq!(
        TargetTimeSteadyState::new(1)
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .message(),
        "TargetTimeSteadyState was introduced in OpenSCENARIO V1.1"
    );
    assert_eq!(
        Color::new(ColorType::red(), ColorRGB::default())
            .to_xml(OpenScenarioVersion::new(1, 1))
            .unwrap_err()
            .message(),
        "Color was introduced in OpenSCENARIO V1.2"
    );
}

#[test]
fn animation_and_monitor_types_round_trip() {
    let animation_file = AnimationFile::new("a.osgb", Some(NumericValue::number(0.5)));
    assert_eq!(
        animation_file.to_xml(latest()).unwrap(),
        r#"<AnimationFile timeOffset="0.5"><File filepath="a.osgb"/></AnimationFile>"#
    );
    let direction =
        DirectionOfTravelDistribution::new(NumericValue::number(0.4), NumericValue::number(0.6));
    assert_eq!(
        direction.to_xml(latest()).unwrap(),
        r#"<DirectionOfTravelDistribution opposite="0.4" same="0.6"/>"#
    );
    let user_animation = AnimationType::UserDefinedAnimation(UserDefinedAnimation::new("x"));
    assert_eq!(
        AnimationType::parse_xml(&user_animation.to_xml(latest()).unwrap(), latest()).unwrap(),
        user_animation
    );
    let component = ComponentAnimation::new(UserDefinedComponent::new("y"));
    assert_eq!(
        component.to_xml(latest()).unwrap(),
        r#"<ComponentAnimation><UserDefinedComponent userDefinedComponentType="y"/></ComponentAnimation>"#
    );
    let mut pedestrian = PedestrianAnimation::new(Some(PedestrianMotionType::walking()), None);
    pedestrian.add_gesture(PedestrianGestureType::waving_right_arm());
    let pedestrian_xml = pedestrian.to_xml(latest()).unwrap();
    assert!(pedestrian_xml.contains("motion=\"walking\""));
    assert_eq!(
        PedestrianAnimation::parse_xml(&pedestrian_xml, latest()).unwrap(),
        pedestrian
    );
    let vehicle_component = VehicleComponent::new(VehicleComponentType::door_front_right());
    assert!(
        vehicle_component
            .to_xml(latest())
            .unwrap()
            .contains("vehicleComponentType=\"doorFrontRight\"")
    );

    let monitor = Monitor::new("m", true);
    assert_eq!(
        monitor.to_xml(latest()).unwrap(),
        r#"<MonitorDeclaration name="m" value="true"/>"#
    );
    let mut declarations = MonitorDeclarations::new();
    declarations.add_monitor(monitor);
    assert_eq!(
        MonitorDeclarations::parse_xml(&declarations.to_xml(latest()).unwrap(), latest()).unwrap(),
        declarations
    );
    assert_eq!(
        MonitorDeclarations::new()
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "Monitors were introduced in OSC 1.3"
    );
}

#[test]
fn malformed_time_of_day_fails_without_panicking() {
    let xml = r#"<TimeOfDay animation="true" dateTime="2020-10-01T18:30:xx"/>"#;
    assert_eq!(
        TimeOfDay::parse_xml(xml, latest()).unwrap_err().code(),
        ErrorCode::Validation
    );
}

#[test]
fn catalog_file_creates_and_reopens_catalog() {
    let directory = std::env::temp_dir().join(format!("sg-rust-catalog-{}", std::process::id()));
    let path = directory.join("catalog.xosc");
    let mut catalog = CatalogFile::new()
        .with_version(OpenScenarioVersion::new(1, 4))
        .with_prettyprint(false);
    catalog
        .create_catalog(&path, "VehicleCatalog", "catalog", "author")
        .unwrap();
    catalog
        .add_xml_to_catalog(
            r#"<Vehicle name="car" vehicleCategory="car"/>"#.to_owned(),
            OpenScenarioVersion::new(1, 4),
        )
        .unwrap();
    catalog.dump().unwrap();

    let mut reopened = CatalogFile::new();
    reopened.open_catalog(&path).unwrap();
    assert_eq!(reopened.catalog_name(), Some("VehicleCatalog"));
    let xml = reopened.to_xml().unwrap();
    assert!(xml.contains(r#"<Vehicle name="car" vehicleCategory="car"/>"#));
    std::fs::remove_dir_all(directory).unwrap();
}
