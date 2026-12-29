use sg_engine::xosc::{
    Axle, Axles, Entity, EntityMembers, EntityRef, NumericValue, ObjectType, OpenScenarioVersion,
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
