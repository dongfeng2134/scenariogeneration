use std::path::{Path, PathBuf};

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesStart, Event};

use crate::error::Error;

use super::super::controller::Controller;
use super::super::diagnostics::Warning;
use super::super::file_header::FileHeader;
use super::super::license::required_attribute;
use super::super::misc_object::MiscObject;
use super::super::pedestrian::Pedestrian;
use super::super::position_navigation::{Route, Trajectory};
use super::super::properties::Properties;
use super::super::storyboard::Maneuver;
use super::super::vehicle::Vehicle;
use super::super::version::OpenScenarioVersion;
use super::environment::Environment;
use super::xml;

const XMLNS: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XSI: &str = "OpenScenario.xsd";

/// Renderable object that can be inserted into an OpenSCENARIO catalog.
pub trait CatalogEntry {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error>;
}

impl CatalogEntry for Controller {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        let rendered = self.to_xml(version)?;
        Ok((rendered.xml().to_owned(), rendered.warnings().to_vec()))
    }
}

impl CatalogEntry for Vehicle {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        let rendered = self.to_xml(version)?;
        Ok((rendered.xml().to_owned(), rendered.warnings().to_vec()))
    }
}

impl CatalogEntry for Pedestrian {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        let rendered = self.to_xml(version)?;
        Ok((rendered.xml().to_owned(), rendered.warnings().to_vec()))
    }
}

impl CatalogEntry for MiscObject {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        let rendered = self.to_xml(version)?;
        Ok((rendered.xml().to_owned(), rendered.warnings().to_vec()))
    }
}

impl CatalogEntry for Route {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        self.to_xml_with_warnings(version)
    }
}

impl CatalogEntry for Trajectory {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        self.to_xml_with_warnings(version)
    }
}

impl CatalogEntry for Environment {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        self.to_xml_with_warnings(version)
    }
}

impl CatalogEntry for Maneuver {
    fn catalog_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        self.to_xml_with_warnings(version)
    }
}

/// Read/write support for OpenSCENARIO catalog files.
#[derive(Debug, Clone)]
pub struct CatalogFile {
    prettyprint: bool,
    encoding: String,
    filename: Option<PathBuf>,
    version: OpenScenarioVersion,
    header: Option<FileHeader>,
    catalog_name: Option<String>,
    entries: Vec<String>,
    warnings: Vec<String>,
}

impl Default for CatalogFile {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for CatalogFile {
    fn eq(&self, other: &Self) -> bool {
        self.version == other.version
            && self.header == other.header
            && self.catalog_name == other.catalog_name
            && self.entries == other.entries
    }
}

impl Eq for CatalogFile {}

impl CatalogFile {
    pub fn new() -> Self {
        Self {
            prettyprint: true,
            encoding: "utf-8".to_owned(),
            filename: None,
            version: OpenScenarioVersion::latest(),
            header: None,
            catalog_name: None,
            entries: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn with_prettyprint(mut self, prettyprint: bool) -> Self {
        self.prettyprint = prettyprint;
        self
    }

    pub fn with_encoding(mut self, encoding: impl Into<String>) -> Self {
        self.encoding = encoding.into();
        self
    }

    pub fn with_version(mut self, version: OpenScenarioVersion) -> Self {
        self.version = version;
        self
    }

    pub fn set_version(&mut self, version: OpenScenarioVersion) {
        self.version = version;
    }

    pub fn prettyprint(&self) -> bool {
        self.prettyprint
    }

    pub fn encoding(&self) -> &str {
        &self.encoding
    }

    pub fn filename(&self) -> Option<&Path> {
        self.filename.as_deref()
    }

    pub fn version(&self) -> OpenScenarioVersion {
        self.version
    }

    pub fn catalog_name(&self) -> Option<&str> {
        self.catalog_name.as_deref()
    }

    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    pub fn create_catalog(
        &mut self,
        filename: impl AsRef<Path>,
        catalog_type: impl Into<String>,
        description: impl Into<String>,
        author: impl Into<String>,
    ) -> Result<(), Error> {
        self.create_catalog_with_metadata(
            filename,
            catalog_type,
            description,
            author,
            None,
            None,
            None,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the catalog creation metadata surface"
    )]
    pub fn create_catalog_with_metadata(
        &mut self,
        filename: impl AsRef<Path>,
        catalog_type: impl Into<String>,
        description: impl Into<String>,
        author: impl Into<String>,
        license: Option<super::super::license::License>,
        creation_date: Option<String>,
        properties: Option<Properties>,
    ) -> Result<(), Error> {
        self.filename = Some(filename.as_ref().to_path_buf());
        let mut header = FileHeader::new(author, description, self.version);
        if let Some(license) = license {
            header = header.with_license(license);
        }
        if let Some(creation_date) = creation_date {
            header = header.with_creation_date(creation_date);
        }
        if let Some(properties) = properties {
            header = header.with_properties(properties);
        }
        self.header = Some(header);
        self.catalog_name = Some(catalog_type.into());
        self.entries.clear();
        self.warnings.clear();
        Ok(())
    }

    pub fn open_catalog(&mut self, filename: impl AsRef<Path>) -> Result<(), Error> {
        let filename = filename.as_ref();
        let xml = std::fs::read_to_string(filename).map_err(|error| {
            Error::validation(format!(
                "could not read catalog `{}`: {error}",
                filename.display()
            ))
        })?;
        let document = xml::parse_document(&xml)?;
        let root = document.root_element();
        let header_node = xml::child(root, "FileHeader")?;
        let header = FileHeader::parse_xml(&xml::node_xml(header_node)?)?;
        let catalog = xml::child(root, "Catalog")?;
        let catalog_name = required_attribute(catalog, "name")?.to_owned();
        let entries = catalog
            .children()
            .filter(roxmltree::Node::is_element)
            .map(xml::node_xml)
            .collect::<Result<Vec<_>, _>>()?;
        self.version = header.version();
        self.header = Some(header);
        self.catalog_name = Some(catalog_name);
        self.entries = entries;
        self.filename = Some(filename.to_path_buf());
        self.warnings.clear();
        Ok(())
    }

    pub fn add_xml_to_catalog(
        &mut self,
        entry_xml: String,
        entry_version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if self.catalog_name.is_none() {
            return Err(Error::validation("No file has been created or opened"));
        }
        if self.version.minor() != entry_version.minor() {
            self.warnings.push(
                "The Catalog and the added object does not have the same OpenSCENARIO version."
                    .to_owned(),
            );
        }
        let document = xml::parse_document(&entry_xml)?;
        let root = document.root_element();
        let mut writer = Writer::new(Vec::new());
        super::xml::write_xml(&mut writer, &xml::node_xml(root)?)?;
        self.entries.push(xml::finish(writer)?);
        Ok(())
    }

    pub fn add_to_catalog(&mut self, entry: &impl CatalogEntry) -> Result<&mut Self, Error> {
        if self.catalog_name.is_none() {
            return Err(Error::validation("No file has been created or opened"));
        }
        let (entry_xml, warnings) = entry.catalog_xml(self.version)?;
        self.warnings
            .extend(warnings.iter().map(|warning| warning.message().to_owned()));
        self.add_xml_to_catalog(entry_xml, self.version)?;
        Ok(self)
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if !self.encoding.eq_ignore_ascii_case("utf-8")
            && !self.encoding.eq_ignore_ascii_case("utf8")
        {
            return Err(Error::validation(format!(
                "catalog encoding `{}` is not supported; use UTF-8",
                self.encoding
            )));
        }
        let header = self
            .header
            .as_ref()
            .ok_or_else(|| Error::validation("No file has been created or opened"))?;
        let catalog_name = self
            .catalog_name
            .as_deref()
            .ok_or_else(|| Error::validation("No file has been created or opened"))?;
        let mut writer = if self.prettyprint {
            Writer::new_with_indent(Vec::new(), b' ', 4)
        } else {
            Writer::new(Vec::new())
        };
        if self.prettyprint {
            writer
                .write_event(Event::Decl(BytesDecl::new(
                    "1.0",
                    Some(self.encoding.as_str()),
                    None,
                )))
                .map_err(|error| Error::xml(format!("failed to write XML declaration: {error}")))?;
        }
        let mut root = BytesStart::new("OpenSCENARIO");
        root.push_attribute(("xmlns:xsi", XMLNS));
        root.push_attribute((
            "xsi:noNamespaceSchemaLocation",
            format!("../../{XSI}").as_str(),
        ));
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write OpenSCENARIO: {error}")))?;
        xml::write_xml(&mut writer, &header.to_xml()?)?;
        let mut catalog = BytesStart::new("Catalog");
        catalog.push_attribute(("name", catalog_name));
        writer
            .write_event(Event::Start(catalog))
            .map_err(|error| Error::xml(format!("failed to write Catalog: {error}")))?;
        for entry in &self.entries {
            xml::write_xml(&mut writer, entry)?;
        }
        xml::end(&mut writer, "Catalog")?;
        xml::end(&mut writer, "OpenSCENARIO")?;
        let mut rendered = xml::finish(writer)?;
        if self.prettyprint && !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        Ok(rendered)
    }

    pub fn dump(&self) -> Result<(), Error> {
        let filename = self
            .filename
            .as_ref()
            .ok_or_else(|| Error::validation("No file has been created or opened"))?;
        let xml = self.to_xml()?;
        if let Some(parent) = filename.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|error| {
                Error::validation(format!(
                    "could not create catalog directory `{}`: {error}",
                    parent.display()
                ))
            })?;
        }
        std::fs::write(filename, xml).map_err(|error| {
            Error::validation(format!(
                "could not write catalog `{}`: {error}",
                filename.display()
            ))
        })
    }

    pub fn append_entry(
        filename: impl AsRef<Path>,
        entry: &impl CatalogEntry,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        let mut file = Self::new().with_version(version);
        file.open_catalog(filename)?;
        file.add_to_catalog(entry)?;
        file.dump()
    }

    pub fn dump_entry(
        filename: impl AsRef<Path>,
        catalog_type: &str,
        description: &str,
        author: &str,
        entry: &impl CatalogEntry,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        let mut file = Self::new().with_version(version);
        file.create_catalog(filename, catalog_type, description, author)?;
        file.add_to_catalog(entry)?;
        file.dump()
    }
}

macro_rules! catalog_dump_methods {
    ($type:ty) => {
        impl $type {
            pub fn dump_to_catalog(
                &self,
                filename: impl AsRef<Path>,
                catalog_type: &str,
                description: &str,
                author: &str,
                version: OpenScenarioVersion,
            ) -> Result<(), Error> {
                CatalogFile::dump_entry(filename, catalog_type, description, author, self, version)
            }

            pub fn append_to_catalog(
                &self,
                filename: impl AsRef<Path>,
                version: OpenScenarioVersion,
            ) -> Result<(), Error> {
                CatalogFile::append_entry(filename, self, version)
            }
        }
    };
}

catalog_dump_methods!(Controller);
catalog_dump_methods!(Vehicle);
catalog_dump_methods!(Pedestrian);
catalog_dump_methods!(MiscObject);
catalog_dump_methods!(Route);
catalog_dump_methods!(Trajectory);
catalog_dump_methods!(Environment);
catalog_dump_methods!(Maneuver);
