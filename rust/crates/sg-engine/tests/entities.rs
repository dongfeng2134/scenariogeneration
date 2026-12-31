use sg_engine::xosc::{
    Axle, Axles, BoundingBox, Catalog, CatalogReference, Center, Controller, ControllerEntry,
    ControllerType, Dimensions, DynamicsConstraints, Entities, Entity, EntityMembers, EntityObject,
    EntityRef, ExternalObjectReference, HitchCoupler, MiscObject, MiscObjectCategory, NumericValue,
    ObjectType, OpenScenarioVersion, Parameter, ParameterType, Pedestrian, PedestrianCategory,
    Role, ScenarioObject, Vehicle, VehicleCategory, VehicleTrailer,
};
use sg_engine::{ErrorCode, ErrorDetail};

fn axle(front: bool) -> Axle {
    Axle::new(
        NumericValue::number(if front { 0.5 } else { 0.0 }),
        NumericValue::number(0.65),
        NumericValue::number(1.6),
        NumericValue::number(if front { 2.8 } else { 0.0 }),
        NumericValue::number(0.35),
    )
}

fn bounding_box() -> BoundingBox {
    BoundingBox::new(
        Center::new(
            NumericValue::number(1.5),
            NumericValue::number(0.0),
            NumericValue::number(0.2),
        ),
        Dimensions::new(
            NumericValue::number(2.0),
            NumericValue::number(5.0),
            NumericValue::number(1.5),
        ),
    )
}

#[test]
fn axle_serializes_python_float_and_expression_values() {
    let axle = Axle::new(
        NumericValue::number(1.0),
        NumericValue::number(1.0),
        NumericValue::number(2.0),
        NumericValue::expression("$position"),
        NumericValue::unset(),
    );
    assert_eq!(
        axle.to_xml().expect("axle must serialize"),
        concat!(
            "<AdditionalAxle maxSteering=\"1.0\" wheelDiameter=\"1.0\" ",
            "trackWidth=\"2.0\" positionX=\"$position\" positionZ=\"None\"/>"
        )
    );
    assert_eq!(
        axle.to_xml_named("FrontAxle")
            .expect("named axle must serialize"),
        concat!(
            "<FrontAxle maxSteering=\"1.0\" wheelDiameter=\"1.0\" ",
            "trackWidth=\"2.0\" positionX=\"$position\" positionZ=\"None\"/>"
        )
    );
}

#[test]
fn axle_reports_invalid_float_metadata() {
    let error = Axle::parse_xml(concat!(
        "<AdditionalAxle maxSteering=\"bad\" wheelDiameter=\"1\" ",
        "trackWidth=\"1\" positionX=\"1\" positionZ=\"1\"/>"
    ))
    .expect_err("bad float must fail");
    assert_eq!(error.code(), ErrorCode::InvalidAttribute);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::InvalidFloat {
            value: "bad".to_owned()
        })
    );
}

#[test]
fn axles_serializes_front_rear_and_additional_axles() {
    let mut axles = Axles::new(Some(axle(true)), axle(false));
    axles.add_additional_axle(axle(false));

    let xml = axles
        .to_xml(OpenScenarioVersion::latest())
        .expect("axles must serialize");
    assert_eq!(
        xml.xml(),
        concat!(
            "<Axles>",
            "<FrontAxle maxSteering=\"0.5\" wheelDiameter=\"0.65\" ",
            "trackWidth=\"1.6\" positionX=\"2.8\" positionZ=\"0.35\"/>",
            "<RearAxle maxSteering=\"0.0\" wheelDiameter=\"0.65\" ",
            "trackWidth=\"1.6\" positionX=\"0.0\" positionZ=\"0.35\"/>",
            "<AdditionalAxle maxSteering=\"0.0\" wheelDiameter=\"0.65\" ",
            "trackWidth=\"1.6\" positionX=\"0.0\" positionZ=\"0.35\"/>",
            "</Axles>"
        )
    );

    let parsed = Axles::parse_xml(xml.xml()).expect("serialized axles must parse");
    assert_eq!(parsed, axles);
}

#[test]
fn axles_requires_front_axle_through_open_scenario_1_2() {
    let axles = Axles::new(None, axle(false));
    for minor in 0..=2 {
        let error = axles
            .to_xml(OpenScenarioVersion::new(1, minor))
            .expect_err("front axle is required through 1.2");
        assert_eq!(error.code(), ErrorCode::VersionFeature);
        assert_eq!(
            error.message(),
            "A front axle is required for OSC versions up to 1.2."
        );
    }
    assert!(axles.to_xml(OpenScenarioVersion::new(1, 3)).is_ok());
}

#[test]
fn axles_reports_missing_rear_axle_as_xml_structure_error() {
    let error = Axles::parse_xml("<Axles/>").expect_err("rear axle is mandatory");
    assert_eq!(error.code(), ErrorCode::XmlStructure);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::MissingField {
            field: "RearAxle".to_owned(),
            parent: "Axles".to_owned(),
        })
    );
}

#[test]
fn entity_serializes_by_type_and_entity_ref_modes() {
    let by_type =
        Entity::from_object_types("ego", vec![ObjectType::vehicle(), ObjectType::pedestrian()]);
    assert_eq!(
        by_type
            .to_xml(OpenScenarioVersion::latest())
            .expect("entity types must serialize")
            .xml(),
        concat!(
            "<EntitySelection name=\"ego\"><Members>",
            "<ByType objectType=\"vehicle\"/>",
            "<ByType objectType=\"pedestrian\"/>",
            "</Members></EntitySelection>"
        )
    );
    assert_eq!(
        Entity::parse_xml(
            by_type
                .to_xml(OpenScenarioVersion::latest())
                .expect("entity must serialize")
                .xml()
        )
        .expect("entity must parse"),
        by_type
    );

    let refs = Entity::from_entity_refs("ego", vec![EntityRef::new("Ego"), EntityRef::new("Ego2")]);
    let rendered = refs
        .to_xml(OpenScenarioVersion::latest())
        .expect("entity refs must serialize");
    assert_eq!(
        rendered.xml(),
        concat!(
            "<EntitySelection name=\"ego\"><Members>",
            "<EntityRef entityRef=\"Ego\"/>",
            "<EntityRef entityRef=\"Ego2\"/>",
            "</Members></EntitySelection>"
        )
    );
    assert!(matches!(
        refs.members(),
        EntityMembers::References(values) if values.len() == 2
    ));
}

#[test]
fn entity_external_type_starts_in_open_scenario_1_1() {
    let entity = Entity::from_object_types("ego", vec![ObjectType::external()]);
    let error = entity
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect_err("ObjectType.external requires 1.1");
    assert_eq!(error.code(), ErrorCode::VersionFeature);
    assert_eq!(
        error.message(),
        concat!(
            "ObjectType.external is not part of OpenSCENARIO V1.0, ",
            "was introduced in V1.1"
        )
    );
    assert!(entity.to_xml(OpenScenarioVersion::new(1, 1)).is_ok());
}

#[test]
fn entity_reports_missing_members_as_xml_structure_error() {
    let error =
        Entity::parse_xml("<EntitySelection name=\"ego\"/>").expect_err("Members is mandatory");
    assert_eq!(error.code(), ErrorCode::XmlStructure);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::MissingField {
            field: "Members".to_owned(),
            parent: "EntitySelection".to_owned(),
        })
    );
}

#[test]
fn bounding_box_serializes_center_before_dimensions() {
    let center = Center::new(
        NumericValue::number(1.5),
        NumericValue::number(0.0),
        NumericValue::number(0.2),
    );
    let dimensions = Dimensions::new(
        NumericValue::number(2.0),
        NumericValue::number(5.0),
        NumericValue::number(1.5),
    );
    let bounding_box = BoundingBox::new(center, dimensions);

    let xml = bounding_box.to_xml().expect("bounding box must serialize");
    assert_eq!(
        xml,
        concat!(
            "<BoundingBox>",
            "<Center x=\"1.5\" y=\"0.0\" z=\"0.2\"/>",
            "<Dimensions width=\"2.0\" length=\"5.0\" height=\"1.5\"/>",
            "</BoundingBox>"
        )
    );
    assert_eq!(
        BoundingBox::parse_xml(&xml).expect("bounding box must parse"),
        bounding_box
    );
}

#[test]
fn bounding_box_reports_missing_children_in_python_check_order() {
    let error = BoundingBox::parse_xml("<BoundingBox/>").expect_err("Center is mandatory");
    assert_eq!(error.code(), ErrorCode::XmlStructure);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::MissingField {
            field: "Center".to_owned(),
            parent: "BoundingBox".to_owned(),
        })
    );

    let error =
        BoundingBox::parse_xml("<BoundingBox><Center x=\"1\" y=\"2\" z=\"3\"/></BoundingBox>")
            .expect_err("Dimensions is mandatory");
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::MissingField {
            field: "Dimensions".to_owned(),
            parent: "BoundingBox".to_owned(),
        })
    );
}

#[test]
fn pedestrian_serializes_parameters_bounding_box_properties_and_role() {
    let mut pedestrian = Pedestrian::new(
        "myped",
        NumericValue::number(100.0),
        PedestrianCategory::pedestrian(),
        bounding_box(),
    )
    .with_model("ped")
    .with_role(Role::police());
    pedestrian.add_property("color", "red");
    pedestrian.add_parameter(Parameter::new("p", ParameterType::int(), "1"));

    let rendered = pedestrian
        .to_xml(OpenScenarioVersion::latest())
        .expect("pedestrian must serialize");
    let xml = rendered.xml();
    assert!(xml.starts_with(concat!(
        "<Pedestrian name=\"myped\" pedestrianCategory=\"pedestrian\" ",
        "model3d=\"ped\" mass=\"100.0\" role=\"police\">"
    )));
    let parameter_at = xml.find("<ParameterDeclarations>").unwrap();
    let bounding_at = xml.find("<BoundingBox>").unwrap();
    let properties_at = xml.find("<Properties>").unwrap();
    assert!(parameter_at < bounding_at && bounding_at < properties_at);
    assert_eq!(
        Pedestrian::parse_xml(xml).expect("pedestrian must parse"),
        pedestrian
    );
}

#[test]
fn pedestrian_applies_model_and_role_version_rules() {
    let no_model = Pedestrian::new(
        "myped",
        NumericValue::number(100.0),
        PedestrianCategory::pedestrian(),
        bounding_box(),
    );
    let error = no_model
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect_err("model is required in 1.0");
    assert_eq!(error.message(), "model is required for OSC 1.0");

    let with_model = no_model.clone().with_model("ped");
    let rendered = with_model
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect("model is emitted as model in 1.0");
    assert!(rendered.xml().contains("model=\"ped\""));

    let with_role = no_model.with_model("ped").with_role(Role::police());
    let error = with_role
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect_err("role requires 1.2");
    assert_eq!(error.message(), "role for Pedestrian was added in OSC V1.2");
}

#[test]
fn misc_object_applies_model_and_category_version_rules() {
    let object = MiscObject::new(
        "object",
        NumericValue::number(100.0),
        MiscObjectCategory::obstacle(),
        bounding_box(),
    )
    .with_model3d("model.osgb");
    let v1_0 = object
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect("MiscObject supports 1.0");
    assert!(!v1_0.xml().contains("model3d"));
    let v1_1 = object
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect("MiscObject model3d is valid in 1.1");
    assert!(v1_1.xml().contains("model3d=\"model.osgb\""));
    assert_eq!(
        MiscObject::parse_xml(v1_1.xml()).expect("MiscObject must parse"),
        object
    );

    let wind = MiscObject::new(
        "wind",
        NumericValue::number(1.0),
        MiscObjectCategory::wind(),
        bounding_box(),
    );
    let error = wind
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect_err("wind was only valid in 1.0");
    assert_eq!(
        error.message(),
        concat!(
            "MiscObjectCategory.wind is not part of OpenSCENARIO V1.1, ",
            "was deprecated in V1.0"
        )
    );
}

#[test]
fn dynamics_constraints_serialize_in_python_attribute_order() {
    let dynamics = DynamicsConstraints::new(
        Some(NumericValue::number(1.0)),
        Some(NumericValue::number(2.0)),
        Some(NumericValue::number(3.0)),
        Some(NumericValue::number(4.0)),
        Some(NumericValue::number(5.0)),
    );
    let xml = dynamics
        .to_xml(OpenScenarioVersion::latest())
        .expect("dynamics must serialize");
    assert_eq!(
        xml,
        concat!(
            "<DynamicConstraints maxSpeed=\"3.0\" maxDeceleration=\"2.0\" ",
            "maxAcceleration=\"1.0\" maxAccelerationRate=\"4.0\" ",
            "maxDecelerationRate=\"5.0\"/>"
        )
    );
    assert_eq!(
        DynamicsConstraints::parse_xml(&xml).expect("dynamics must parse"),
        dynamics
    );

    let error = dynamics
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect_err("rates require 1.2");
    assert_eq!(
        error.message(),
        "maxAccelerationRate was introduced in OpenSCENARIO V1.2"
    );
}

#[test]
fn hitch_coupler_requires_open_scenario_1_3_and_valid_element_name() {
    let hitch = HitchCoupler::new(NumericValue::number(1.0), Some(NumericValue::number(2.0)));
    let error = hitch
        .to_xml("Hitch", OpenScenarioVersion::new(1, 2))
        .expect_err("trailer hitch requires 1.3");
    assert_eq!(
        error.message(),
        "TrailerHitch was introduced in OpenScenario 1.3"
    );
    assert_eq!(
        hitch
            .to_xml("Hitch", OpenScenarioVersion::new(1, 3))
            .expect("hitch must serialize"),
        "<TrailerHitch dx=\"1.0\" dz=\"2.0\"/>"
    );
    assert_eq!(
        hitch
            .to_xml("Bad", OpenScenarioVersion::latest())
            .expect_err("bad element name must fail")
            .message(),
        "Bad has to be either Hitch or Coupler"
    );
}

#[test]
fn vehicle_and_scenario_object_round_trip_with_controllers_and_trailer_ref() {
    let vehicle = Vehicle::new(
        "car",
        VehicleCategory::car(),
        bounding_box(),
        Axles::new(Some(axle(true)), axle(false)),
        DynamicsConstraints::new(
            Some(NumericValue::number(5.0)),
            Some(NumericValue::number(8.0)),
            Some(NumericValue::number(50.0)),
            None,
            None,
        ),
    );
    let mut scenario_object = ScenarioObject::new("ego", EntityObject::Vehicle(Box::new(vehicle)));
    let mut controller_ref = CatalogReference::new("ControllerCatalog", "c1");
    controller_ref.add_parameter_assignment("p", "1");
    scenario_object
        .add_controller(ControllerEntry::CatalogReference(controller_ref))
        .add_controller(ControllerEntry::Controller(
            Controller::new("c2").with_controller_type(ControllerType::lateral()),
        ));

    let rendered = scenario_object
        .to_xml(OpenScenarioVersion::latest())
        .expect("scenario object must serialize");
    assert!(rendered.xml().starts_with(
        "<ScenarioObject name=\"ego\"><Vehicle name=\"car\" vehicleCategory=\"car\">"
    ));
    assert_eq!(
        ScenarioObject::parse_xml(rendered.xml()).expect("scenario object must parse"),
        scenario_object
    );

    let error = scenario_object
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect_err("multiple controllers require 1.2");
    assert_eq!(
        error.message(),
        "multiple controllers were added in OSC V1.2"
    );
}

#[test]
fn vehicle_serializes_trailer_references_and_nested_scenario_objects() {
    let base_vehicle = || {
        Vehicle::new(
            "trailer",
            VehicleCategory::trailer(),
            bounding_box(),
            Axles::new(Some(axle(true)), axle(false)),
            DynamicsConstraints::new(
                Some(NumericValue::number(1.0)),
                Some(NumericValue::number(2.0)),
                Some(NumericValue::number(5.0)),
                None,
                None,
            ),
        )
    };
    let trailer_ref = base_vehicle().with_trailer(VehicleTrailer::Reference("trailer1".to_owned()));
    let rendered = trailer_ref
        .to_xml(OpenScenarioVersion::latest())
        .expect("trailer reference must serialize");
    assert!(
        rendered
            .xml()
            .contains("<Trailer><TrailerRef entityRef=\"trailer1\"/></Trailer>")
    );

    let nested = base_vehicle().with_trailer(VehicleTrailer::ScenarioObject(Box::new(
        ScenarioObject::new(
            "trailer-object",
            EntityObject::Vehicle(Box::new(base_vehicle())),
        ),
    )));
    let rendered = nested
        .to_xml(OpenScenarioVersion::latest())
        .expect("nested trailer must serialize");
    assert!(
        rendered
            .xml()
            .contains("<Trailer><Trailer name=\"trailer-object\"><Vehicle name=\"trailer\"")
    );
    assert_eq!(
        Vehicle::parse_xml(rendered.xml()).expect("trailer vehicle must parse"),
        nested
    );
}

#[test]
fn external_object_reference_requires_open_scenario_1_1_in_scenario_object() {
    let scenario_object = ScenarioObject::new(
        "external",
        EntityObject::ExternalObjectReference(ExternalObjectReference::new("ext")),
    );
    let error = scenario_object
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect_err("external reference requires 1.1");
    assert_eq!(
        error.message(),
        "ExternalObjectReference was introduced in OSC 1.1"
    );
    assert!(
        scenario_object
            .to_xml(OpenScenarioVersion::new(1, 1))
            .is_ok()
    );
}

#[test]
fn entities_serialize_scenario_objects_before_entity_selections() {
    let vehicle = Vehicle::new(
        "car",
        VehicleCategory::car(),
        bounding_box(),
        Axles::new(Some(axle(true)), axle(false)),
        DynamicsConstraints::new(
            Some(NumericValue::number(5.0)),
            Some(NumericValue::number(8.0)),
            Some(NumericValue::number(50.0)),
            None,
            None,
        ),
    );
    let scenario_object = ScenarioObject::new("ego", EntityObject::Vehicle(Box::new(vehicle)));
    let mut entities = Entities::new();
    entities.add_scenario_object(scenario_object);
    entities.add_entity_by_type("selected", vec![ObjectType::vehicle()]);
    entities.add_entity_by_ref("referenced", EntityRef::new("ego"));

    let rendered = entities
        .to_xml(OpenScenarioVersion::latest())
        .expect("entities must serialize");
    let scenario_at = rendered.xml().find("<ScenarioObject").unwrap();
    let entity_at = rendered.xml().find("<EntitySelection").unwrap();
    assert!(scenario_at < entity_at);
    assert_eq!(
        Entities::parse_xml(rendered.xml()).expect("entities must parse"),
        entities
    );
}

#[test]
fn catalog_locations_preserve_insertion_order_and_parse_in_approved_order() {
    let mut catalog = Catalog::new();
    catalog
        .add_catalog("RouteCatalog", "Routes")
        .expect("RouteCatalog is valid");
    catalog
        .add_catalog("VehicleCatalog", "Vehicles")
        .expect("VehicleCatalog is valid");
    let xml = catalog.to_xml().expect("catalog must serialize");
    assert_eq!(
        xml,
        concat!(
            "<CatalogLocations><RouteCatalog><Directory path=\"Routes\"/></RouteCatalog>",
            "<VehicleCatalog><Directory path=\"Vehicles\"/></VehicleCatalog>",
            "</CatalogLocations>"
        )
    );

    let parsed = Catalog::parse_xml(&xml).expect("catalog must parse");
    assert_eq!(
        parsed.catalogs(),
        &[
            ("VehicleCatalog".to_owned(), "Vehicles".to_owned()),
            ("RouteCatalog".to_owned(), "Routes".to_owned()),
        ]
    );

    let error = Catalog::new()
        .add_catalog("UnknownCatalog", "x")
        .expect_err("unknown catalog must fail");
    assert_eq!(
        error.message(),
        concat!(
            "Not a correct catalog, approved catalogs are: VehicleCatalog, ",
            "ControllerCatalog, PedestrianCatalog, MiscObjectCatalog, EnvironmentCatalog, ",
            "ManeuverCatalog, TrajectoryCatalog, RouteCatalog."
        )
    );
}
