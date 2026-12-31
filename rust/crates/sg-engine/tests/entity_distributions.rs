use sg_engine::ErrorCode;
use sg_engine::xosc::{
    CatalogReference, DistributionController, DistributionEntity, EntityDistribution, NumericValue,
    OpenScenarioVersion, TrafficDistribution,
};

#[test]
fn entity_distribution_round_trips_and_enforces_version() {
    let mut distribution = EntityDistribution::new();
    distribution
        .add_entry(
            NumericValue::number(0.5),
            DistributionEntity::CatalogReference(CatalogReference::new(
                "VehicleCatalog",
                "Vehicle",
            )),
            vec![DistributionController::CatalogReference(
                CatalogReference::new("ControllerCatalog", "Controller"),
            )],
        )
        .unwrap();
    let xml = distribution.to_xml(OpenScenarioVersion::new(1, 3)).unwrap();
    assert_eq!(
        xml,
        "<EntityDistribution><EntityDistributionEntry weight=\"0.5\">\
         <ScenarioObjectTemplate>\
         <CatalogReference catalogName=\"VehicleCatalog\" entryName=\"Vehicle\"/>\
         <ObjectController>\
         <CatalogReference catalogName=\"ControllerCatalog\" entryName=\"Controller\"/>\
         </ObjectController></ScenarioObjectTemplate>\
         </EntityDistributionEntry></EntityDistribution>"
    );
    assert_eq!(
        EntityDistribution::parse_xml(&xml, OpenScenarioVersion::new(1, 3)).unwrap(),
        distribution
    );
    assert_eq!(
        distribution
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "EntityDistribution was introduced in OpenSCENARIO V1.3"
    );
}

#[test]
fn distribution_weights_and_members_are_validated() {
    let reference =
        DistributionEntity::CatalogReference(CatalogReference::new("VehicleCatalog", "Vehicle"));
    let mut distribution = EntityDistribution::new();
    assert_eq!(
        distribution
            .add_entry(NumericValue::number(-1.0), reference.clone(), Vec::new())
            .unwrap_err()
            .message(),
        "Weight must be a non-negative value"
    );
    assert_eq!(
        EntityDistribution::new()
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "EntityDistribution must contain at least one EntityDistributionEntry"
    );
    distribution
        .add_entry(NumericValue::number(0.0), reference, Vec::new())
        .unwrap();
    assert!(!distribution.entries().is_empty());
}

#[test]
fn traffic_distribution_round_trips_and_reports_errors() {
    let mut entity_distribution = EntityDistribution::new();
    entity_distribution
        .add_entry(
            NumericValue::number(0.5),
            DistributionEntity::CatalogReference(CatalogReference::new(
                "VehicleCatalog",
                "Vehicle",
            )),
            Vec::new(),
        )
        .unwrap();

    let mut traffic = TrafficDistribution::new();
    traffic.add_entry("0.5", entity_distribution, None).unwrap();
    let xml = traffic.to_xml(OpenScenarioVersion::new(1, 3)).unwrap();
    assert_eq!(
        TrafficDistribution::parse_xml(&xml, OpenScenarioVersion::new(1, 3)).unwrap(),
        traffic
    );
    assert_eq!(
        traffic
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .message(),
        "TrafficDistribution was introduced in OpenSCENARIO V1.3"
    );

    let mut negative = TrafficDistribution::new();
    assert_eq!(
        negative
            .add_entry("-0.5", EntityDistribution::new(), None)
            .unwrap_err()
            .message(),
        "Weight must be a non-negative value"
    );
    assert_eq!(
        TrafficDistribution::new()
            .to_xml(OpenScenarioVersion::new(1, 3))
            .unwrap_err()
            .message(),
        "TrafficDistribution must contain at least one TrafficDistributionEntry"
    );
}

#[test]
fn invalid_entity_template_reports_xml_structure_error() {
    let error = EntityDistribution::parse_xml(
        "<EntityDistribution><EntityDistributionEntry weight=\"1\">\
         <ScenarioObjectTemplate/>\
         </EntityDistributionEntry></EntityDistribution>",
        OpenScenarioVersion::new(1, 3),
    )
    .unwrap_err();
    assert_eq!(error.code(), ErrorCode::XmlStructure);
    assert_eq!(
        error.message(),
        "EntityDistributionEntry does not contain a valid EntityObject"
    );
}
