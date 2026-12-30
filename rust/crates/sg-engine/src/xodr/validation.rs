use std::cell::RefCell;

use xsd_schema::validation::{
    CollectingValidationSink, SchemaValidator, SchemaValidity, ValidationFlags, drive_quick_xml,
};
use xsd_schema::{SchemaError, SchemaLoader, SchemaResult, SchemaSet, SchemaSetBuilder};

use crate::error::Error;

const OPENDRIVE_1_8_CORE: &str = include_str!("../../schemas/opendrive_1_8_core.xsd");
const OPENDRIVE_1_8_JUNCTION: &str = include_str!("../../schemas/opendrive_1_8_junction.xsd");
const OPENDRIVE_1_8_LANE: &str = include_str!("../../schemas/opendrive_1_8_lane.xsd");
const OPENDRIVE_1_8_OBJECT: &str = include_str!("../../schemas/opendrive_1_8_object.xsd");
const OPENDRIVE_1_8_RAILROAD: &str = include_str!("../../schemas/opendrive_1_8_railroad.xsd");
const OPENDRIVE_1_8_ROAD: &str = include_str!("../../schemas/opendrive_1_8_road.xsd");
const OPENDRIVE_1_8_SIGNAL: &str = include_str!("../../schemas/opendrive_1_8_signal.xsd");

const OPENDRIVE_1_9_CORE: &str = include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Core.xsd");
const OPENDRIVE_1_9_JUNCTION: &str =
    include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Junction.xsd");
const OPENDRIVE_1_9_LANE: &str = include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Lane.xsd");
const OPENDRIVE_1_9_OBJECT: &str = include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Object.xsd");
const OPENDRIVE_1_9_RAILROAD: &str =
    include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Railroad.xsd");
const OPENDRIVE_1_9_ROAD: &str = include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Road.xsd");
const OPENDRIVE_1_9_SIGNAL: &str = include_str!("../../schemas/opendrive_1_9/OpenDRIVE_Signal.xsd");

const OPENDRIVE_SCHEMAS: &[(&str, &str)] = &[
    ("opendrive_1_8_core.xsd", OPENDRIVE_1_8_CORE),
    ("opendrive_1_8_junction.xsd", OPENDRIVE_1_8_JUNCTION),
    ("opendrive_1_8_lane.xsd", OPENDRIVE_1_8_LANE),
    ("opendrive_1_8_object.xsd", OPENDRIVE_1_8_OBJECT),
    ("opendrive_1_8_railroad.xsd", OPENDRIVE_1_8_RAILROAD),
    ("opendrive_1_8_road.xsd", OPENDRIVE_1_8_ROAD),
    ("opendrive_1_8_signal.xsd", OPENDRIVE_1_8_SIGNAL),
    ("OpenDRIVE_Core.xsd", OPENDRIVE_1_9_CORE),
    ("OpenDRIVE_Junction.xsd", OPENDRIVE_1_9_JUNCTION),
    ("OpenDRIVE_Lane.xsd", OPENDRIVE_1_9_LANE),
    ("OpenDRIVE_Object.xsd", OPENDRIVE_1_9_OBJECT),
    ("OpenDRIVE_Railroad.xsd", OPENDRIVE_1_9_RAILROAD),
    ("OpenDRIVE_Road.xsd", OPENDRIVE_1_9_ROAD),
    ("OpenDRIVE_Signal.xsd", OPENDRIVE_1_9_SIGNAL),
];

#[derive(Debug)]
struct EmbeddedOpenDriveLoader;

impl SchemaLoader for EmbeddedOpenDriveLoader {
    fn load(&self, location: &str) -> SchemaResult<String> {
        let name = location.rsplit(['/', '\\']).next().unwrap_or(location);
        OPENDRIVE_SCHEMAS
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, content)| (*content).to_owned())
            .ok_or_else(|| {
                SchemaError::resolution(format!("embedded OpenDRIVE schema `{name}` was not found"))
            })
    }

    fn can_load(&self, location: &str) -> bool {
        let name = location.rsplit(['/', '\\']).next().unwrap_or(location);
        OPENDRIVE_SCHEMAS
            .iter()
            .any(|(candidate, _)| *candidate == name)
    }

    fn priority(&self) -> i32 {
        100
    }
}

fn compile_schema(xml: &str, name: &str) -> Result<SchemaSet, String> {
    let builder = SchemaSetBuilder::xsd11_with_loader(Box::new(EmbeddedOpenDriveLoader));
    let builder = builder
        .add_source(xml, &format!("memory://opendrive/{name}"))
        .map_err(|error| error.to_string())?;
    let compiled = builder.compile().map_err(|error| error.to_string())?;
    Ok(compiled.into_schema_set())
}

thread_local! {
    static CACHED_OPENDRIVE_1_8: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
    static CACHED_OPENDRIVE_1_9: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
}

/// Validate an OpenDRIVE XML document against the embedded 1.8 or 1.9 core
/// schema.
pub fn validate_schema_xml(xml: &str) -> Result<bool, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let root = document.root_element();
    if !root.has_tag_name("OpenDRIVE") {
        return Ok(false);
    }
    let Some(header) = root
        .children()
        .find(|child| child.is_element() && child.has_tag_name("header"))
    else {
        return Ok(false);
    };
    let Some(major) = header.attribute("revMajor") else {
        return Ok(false);
    };
    let Some(minor) = header.attribute("revMinor") else {
        return Ok(false);
    };
    let slot = match (major, minor) {
        ("1", "8") => &CACHED_OPENDRIVE_1_8,
        ("1", "9") => &CACHED_OPENDRIVE_1_9,
        _ => {
            return Err(Error::validation(format!(
                "OpenDRIVE version {major}.{minor} does not exist in the schema files provided."
            )));
        }
    };
    let validation_xml = crate::format::validation_copy(xml)?;
    slot.with(|cell| {
        let mut cell = cell.borrow_mut();
        let cached = cell.get_or_insert_with(|| match minor {
            "8" => compile_schema(OPENDRIVE_1_8_CORE, "opendrive_1_8_core.xsd"),
            _ => compile_schema(OPENDRIVE_1_9_CORE, "OpenDRIVE_Core.xsd"),
        });
        match cached {
            Ok(schema) => validate_instance(schema, &validation_xml),
            Err(message) => Err(Error::validation(format!(
                "could not compile OpenDRIVE 1.{minor} schema: {message}"
            ))),
        }
    })
}

fn validate_instance(schema: &SchemaSet, xml: &str) -> Result<bool, Error> {
    let validator = SchemaValidator::new(schema, ValidationFlags::default());
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let mut runtime = validator.start_run(CollectingValidationSink {
        errors: &mut errors,
        warnings: &mut warnings,
    });
    let outcome = drive_quick_xml(xml.as_bytes(), &mut runtime, schema)
        .map_err(|error| Error::xml(format!("failed to validate XML: {error}")))?;
    drop(runtime);
    Ok(errors.is_empty() && outcome.root_validity == Some(SchemaValidity::Valid))
}
