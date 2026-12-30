use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use sg_engine::xosc::{
    Catalog, CatalogFile, CatalogLoader, CatalogObject, CatalogReference, Controller, Entities,
    FileHeader, Init, NormalDistribution, OpenScenarioDocument, OpenScenarioVersion,
    ParameterDeclarations, ParameterDistribution, ParameterType, ParameterValueDistribution,
    Properties, RoadNetwork, Scenario, Stochastic, StochasticDistribution, StoryBoard, Variable,
    VariableDeclarations, parse_open_scenario, read_catalog, read_parameter_declarations,
    validate_schema_xml,
};

const DATE: &str = "2026-12-29T12:34:56.789000";

fn temp_dir(label: &str) -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("sg-engine-{label}-{}-{suffix}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    directory
}

#[test]
fn catalog_loader_and_reader_return_typed_entries() {
    let directory = temp_dir("catalog");
    let filename = directory.join("MyCatalog.xosc");
    let controller = Controller::new("ctrl");
    let mut catalog = CatalogFile::new().with_version(OpenScenarioVersion::latest());
    catalog
        .create_catalog(&filename, "ControllerCatalog", "Catalog", "Ada")
        .unwrap();
    catalog.add_to_catalog(&controller).unwrap();
    catalog.dump().unwrap();

    let reference = CatalogReference::new("MyCatalog", "ctrl");
    assert_eq!(
        read_catalog(&reference, &directory).unwrap(),
        CatalogObject::Controller(controller.clone())
    );
    let mut loader = CatalogLoader::new();
    loader
        .load_catalog_reference(&reference, &directory)
        .unwrap();
    assert_eq!(
        loader.parse(&reference).unwrap(),
        CatalogObject::Controller(controller)
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn reads_parameters_and_parses_scenario_documents() {
    let directory = temp_dir("scenario");
    let filename = directory.join("scenario.xosc");
    let header =
        FileHeader::new("Ada", "Reader", OpenScenarioVersion::new(1, 4)).with_creation_date(DATE);
    let mut parameters = ParameterDeclarations::new();
    parameters.add_parameter(sg_engine::xosc::Parameter::new(
        "p",
        ParameterType::string(),
        "value",
    ));
    let mut variables = VariableDeclarations::new();
    variables.add_variable(Variable::new("v", ParameterType::int(), "1"));
    let scenario = Scenario::new(
        header,
        parameters.clone(),
        Entities::new(),
        StoryBoard::new(Init::new(), None).unwrap(),
        RoadNetwork::default(),
        Catalog::new(),
        Some(variables),
        None,
    )
    .unwrap();
    scenario
        .write_xml(&filename, false, OpenScenarioVersion::latest())
        .unwrap();

    assert_eq!(read_parameter_declarations(&filename).unwrap(), parameters);
    let parsed = parse_open_scenario(&filename).unwrap();
    match parsed {
        OpenScenarioDocument::Scenario(parsed) => {
            assert_eq!(parsed, scenario);
        }
        _ => panic!("expected a Scenario document"),
    }
    assert!(validate_schema_xml(&fs::read_to_string(&filename).unwrap()).unwrap());
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn parses_parameter_value_distribution_documents() {
    let directory = temp_dir("distribution");
    let filename = directory.join("distribution.xosc");
    let mut stochastic = Stochastic::new(10, None);
    stochastic.add_distribution(
        "p",
        StochasticDistribution::Normal(NormalDistribution::new(
            sg_engine::xosc::NumericValue::number(0.0),
            sg_engine::xosc::NumericValue::number(1.0),
            None,
        )),
    );
    let document = ParameterValueDistribution::new(
        FileHeader::new("Ada", "Distribution", OpenScenarioVersion::new(1, 4))
            .with_creation_date(DATE),
        "scenario.xosc",
        ParameterDistribution::Stochastic(stochastic.clone()),
    );
    fs::write(
        &filename,
        document.to_xml(OpenScenarioVersion::latest()).unwrap(),
    )
    .unwrap();
    match parse_open_scenario(&filename).unwrap() {
        OpenScenarioDocument::ParameterValueDistribution(parsed) => {
            assert_eq!(parsed, document);
        }
        _ => panic!("expected a ParameterValueDistribution document"),
    }
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn validates_versions_and_unsupported_roots() {
    assert!(!validate_schema_xml("<root/>").unwrap());
    let error = validate_schema_xml(
        "<OpenSCENARIO><FileHeader revMajor=\"1\" revMinor=\"9\"/></OpenSCENARIO>",
    )
    .unwrap_err();
    assert_eq!(
        error.message(),
        "OpenSCENARIO version 1.9 does not exist in the schema files provided."
    );

    let mut properties = Properties::new();
    properties.add_property("k", "v");
    let _ = properties;
}
