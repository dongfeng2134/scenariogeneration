use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::Error;
use crate::xodr::OpenDrive;
use crate::xosc::{NumericValue, Scenario};

/// A generation parameter value, preserving the common Python value kinds
/// used by scenario templates.
#[derive(Debug, Clone)]
pub enum ParameterValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    List(Vec<ParameterValue>),
    Map(Vec<(String, ParameterValue)>),
}

impl ParameterValue {
    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub fn list(values: impl IntoIterator<Item = ParameterValue>) -> Self {
        Self::List(values.into_iter().collect())
    }

    pub fn map(entries: impl IntoIterator<Item = (impl Into<String>, ParameterValue)>) -> Self {
        Self::Map(
            entries
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    }

    /// Format as Python's `str(value)` for scenario names and diagnostics.
    pub fn python_str(&self) -> String {
        match self {
            Self::Null => "None".to_owned(),
            Self::Bool(value) => if *value { "True" } else { "False" }.to_owned(),
            Self::Integer(value) => value.to_string(),
            Self::Float(value) => NumericValue::number(*value).python_string(),
            Self::String(value) => value.clone(),
            Self::List(values) => format!(
                "[{}]",
                values
                    .iter()
                    .map(Self::python_repr)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Map(entries) => format!(
                "{{{}}}",
                entries
                    .iter()
                    .map(|(key, value)| {
                        format!("{}: {}", Self::string_repr(key), value.python_repr())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    fn python_repr(&self) -> String {
        match self {
            Self::String(value) => Self::string_repr(value),
            _ => self.python_str(),
        }
    }

    fn string_repr(value: &str) -> String {
        let escaped = value.replace('\\', "\\\\").replace('\'', "\\'");
        format!("'{escaped}'")
    }

    fn is_list(&self) -> bool {
        matches!(self, Self::List(_))
    }
}

impl From<bool> for ParameterValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<i64> for ParameterValue {
    fn from(value: i64) -> Self {
        Self::Integer(value)
    }
}
impl From<i32> for ParameterValue {
    fn from(value: i32) -> Self {
        Self::Integer(i64::from(value))
    }
}
impl From<f64> for ParameterValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}
impl From<String> for ParameterValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}
impl From<&str> for ParameterValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl PartialEq for ParameterValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Bool(left), Self::Bool(right)) => left == right,
            (Self::Integer(left), Self::Integer(right)) => left == right,
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::Integer(left), Self::Float(right)) => *left as f64 == *right,
            (Self::Float(left), Self::Integer(right)) => *left == *right as f64,
            (Self::Bool(left), Self::Integer(right)) => i64::from(*left) == *right,
            (Self::Integer(left), Self::Bool(right)) => *left == i64::from(*right),
            (Self::Bool(left), Self::Float(right)) => f64::from(i8::from(*left)) == *right,
            (Self::Float(left), Self::Bool(right)) => *left == f64::from(i8::from(*right)),
            (Self::String(left), Self::String(right)) => left == right,
            (Self::List(left), Self::List(right)) => left == right,
            (Self::Map(left), Self::Map(right)) => maps_equal(left, right),
            _ => false,
        }
    }
}

/// Ordered parameter map (Python dict insertion order is observable in names).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParameterMap {
    entries: Vec<(String, ParameterValue)>,
}

impl ParameterMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_entries(
        entries: impl IntoIterator<Item = (impl Into<String>, ParameterValue)>,
    ) -> Self {
        let mut map = Self::new();
        for (key, value) in entries {
            map.insert(key, value);
        }
        map
    }

    pub fn insert(
        &mut self,
        key: impl Into<String>,
        value: ParameterValue,
    ) -> Option<ParameterValue> {
        let key = key.into();
        if let Some((_, current)) = self.entries.iter_mut().find(|(name, _)| *name == key) {
            return Some(std::mem::replace(current, value));
        }
        self.entries.push((key, value));
        None
    }

    pub fn get(&self, key: &str) -> Option<&ParameterValue> {
        self.entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, ParameterValue)] {
        &self.entries
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &ParameterValue)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parameter source shapes accepted by the Python generator.
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterDefinitions {
    DictOfLists(Vec<(String, Vec<ParameterValue>)>),
    ListOfMaps(Vec<ParameterMap>),
}

impl Default for ParameterDefinitions {
    fn default() -> Self {
        Self::DictOfLists(Vec::new())
    }
}

impl ParameterDefinitions {
    pub fn is_empty(&self) -> bool {
        match self {
            Self::DictOfLists(entries) => entries.is_empty(),
            Self::ListOfMaps(maps) => maps.is_empty(),
        }
    }
}

/// How generated file names are chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingMode {
    Numerical,
    Parameter,
    ParameterNoLists,
    UserDefined,
}

/// Which permutation `generate_single` selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionOrder {
    First,
    Middle,
    Random,
    Index(usize),
}

/// Static configuration for a scenario generator.
#[derive(Debug, Clone)]
pub struct GenerationConfig {
    pub parameters: ParameterDefinitions,
    pub naming: NamingMode,
    pub name_separator: String,
    pub basename: String,
    pub generate_all_roads: bool,
    pub prettyprint: bool,
    pub encoding: String,
    pub write_relative_road_path: bool,
    pub excluded_permutations: Vec<ParameterMap>,
    pub expand_permutations: Vec<Vec<(String, Vec<ParameterValue>)>>,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            parameters: ParameterDefinitions::DictOfLists(Vec::new()),
            naming: NamingMode::Numerical,
            name_separator: "_".to_owned(),
            basename: "scenario_generator".to_owned(),
            generate_all_roads: true,
            prettyprint: true,
            encoding: "utf-8".to_owned(),
            write_relative_road_path: true,
            excluded_permutations: Vec::new(),
            expand_permutations: Vec::new(),
        }
    }
}

/// Per-run overrides mirroring the Python method arguments.
#[derive(Debug, Clone)]
pub struct GenerationOptions {
    pub override_parameters: Option<ParameterDefinitions>,
    pub write_relative_road_path: bool,
    pub name_separator: Option<String>,
    pub prettyprint: bool,
}

impl Default for GenerationOptions {
    fn default() -> Self {
        Self {
            override_parameters: None,
            write_relative_road_path: true,
            name_separator: None,
            prettyprint: true,
        }
    }
}

/// Options for selecting one permutation.
#[derive(Debug, Clone)]
pub struct SingleGenerationOptions {
    pub common: GenerationOptions,
    pub order: SelectionOrder,
}

impl Default for SingleGenerationOptions {
    fn default() -> Self {
        Self {
            common: GenerationOptions::default(),
            order: SelectionOrder::First,
        }
    }
}

/// Context passed to a native scenario provider.
pub struct GenerationContext<'a> {
    pub parameters: &'a ParameterMap,
    pub scenario_name: &'a str,
    pub road_file: Option<&'a Path>,
}

/// Native provider boundary. Rust callers implement this trait; the Python
/// binding adapts Python subclass methods onto the same contract.
pub trait ScenarioProvider {
    fn road(
        &mut self,
        parameters: &ParameterMap,
        scenario_name: &str,
    ) -> Result<Option<OpenDrive>, Error>;

    fn scenario(&mut self, context: &GenerationContext<'_>) -> Result<Option<Scenario>, Error>;
}

/// Files produced for one permutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedPair {
    pub scenario_file: Option<PathBuf>,
    pub road_file: Option<PathBuf>,
}

/// Stateful generation engine.
#[derive(Debug, Clone, Default)]
pub struct ScenarioGenerator {
    pub config: GenerationConfig,
    created_roads: Vec<(PathBuf, OpenDrive)>,
    counter: u64,
}

impl ScenarioGenerator {
    pub fn new(basename: impl Into<String>) -> Self {
        Self {
            config: GenerationConfig {
                basename: basename.into(),
                ..GenerationConfig::default()
            },
            created_roads: Vec::new(),
            counter: 0,
        }
    }

    pub fn counter(&self) -> u64 {
        self.counter
    }

    pub fn created_road_count(&self) -> usize {
        self.created_roads.len()
    }

    pub fn reset_counter(&mut self) {
        self.counter = 0;
    }

    pub fn set_counter(&mut self, value: u64) {
        self.counter = value;
    }

    /// Build the ordered permutation list without mutating generation state.
    pub fn plan_permutations(&self) -> Vec<ParameterMap> {
        let mut permutations = match &self.config.parameters {
            ParameterDefinitions::DictOfLists(entries) => expand_parameter_lists(entries),
            ParameterDefinitions::ListOfMaps(permutations) => permutations.clone(),
        };

        if matches!(&self.config.parameters, ParameterDefinitions::ListOfMaps(_)) {
            for expansion in &self.config.expand_permutations {
                let variants = expand_parameter_lists(expansion);
                let mut combined = Vec::with_capacity(permutations.len() * variants.len());
                for base in permutations {
                    for variant in &variants {
                        let mut merged = base.clone();
                        for (key, value) in variant.entries() {
                            merged.insert(key.clone(), value.clone());
                        }
                        combined.push(merged);
                    }
                }
                permutations = combined;
            }
        }

        permutations.retain(|permutation| {
            !self
                .config
                .excluded_permutations
                .iter()
                .any(|excluded| maps_match_keys_and_values(excluded, permutation))
        });
        permutations
    }

    /// Render the same human-readable permutation summary as the Python
    /// `print_permutations` helper.
    pub fn format_permutations(&self) -> String {
        let mut output = String::new();
        for (index, permutation) in self.plan_permutations().iter().enumerate() {
            output.push_str(&format!("Permutation: {index}\n"));
            for (key, value) in permutation.entries() {
                output.push_str(&format!("{key}: {}, ", value.python_str()));
            }
            output.push('\n');
        }
        output
    }

    /// Mirrors the Python `print_permutations` state transition while
    /// returning the printable summary instead of writing to stdout.
    pub fn print_permutations(
        &mut self,
        override_parameters: Option<ParameterDefinitions>,
    ) -> String {
        if let Some(parameters) = override_parameters
            && !parameters.is_empty()
        {
            self.config.parameters = parameters;
        }
        self.format_permutations()
    }

    /// Compute the next scenario name using the configured naming mode.
    pub fn next_scenario_name(&mut self, permutation: &ParameterMap) -> Result<String, Error> {
        let mut unsupported = |_: &ParameterMap, _: u64| {
            Err(Error::validation(
                "If user_defined is used, naming_function needs to be set",
            ))
        };
        self.next_scenario_name_with(permutation, &mut unsupported)
    }

    pub fn next_scenario_name_with<F>(
        &mut self,
        permutation: &ParameterMap,
        custom: &mut F,
    ) -> Result<String, Error>
    where
        F: for<'a> FnMut(&'a ParameterMap, u64) -> Result<String, Error>,
    {
        match self.config.naming {
            NamingMode::Numerical => {
                let name = format!("{}{}", self.config.basename, self.counter);
                self.counter += 1;
                Ok(name)
            }
            NamingMode::Parameter | NamingMode::ParameterNoLists => {
                let mut name = self.config.basename.clone();
                for (key, value) in permutation.entries() {
                    let value =
                        if self.config.naming == NamingMode::ParameterNoLists && value.is_list() {
                            let rendered = self.counter.to_string();
                            self.counter += 1;
                            rendered
                        } else {
                            value.python_str()
                        };
                    name.push_str(&self.config.name_separator);
                    name.push_str(&sanitize_name_part(key));
                    name.push('-');
                    name.push_str(&sanitize_name_part(&value));
                }
                Ok(name)
            }
            NamingMode::UserDefined => custom(permutation, self.counter),
        }
    }

    pub fn generate_all<P: ScenarioProvider>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
    ) -> Result<Vec<GeneratedPair>, Error> {
        self.generate_all_with_options(provider, generation_folder, GenerationOptions::default())
    }

    pub fn generate_all_with_options<P: ScenarioProvider>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
        options: GenerationOptions,
    ) -> Result<Vec<GeneratedPair>, Error> {
        let mut custom = |_: &ParameterMap, _: u64| {
            Err(Error::validation(
                "If user_defined is used, naming_function needs to be set",
            ))
        };
        self.generate_all_internal(provider, generation_folder.as_ref(), options, &mut custom)
    }

    pub fn generate_all_with_namer<P, F>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
        options: GenerationOptions,
        namer: &mut F,
    ) -> Result<Vec<GeneratedPair>, Error>
    where
        P: ScenarioProvider,
        F: for<'a> FnMut(&'a ParameterMap, u64) -> Result<String, Error>,
    {
        self.generate_all_internal(provider, generation_folder.as_ref(), options, namer)
    }

    fn generate_all_internal<P, F>(
        &mut self,
        provider: &mut P,
        generation_folder: &Path,
        options: GenerationOptions,
        namer: &mut F,
    ) -> Result<Vec<GeneratedPair>, Error>
    where
        P: ScenarioProvider,
        F: for<'a> FnMut(&'a ParameterMap, u64) -> Result<String, Error>,
    {
        self.apply_options(&options);
        let permutations = self.plan_permutations();
        let root = prepare_folders(generation_folder)?;
        let mut generated = Vec::with_capacity(permutations.len());
        for permutation in permutations {
            generated.push(self.generate_one(
                provider,
                generation_folder,
                &root,
                &permutation,
                namer,
            )?);
        }
        self.counter = 0;
        Ok(generated)
    }

    pub fn generate_single<P: ScenarioProvider>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
    ) -> Result<GeneratedPair, Error> {
        self.generate_single_with_namer(
            provider,
            generation_folder,
            SingleGenerationOptions::default(),
            &mut |_: &ParameterMap, _: u64| {
                Err(Error::validation(
                    "If user_defined is used, naming_function needs to be set",
                ))
            },
        )
    }

    pub fn generate_single_with_options<P: ScenarioProvider>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
        options: SingleGenerationOptions,
    ) -> Result<GeneratedPair, Error> {
        self.generate_single_with_namer(
            provider,
            generation_folder,
            options,
            &mut |_: &ParameterMap, _: u64| {
                Err(Error::validation(
                    "If user_defined is used, naming_function needs to be set",
                ))
            },
        )
    }

    pub fn generate_single_with_namer<P, F>(
        &mut self,
        provider: &mut P,
        generation_folder: impl AsRef<Path>,
        options: SingleGenerationOptions,
        namer: &mut F,
    ) -> Result<GeneratedPair, Error>
    where
        P: ScenarioProvider,
        F: for<'a> FnMut(&'a ParameterMap, u64) -> Result<String, Error>,
    {
        self.apply_options(&options.common);
        let permutations = self.plan_permutations();
        if permutations.is_empty() {
            return Err(Error::validation(
                "cannot select a permutation from an empty parameter plan",
            ));
        }
        let index = match options.order {
            SelectionOrder::First => 0,
            SelectionOrder::Middle => permutations.len() / 2,
            SelectionOrder::Random => random_index(permutations.len()),
            SelectionOrder::Index(index) => {
                if index >= permutations.len() {
                    return Err(Error::validation(format!(
                        "permutation index {index} is out of range (0..{})",
                        permutations.len()
                    )));
                }
                self.counter = index as u64;
                index
            }
        };
        let root = prepare_folders(generation_folder.as_ref())?;
        let pair = self.generate_one(
            provider,
            generation_folder.as_ref(),
            &root,
            &permutations[index],
            namer,
        )?;
        self.counter = 0;
        Ok(pair)
    }

    fn apply_options(&mut self, options: &GenerationOptions) {
        if let Some(parameters) = &options.override_parameters
            && !parameters.is_empty()
        {
            self.config.parameters = parameters.clone();
        }
        if let Some(separator) = &options.name_separator
            && !separator.is_empty()
        {
            self.config.name_separator = separator.clone();
        }
        self.config.write_relative_road_path = options.write_relative_road_path;
        self.config.prettyprint = options.prettyprint;
    }

    fn generate_one<P, F>(
        &mut self,
        provider: &mut P,
        generation_folder: &Path,
        absolute_root: &Path,
        permutation: &ParameterMap,
        namer: &mut F,
    ) -> Result<GeneratedPair, Error>
    where
        P: ScenarioProvider,
        F: for<'a> FnMut(&'a ParameterMap, u64) -> Result<String, Error>,
    {
        validate_encoding(&self.config.encoding)?;
        let scenario_name = self.next_scenario_name_with(permutation, namer)?;
        let road = provider.road(permutation, &scenario_name)?;
        let mut road_reference = None;
        if let Some(road) = road {
            if !self.config.generate_all_roads
                && let Some((previous_reference, _)) = self
                    .created_roads
                    .iter()
                    .find(|(_, previous)| previous == &road)
            {
                road_reference = Some(previous_reference.clone());
            } else {
                let road_file = absolute_root
                    .join("xodr")
                    .join(format!("{scenario_name}.xodr"));
                if let Some(parent) = road_file.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        Error::validation(format!(
                            "could not create `{}`: {error}",
                            parent.display()
                        ))
                    })?;
                }
                road.write_xml(
                    Some(&road_file),
                    self.config.prettyprint,
                    &self.config.encoding,
                )?;
                let reference = if self.config.write_relative_road_path {
                    PathBuf::from("..")
                        .join("xodr")
                        .join(format!("{scenario_name}.xodr"))
                } else {
                    road_file
                };
                self.created_roads.push((reference.clone(), road));
                road_reference = Some(reference);
            }
        }

        let context = GenerationContext {
            parameters: permutation,
            scenario_name: &scenario_name,
            road_file: road_reference.as_deref(),
        };
        let scenario_file = if let Some(scenario) = provider.scenario(&context)? {
            let scenario_file = generation_folder
                .join("xosc")
                .join(format!("{scenario_name}.xosc"));
            if let Some(parent) = scenario_file.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    Error::validation(format!("could not create `{}`: {error}", parent.display()))
                })?;
            }
            scenario.write_xml(
                &scenario_file,
                self.config.prettyprint,
                scenario.header().version(),
            )?;
            Some(scenario_file)
        } else {
            None
        };

        Ok(GeneratedPair {
            scenario_file,
            road_file: road_reference,
        })
    }
}

fn sanitize_name_part(value: &str) -> String {
    value.replace(['\\', '/'], "-")
}

fn validate_encoding(encoding: &str) -> Result<(), Error> {
    if encoding.eq_ignore_ascii_case("utf-8") || encoding.eq_ignore_ascii_case("utf8") {
        Ok(())
    } else {
        Err(Error::validation(format!(
            "encoding `{encoding}` is not supported; use UTF-8"
        )))
    }
}

fn prepare_folders(generation_folder: &Path) -> Result<PathBuf, Error> {
    let xosc = generation_folder.join("xosc");
    let xodr = generation_folder.join("xodr");
    for folder in [generation_folder, xosc.as_path(), xodr.as_path()] {
        fs::create_dir_all(folder).map_err(|error| {
            Error::validation(format!(
                "could not create generation folder `{}`: {error}",
                folder.display()
            ))
        })?;
    }
    std::path::absolute(generation_folder).map_err(|error| {
        Error::validation(format!(
            "could not resolve generation folder `{}`: {error}",
            generation_folder.display()
        ))
    })
}

fn expand_parameter_lists(definitions: &[(String, Vec<ParameterValue>)]) -> Vec<ParameterMap> {
    let counts = definitions
        .iter()
        .map(|(_, values)| values.len())
        .collect::<Vec<_>>();
    let combinations = cartesian_indices(&counts);
    combinations
        .into_iter()
        .map(|indices| {
            ParameterMap::from_entries(indices.into_iter().enumerate().map(
                |(index, value_index)| {
                    (
                        definitions[index].0.clone(),
                        definitions[index].1[value_index].clone(),
                    )
                },
            ))
        })
        .collect()
}

fn cartesian_indices(counts: &[usize]) -> Vec<Vec<usize>> {
    if counts.is_empty() {
        return vec![Vec::new()];
    }
    if counts.contains(&0) {
        return Vec::new();
    }
    let total = counts.iter().product::<usize>();
    let mut combinations = Vec::with_capacity(total);
    for flat in 0..total {
        let mut remainder = flat;
        let mut combination = vec![0; counts.len()];
        for index in (0..counts.len()).rev() {
            combination[index] = remainder % counts[index];
            remainder /= counts[index];
        }
        combinations.push(combination);
    }
    combinations
}

fn maps_equal(left: &[(String, ParameterValue)], right: &[(String, ParameterValue)]) -> bool {
    left.len() == right.len()
        && left.iter().all(|(key, value)| {
            right
                .iter()
                .find(|(other_key, _)| other_key == key)
                .is_some_and(|(_, other)| value == other)
        })
}

fn maps_match_keys_and_values(left: &ParameterMap, right: &ParameterMap) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .all(|(key, value)| right.get(key).is_some_and(|other| other == value))
}

fn random_index(length: usize) -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let seed = nanos ^ u128::from(std::process::id());
    ((seed.wrapping_mul(6_364_136_223_846_793_005)) % length as u128) as usize
}
