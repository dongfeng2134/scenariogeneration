use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::license::required_attribute;

const APPROVED_CATALOGS: &[&str] = &[
    "VehicleCatalog",
    "ControllerCatalog",
    "PedestrianCatalog",
    "MiscObjectCatalog",
    "EnvironmentCatalog",
    "ManeuverCatalog",
    "TrajectoryCatalog",
    "RouteCatalog",
];

/// Scenario catalog location collection.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    catalogs: Vec<(String, String)>,
}

impl Catalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn catalogs(&self) -> &[(String, String)] {
        &self.catalogs
    }

    pub fn add_catalog(
        &mut self,
        name: impl Into<String>,
        path: impl Into<String>,
    ) -> Result<&mut Self, Error> {
        let name = name.into();
        if !APPROVED_CATALOGS.contains(&name.as_str()) {
            return Err(Error::validation(format!(
                "Not a correct catalog, approved catalogs are: {}.",
                APPROVED_CATALOGS.join(", ")
            )));
        }
        let path = path.into();
        if let Some(existing) = self.catalogs.iter_mut().find(|(key, _)| *key == name) {
            existing.1 = path;
        } else {
            self.catalogs.push((name, path));
        }
        Ok(self)
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        writer
            .write_event(Event::Start(BytesStart::new("CatalogLocations")))
            .map_err(|error| Error::xml(format!("failed to write CatalogLocations: {error}")))?;
        for (name, path) in &self.catalogs {
            writer
                .write_event(Event::Start(BytesStart::new(name.as_str())))
                .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))?;
            let mut directory = BytesStart::new("Directory");
            directory.push_attribute(("path", path.as_str()));
            writer
                .write_event(Event::Empty(directory))
                .map_err(|error| Error::xml(format!("failed to write Directory: {error}")))?;
            writer
                .write_event(Event::End(BytesEnd::new(name.as_str())))
                .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("CatalogLocations")))
            .map_err(|error| Error::xml(format!("failed to write CatalogLocations: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("CatalogLocations") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `CatalogLocations`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let mut catalog = Self::new();
        for name in APPROVED_CATALOGS {
            if let Some(element) = root
                .children()
                .find(|child| child.is_element() && child.has_tag_name(*name))
            {
                let directory = element
                    .children()
                    .find(|child| child.is_element() && child.has_tag_name("Directory"))
                    .ok_or_else(|| Error::missing_field("Directory", name))?;
                catalog.catalogs.push((
                    (*name).to_owned(),
                    required_attribute(directory, "path")?.to_owned(),
                ));
            }
        }
        Ok(catalog)
    }
}

impl PartialEq for Catalog {
    fn eq(&self, other: &Self) -> bool {
        self.catalogs.len() == other.catalogs.len()
            && self
                .catalogs
                .iter()
                .all(|(name, path)| other.catalogs.iter().any(|(n, p)| n == name && p == path))
    }
}

impl Eq for Catalog {}
