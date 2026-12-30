use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::thread::LocalKey;

use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event as XmlEvent};
use xsd_schema::validation::{
    CollectingValidationSink, SchemaValidator, SchemaValidity, ValidationFlags, drive_quick_xml,
};
use xsd_schema::{SchemaSet, load_and_process_schema};

use crate::error::Error;

use super::ParameterValueDistribution;
use super::catalog_reference::CatalogReference;
use super::controller::Controller;
use super::misc_object::MiscObject;
use super::parameter_declarations::ParameterDeclarations;
use super::pedestrian::Pedestrian;
use super::position_navigation::{Route, Trajectory};
use super::scenario::Scenario;
use super::storyboard::Maneuver;
use super::utilities::{CatalogFile, Environment};
use super::vehicle::Vehicle;

const XOSC_SCHEMA_1_0: &str = include_str!("../../schemas/OpenSCENARIO_1_0.xsd");
const XOSC_SCHEMA_1_1: &str = include_str!("../../schemas/OpenSCENARIO_1_1.xsd");
const XOSC_SCHEMA_1_2: &str = include_str!("../../schemas/OpenSCENARIO_1_2.xsd");
const XOSC_SCHEMA_1_3: &str = include_str!("../../schemas/OpenSCENARIO_1_3_1.xsd");
const XOSC_SCHEMA_1_4: &str = include_str!("../../schemas/OpenSCENARIO_1_4.xsd");

/// One entry loaded from an OpenSCENARIO catalog.
#[derive(Debug, Clone, PartialEq)]
pub enum CatalogObject {
    Vehicle(Vehicle),
    Pedestrian(Pedestrian),
    Controller(Controller),
    MiscObject(MiscObject),
    Environment(Environment),
    Maneuver(Maneuver),
    Trajectory(Trajectory),
    Route(Route),
}

/// One of the three supported OpenSCENARIO file kinds.
#[expect(
    clippy::large_enum_variant,
    reason = "document kinds stay inline to preserve the public parser API"
)]
#[derive(Debug, Clone)]
pub enum OpenScenarioDocument {
    Scenario(Scenario),
    Catalog(CatalogFile),
    ParameterValueDistribution(ParameterValueDistribution),
}

impl OpenScenarioDocument {
    pub fn to_xml(&self, version: super::OpenScenarioVersion) -> Result<String, Error> {
        match self {
            Self::Scenario(value) => value.to_xml(version),
            Self::Catalog(value) => value.to_xml(),
            Self::ParameterValueDistribution(value) => value.to_xml(version),
        }
    }
}

/// Stateful catalog loader matching the Python `CatalogLoader` workflow.
#[derive(Debug, Clone, Default)]
pub struct CatalogLoader {
    catalogs: Vec<(String, String)>,
}

impl CatalogLoader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_catalog(
        &mut self,
        catalog_name: impl Into<String>,
        catalog_path: impl AsRef<Path>,
    ) -> Result<(), Error> {
        let catalog_name = catalog_name.into();
        let filename = catalog_path.as_ref().join(format!("{catalog_name}.xosc"));
        let xml = fs::read_to_string(&filename).map_err(|error| {
            Error::validation(format!(
                "could not read catalog `{}`: {error}",
                filename.display()
            ))
        })?;
        if let Some(existing) = self.loaded_catalog_mut(&catalog_name) {
            *existing = xml;
        } else {
            self.catalogs.push((catalog_name, xml));
        }
        Ok(())
    }

    pub fn load_catalog_reference(
        &mut self,
        reference: &CatalogReference,
        catalog_path: impl AsRef<Path>,
    ) -> Result<(), Error> {
        self.load_catalog(reference.catalog_name(), catalog_path)
    }

    pub fn parse(&self, reference: &CatalogReference) -> Result<CatalogObject, Error> {
        let xml = self
            .catalogs
            .iter()
            .find(|(name, _)| name == reference.catalog_name())
            .map(|(_, xml)| xml.as_str())
            .ok_or_else(|| {
                Error::named_exception(
                    "NoCatalogFoundError",
                    format!("Catalog {} is not loaded yet.", reference.catalog_name()),
                )
            })?;
        parse_catalog_entry(xml, reference)
    }

    pub fn read_entry(
        &mut self,
        reference: &CatalogReference,
        catalog_path: impl AsRef<Path>,
    ) -> Result<CatalogObject, Error> {
        self.load_catalog_reference(reference, catalog_path)?;
        self.parse(reference)
    }

    fn loaded_catalog_mut(&mut self, name: &str) -> Option<&mut String> {
        self.catalogs
            .iter_mut()
            .find(|(catalog, _)| catalog == name)
            .map(|(_, xml)| xml)
    }
}

/// Load and return one entry from an OpenSCENARIO catalog file.
pub fn read_catalog(
    reference: &CatalogReference,
    catalog_path: impl AsRef<Path>,
) -> Result<CatalogObject, Error> {
    let mut loader = CatalogLoader::new();
    loader.read_entry(reference, catalog_path)
}

/// Read the first parameter declaration list from an `.xosc` file.
pub fn read_parameter_declarations(
    file_path: impl AsRef<Path>,
) -> Result<ParameterDeclarations, Error> {
    let path = file_path.as_ref();
    let xml = fs::read_to_string(path).map_err(|error| {
        Error::validation(format!("could not read `{}`: {error}", path.display()))
    })?;
    let document = roxmltree::Document::parse(&xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let node = document
        .root_element()
        .children()
        .find(|child| child.is_element() && child.has_tag_name("ParameterDeclarations"))
        .ok_or_else(|| Error::missing_field("ParameterDeclarations", "OpenSCENARIO"))?;
    ParameterDeclarations::parse_xml(&render_node(node)?)
}

/// Validate that an XML document is structurally compatible with the
/// supported OpenSCENARIO versions.
pub fn validate_schema_xml(xml: &str) -> Result<bool, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let root = document.root_element();
    if !root.has_tag_name("OpenSCENARIO") {
        return Ok(false);
    }
    let Some(header) = root
        .children()
        .find(|child| child.is_element() && child.has_tag_name("FileHeader"))
    else {
        return Ok(false);
    };
    let Some(major) = header.attribute("revMajor") else {
        return Ok(false);
    };
    let Some(minor) = header.attribute("revMinor") else {
        return Ok(false);
    };
    if major != "1" || !matches!(minor, "0" | "1" | "2" | "3" | "4") {
        return Err(Error::validation(format!(
            "OpenSCENARIO version {major}.{minor} does not exist in the schema files provided."
        )));
    }
    validate_with_version(minor, xml)
}

fn validate_instance(schema: &SchemaSet, xml: &str) -> Result<bool, Error> {
    let validation_xml = crate::format::validation_copy(xml)?;
    let validator = SchemaValidator::new(schema, ValidationFlags::default());
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let mut runtime = validator.start_run(CollectingValidationSink {
        errors: &mut errors,
        warnings: &mut warnings,
    });
    let outcome = drive_quick_xml(validation_xml.as_bytes(), &mut runtime, schema)
        .map_err(|error| Error::xml(format!("failed to validate XML: {error}")))?;
    drop(runtime);
    Ok(errors.is_empty() && outcome.root_validity == Some(SchemaValidity::Valid))
}

fn compile_schema(xsd: &str, name: &str) -> Result<SchemaSet, String> {
    let mut schema = SchemaSet::new();
    load_and_process_schema(xsd.as_bytes(), name, &mut schema, None)
        .map_err(|error| error.to_string())?;
    Ok(schema)
}

thread_local! {
    static CACHED_XOSC_1_0: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
    static CACHED_XOSC_1_1: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
    static CACHED_XOSC_1_2: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
    static CACHED_XOSC_1_3: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
    static CACHED_XOSC_1_4: RefCell<Option<Result<SchemaSet, String>>> =
        const { RefCell::new(None) };
}

fn validate_with_version(minor: &str, xml: &str) -> Result<bool, Error> {
    match minor {
        "0" => validate_using_slot(
            &CACHED_XOSC_1_0,
            minor,
            XOSC_SCHEMA_1_0,
            "OpenSCENARIO_1_0.xsd",
            xml,
        ),
        "1" => validate_using_slot(
            &CACHED_XOSC_1_1,
            minor,
            XOSC_SCHEMA_1_1,
            "OpenSCENARIO_1_1.xsd",
            xml,
        ),
        "2" => validate_using_slot(
            &CACHED_XOSC_1_2,
            minor,
            XOSC_SCHEMA_1_2,
            "OpenSCENARIO_1_2.xsd",
            xml,
        ),
        "3" => validate_using_slot(
            &CACHED_XOSC_1_3,
            minor,
            XOSC_SCHEMA_1_3,
            "OpenSCENARIO_1_3_1.xsd",
            xml,
        ),
        "4" => validate_using_slot(
            &CACHED_XOSC_1_4,
            minor,
            XOSC_SCHEMA_1_4,
            "OpenSCENARIO_1_4.xsd",
            xml,
        ),
        _ => Err(Error::validation(format!(
            "OpenSCENARIO version 1.{minor} does not exist in the schema files provided."
        ))),
    }
}

fn validate_using_slot(
    slot: &'static LocalKey<RefCell<Option<Result<SchemaSet, String>>>>,
    minor: &str,
    xsd: &'static str,
    name: &'static str,
    xml: &str,
) -> Result<bool, Error> {
    slot.with(|cell| {
        let mut cell = cell.borrow_mut();
        let cached = cell.get_or_insert_with(|| compile_schema(xsd, name));
        match cached {
            Ok(schema) => validate_instance(schema, xml),
            Err(message) => Err(Error::validation(format!(
                "could not compile OpenSCENARIO 1.{minor} schema: {message}"
            ))),
        }
    })
}

/// Parse a scenario, catalog or parameter value distribution file.
pub fn parse_open_scenario(file_path: impl AsRef<Path>) -> Result<OpenScenarioDocument, Error> {
    let path = file_path.as_ref();
    let xml = fs::read_to_string(path).map_err(|error| {
        Error::validation(format!("could not read `{}`: {error}", path.display()))
    })?;
    if !validate_schema_xml(&xml)? {
        return Err(Error::validation(
            "The provided file is not on a OpenSCENARIO compatible format.",
        ));
    }
    let document = roxmltree::Document::parse(&xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let root = document.root_element();
    if root
        .children()
        .any(|child| child.is_element() && child.has_tag_name("ParameterValueDistribution"))
    {
        let version = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("FileHeader"))
            .and_then(|header| header.attribute("revMinor"))
            .and_then(|minor| minor.parse::<i32>().ok())
            .map(|minor| super::OpenScenarioVersion::new(1, minor))
            .unwrap_or_else(super::OpenScenarioVersion::latest);
        return ParameterValueDistribution::parse_xml(&xml, version)
            .map(OpenScenarioDocument::ParameterValueDistribution);
    }
    if root
        .children()
        .any(|child| child.is_element() && child.has_tag_name("Catalog"))
    {
        let mut catalog = CatalogFile::new();
        catalog.open_catalog(path)?;
        return Ok(OpenScenarioDocument::Catalog(catalog));
    }
    if root
        .children()
        .any(|child| child.is_element() && child.has_tag_name("Storyboard"))
    {
        return Scenario::parse_xml(&xml).map(OpenScenarioDocument::Scenario);
    }
    Err(Error::named_exception(
        "NotAValidElement",
        "The provided file is not on a OpenSCENARIO compatible format.",
    ))
}

fn parse_catalog_entry(
    catalog_xml: &str,
    reference: &CatalogReference,
) -> Result<CatalogObject, Error> {
    let document = roxmltree::Document::parse(catalog_xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let catalog = document
        .root_element()
        .children()
        .find(|child| child.is_element() && child.has_tag_name("Catalog"))
        .ok_or_else(|| Error::missing_field("Catalog", "OpenSCENARIO"))?;
    for entry in catalog.children().filter(roxmltree::Node::is_element) {
        let name = entry.attribute("name").unwrap_or("");
        if name != reference.entry_name() {
            continue;
        }
        let xml = render_node(entry)?;
        return match entry.tag_name().name() {
            "Vehicle" => Vehicle::parse_xml(&xml).map(CatalogObject::Vehicle),
            "Pedestrian" => Pedestrian::parse_xml(&xml).map(CatalogObject::Pedestrian),
            "Controller" => Controller::parse_xml(&xml).map(CatalogObject::Controller),
            "MiscObject" => MiscObject::parse_xml(&xml).map(CatalogObject::MiscObject),
            "Environment" => Environment::parse_xml(&xml, super::OpenScenarioVersion::latest())
                .map(CatalogObject::Environment),
            "Maneuver" => Maneuver::parse_xml(&xml, super::OpenScenarioVersion::latest())
                .map(CatalogObject::Maneuver),
            "Trajectory" => Trajectory::parse_xml(&xml, super::OpenScenarioVersion::latest())
                .map(CatalogObject::Trajectory),
            "Route" => Route::parse_xml(&xml, super::OpenScenarioVersion::latest())
                .map(CatalogObject::Route),
            _ => Err(Error::named_exception(
                "NotImplementedError",
                "This catalogtype is not supported yet.",
            )),
        };
    }
    Err(Error::named_exception(
        "NoCatalogFoundError",
        format!(
            "A catalog entry with the name {} could not be found in the given Catalog.",
            reference.entry_name()
        ),
    ))
}

fn render_node(node: roxmltree::Node<'_, '_>) -> Result<String, Error> {
    let mut writer = Writer::new(Vec::new());
    append_node(&mut writer, node)?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

fn append_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(XmlEvent::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in node.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(XmlEvent::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else if let Some(text) = node.text()
        && !text.is_empty()
    {
        writer
            .write_event(XmlEvent::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        writer
            .write_event(XmlEvent::Text(quick_xml::events::BytesText::new(text)))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        writer
            .write_event(XmlEvent::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(XmlEvent::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}
