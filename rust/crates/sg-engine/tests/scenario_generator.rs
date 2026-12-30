use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sg_engine::scenario_generator::{
    GenerationContext, GenerationOptions, NamingMode, ParameterDefinitions, ParameterMap,
    ParameterValue, ScenarioGenerator, ScenarioProvider, SelectionOrder, SingleGenerationOptions,
};
use sg_engine::xodr::OpenDrive;
use sg_engine::xosc::{
    Catalog, Entities, FileHeader, Init, OpenScenarioVersion, ParameterDeclarations, RoadNetwork,
    Scenario, StoryBoard,
};

struct TestProvider {
    road: Option<OpenDrive>,
    scenario: bool,
    road_calls: Vec<(ParameterMap, String)>,
    scenario_roads: Vec<Option<PathBuf>>,
}

impl TestProvider {
    fn new(road: Option<OpenDrive>, scenario: bool) -> Self {
        Self {
            road,
            scenario,
            road_calls: Vec::new(),
            scenario_roads: Vec::new(),
        }
    }
}

impl ScenarioProvider for TestProvider {
    fn road(
        &mut self,
        parameters: &ParameterMap,
        scenario_name: &str,
    ) -> Result<Option<OpenDrive>, sg_engine::Error> {
        self.road_calls
            .push((parameters.clone(), scenario_name.to_owned()));
        Ok(self.road.clone())
    }

    fn scenario(
        &mut self,
        context: &GenerationContext<'_>,
    ) -> Result<Option<Scenario>, sg_engine::Error> {
        self.scenario_roads
            .push(context.road_file.map(Path::to_path_buf));
        if !self.scenario {
            return Ok(None);
        }
        let header = FileHeader::new("Ada", context.scenario_name, OpenScenarioVersion::new(1, 4))
            .with_creation_date("2026-12-29T12:00:00");
        let road_network = RoadNetwork::new(
            context.road_file.and_then(Path::to_str).map(str::to_owned),
            None::<String>,
        );
        Scenario::new(
            header,
            ParameterDeclarations::new(),
            Entities::new(),
            StoryBoard::new(Init::new(), None)?,
            road_network,
            Catalog::new(),
            None,
            None,
        )
        .map(Some)
    }
}

fn temp_dir(label: &str) -> PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "sg-scenario-generator-{label}-{}-{suffix}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn map(entries: impl IntoIterator<Item = (impl Into<String>, ParameterValue)>) -> ParameterMap {
    ParameterMap::from_entries(entries)
}

fn values(values: impl IntoIterator<Item = ParameterValue>) -> Vec<ParameterValue> {
    values.into_iter().collect()
}

fn sample_road() -> OpenDrive {
    OpenDrive::new("road", "1", "4", None::<String>)
}

#[test]
fn expands_dict_of_lists_in_python_product_order() {
    let mut generator = ScenarioGenerator::new("scenario_generator");
    generator.config.parameters = ParameterDefinitions::DictOfLists(vec![
        (
            "a".to_owned(),
            values([ParameterValue::Integer(1), ParameterValue::Integer(2)]),
        ),
        (
            "b".to_owned(),
            values([ParameterValue::string("x"), ParameterValue::string("y")]),
        ),
    ]);
    let permutations = generator.plan_permutations();
    let flattened = permutations
        .iter()
        .map(|map| {
            (
                map.get("a").unwrap().python_str(),
                map.get("b").unwrap().python_str(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        flattened,
        vec![
            ("1".to_owned(), "x".to_owned()),
            ("1".to_owned(), "y".to_owned()),
            ("2".to_owned(), "x".to_owned()),
            ("2".to_owned(), "y".to_owned()),
        ]
    );

    generator.config.parameters = ParameterDefinitions::DictOfLists(Vec::new());
    assert_eq!(generator.plan_permutations(), vec![ParameterMap::new()]);
}

#[test]
fn expands_and_excludes_list_permutations() {
    let base = vec![
        map([("a", ParameterValue::Integer(1))]),
        map([("a", ParameterValue::Integer(2))]),
    ];
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.parameters = ParameterDefinitions::ListOfMaps(base);
    generator.config.expand_permutations = vec![vec![(
        "b".to_owned(),
        values([ParameterValue::Integer(10), ParameterValue::Integer(20)]),
    )]];
    generator.config.excluded_permutations = vec![
        map([
            ("a", ParameterValue::Float(1.0)),
            ("b", ParameterValue::Integer(20)),
        ]),
        map([
            ("a", ParameterValue::Integer(2)),
            ("b", ParameterValue::Integer(10)),
        ]),
    ];
    let permutations = generator.plan_permutations();
    assert_eq!(
        permutations
            .iter()
            .map(|map| {
                (
                    map.get("a").unwrap().python_str(),
                    map.get("b").unwrap().python_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            ("1".to_owned(), "10".to_owned()),
            ("2".to_owned(), "20".to_owned()),
        ]
    );
}

#[test]
fn exclusion_requires_the_exact_key_set_and_python_type_equality() {
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.parameters = ParameterDefinitions::ListOfMaps(vec![
        map([
            ("a", ParameterValue::Integer(1)),
            ("b", ParameterValue::Integer(2)),
        ]),
        map([("a", ParameterValue::Integer(1))]),
    ]);
    generator.config.excluded_permutations = vec![
        map([("a", ParameterValue::Integer(1))]),
        map([("a", ParameterValue::string("1"))]),
    ];
    let permutations = generator.plan_permutations();
    assert_eq!(permutations.len(), 1);
    assert_eq!(permutations[0].len(), 2);
}

#[test]
fn names_numerically_and_by_parameters() {
    let permutation = map([
        ("road/a", ParameterValue::Float(0.001)),
        ("speed", ParameterValue::Integer(10)),
    ]);

    let mut numerical = ScenarioGenerator::new("scenario_generator");
    assert_eq!(
        numerical.next_scenario_name(&permutation).unwrap(),
        "scenario_generator0"
    );
    assert_eq!(
        numerical.next_scenario_name(&permutation).unwrap(),
        "scenario_generator1"
    );

    let mut parameter = ScenarioGenerator::new("scenario_generator");
    parameter.config.naming = NamingMode::Parameter;
    assert_eq!(
        parameter.next_scenario_name(&permutation).unwrap(),
        "scenario_generator_road-a-0.001_speed-10"
    );

    let mut no_lists = ScenarioGenerator::new("scenario_generator");
    no_lists.config.naming = NamingMode::ParameterNoLists;
    let list_permutation = map([
        (
            "speed",
            ParameterValue::List(values([
                ParameterValue::Integer(10),
                ParameterValue::Integer(20),
            ])),
        ),
        ("kind", ParameterValue::from("fast")),
    ]);
    assert_eq!(
        no_lists.next_scenario_name(&list_permutation).unwrap(),
        "scenario_generator_speed-0_kind-fast"
    );
    assert_eq!(
        no_lists.next_scenario_name(&list_permutation).unwrap(),
        "scenario_generator_speed-1_kind-fast"
    );
}

#[test]
fn user_defined_naming_requires_callback_and_supports_it() {
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.naming = NamingMode::UserDefined;
    let permutation = map([("a", ParameterValue::Integer(1))]);
    assert_eq!(
        generator
            .next_scenario_name(&permutation)
            .unwrap_err()
            .message(),
        "If user_defined is used, naming_function needs to be set"
    );

    let mut namer = |_: &ParameterMap, _: u64| Ok("custom-name".to_owned());
    assert_eq!(
        generator
            .next_scenario_name_with(&permutation, &mut namer)
            .unwrap(),
        "custom-name"
    );
}

#[test]
fn generates_all_folders_and_files_for_both_providers() {
    let directory = temp_dir("both");
    let mut generator = ScenarioGenerator::new("scenario_generator");
    generator.config.parameters = ParameterDefinitions::DictOfLists(vec![(
        "speed".to_owned(),
        values([ParameterValue::Integer(1), ParameterValue::Integer(2)]),
    )]);
    let mut provider = TestProvider::new(Some(sample_road()), true);
    let generated = generator.generate_all(&mut provider, &directory).unwrap();
    assert_eq!(generated.len(), 2);
    assert!(directory.join("xodr").is_dir());
    assert!(directory.join("xosc").is_dir());
    assert_eq!(fs::read_dir(directory.join("xodr")).unwrap().count(), 2);
    assert_eq!(fs::read_dir(directory.join("xosc")).unwrap().count(), 2);
    for pair in &generated {
        assert!(pair.road_file.as_ref().unwrap().starts_with(".."));
        assert!(pair.scenario_file.as_ref().unwrap().exists());
        assert!(
            directory
                .join("xodr")
                .join(pair.scenario_file.as_ref().unwrap().file_name().unwrap())
                .with_extension("xodr")
                .exists()
        );
    }
    assert!(
        provider
            .scenario_roads
            .iter()
            .all(|road| road.as_ref().is_some_and(|path| path.starts_with("..")))
    );
    assert_eq!(generator.counter(), 0);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn reuses_identical_roads_when_requested() {
    let directory = temp_dir("reuse");
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.generate_all_roads = false;
    generator.config.parameters = ParameterDefinitions::ListOfMaps(vec![
        map([("a", ParameterValue::Integer(1))]),
        map([("a", ParameterValue::Integer(2))]),
        map([("a", ParameterValue::Integer(3))]),
    ]);
    let mut provider = TestProvider::new(Some(sample_road()), false);
    let generated = generator.generate_all(&mut provider, &directory).unwrap();
    assert_eq!(fs::read_dir(directory.join("xodr")).unwrap().count(), 1);
    assert_eq!(generator.created_road_count(), 1);
    assert!(
        generated
            .iter()
            .all(|pair| pair.road_file == generated[0].road_file)
    );
    assert!(generated.iter().all(|pair| pair.scenario_file.is_none()));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn absolute_road_options_and_custom_basename_are_preserved() {
    let directory = temp_dir("absolute");
    let mut generator = ScenarioGenerator::new("my_basename");
    generator.config.parameters =
        ParameterDefinitions::ListOfMaps(vec![map([("speed", ParameterValue::Integer(5))])]);
    let generated = generator
        .generate_all_with_options(
            &mut TestProvider::new(Some(sample_road()), false),
            &directory,
            GenerationOptions {
                write_relative_road_path: false,
                prettyprint: false,
                ..GenerationOptions::default()
            },
        )
        .unwrap();
    let road_file = generated[0].road_file.as_ref().unwrap();
    assert!(road_file.is_absolute());
    assert_eq!(road_file.file_name().unwrap(), "my_basename0.xodr");
    assert_eq!(generator.created_road_count(), 1);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn generate_single_supports_order_modes_and_overrides() {
    let directory = temp_dir("single");
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.parameters = ParameterDefinitions::ListOfMaps(vec![
        map([("a", ParameterValue::Integer(1))]),
        map([("a", ParameterValue::Integer(2))]),
        map([("a", ParameterValue::Integer(3))]),
    ]);
    let middle = generator
        .generate_single_with_options(
            &mut TestProvider::new(None, true),
            &directory,
            SingleGenerationOptions {
                order: SelectionOrder::Middle,
                common: GenerationOptions {
                    write_relative_road_path: false,
                    prettyprint: false,
                    ..GenerationOptions::default()
                },
            },
        )
        .unwrap();
    assert_eq!(
        middle.scenario_file.unwrap().file_name().unwrap(),
        "generator0.xosc"
    );

    let indexed = generator
        .generate_single_with_options(
            &mut TestProvider::new(Some(sample_road()), false),
            &directory,
            SingleGenerationOptions {
                order: SelectionOrder::Index(2),
                ..SingleGenerationOptions::default()
            },
        )
        .unwrap();
    assert_eq!(
        indexed.road_file.unwrap().file_name().unwrap(),
        "generator2.xodr"
    );
    assert_eq!(
        generator
            .generate_single_with_options(
                &mut TestProvider::new(None, false),
                &directory,
                SingleGenerationOptions {
                    order: SelectionOrder::Index(3),
                    ..SingleGenerationOptions::default()
                },
            )
            .unwrap_err()
            .message(),
        "permutation index 3 is out of range (0..3)"
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn validates_empty_plans_encoding_and_overrides() {
    let mut generator = ScenarioGenerator::new("generator");
    generator.config.parameters = ParameterDefinitions::ListOfMaps(Vec::new());
    let directory = temp_dir("errors");
    assert!(
        generator
            .generate_single(&mut TestProvider::new(None, false), &directory)
            .is_err()
    );

    let mut provider = TestProvider::new(None, true);
    generator.config.parameters =
        ParameterDefinitions::ListOfMaps(vec![map([("a", ParameterValue::Integer(1))])]);
    generator.config.encoding = "latin-1".to_owned();
    assert!(generator.generate_all(&mut provider, &directory).is_err());

    generator.config.encoding = "utf-8".to_owned();
    generator.config.naming = NamingMode::Parameter;
    let generated = generator
        .generate_all_with_options(
            &mut provider,
            &directory,
            GenerationOptions {
                name_separator: Some("-".to_owned()),
                ..GenerationOptions::default()
            },
        )
        .unwrap();
    assert_eq!(generated.len(), 1);
    assert!(
        generated[0]
            .scenario_file
            .as_ref()
            .unwrap()
            .to_string_lossy()
            .contains("generator-a-1.xosc")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn print_permutations_contains_stable_summary_lines() {
    let mut generator = ScenarioGenerator::new("generator");
    let override_parameters =
        ParameterDefinitions::ListOfMaps(vec![map([("speed", ParameterValue::Integer(10))])]);
    assert_eq!(
        generator.print_permutations(Some(override_parameters)),
        "Permutation: 0\nspeed: 10, \n"
    );
    assert_eq!(generator.plan_permutations().len(), 1);
}
