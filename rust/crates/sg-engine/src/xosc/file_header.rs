use std::str::FromStr;

use chrono::{Local, Timelike};
use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

use super::license::{License, required_attribute};
use super::properties::Properties;
use super::version::OpenScenarioVersion;

/// The OpenSCENARIO FileHeader model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHeader {
    author: String,
    description: String,
    version: OpenScenarioVersion,
    creation_date: Option<String>,
    license: Option<License>,
    properties: Option<Properties>,
}

impl FileHeader {
    pub fn new(
        author: impl Into<String>,
        description: impl Into<String>,
        version: OpenScenarioVersion,
    ) -> Self {
        Self {
            author: author.into(),
            description: description.into(),
            version,
            creation_date: None,
            license: None,
            properties: None,
        }
    }

    pub fn with_creation_date(mut self, creation_date: impl Into<String>) -> Self {
        self.creation_date = Some(creation_date.into());
        self
    }

    pub fn with_license(mut self, license: License) -> Self {
        self.license = Some(license);
        self
    }

    pub fn with_properties(mut self, properties: Properties) -> Self {
        self.properties = Some(properties);
        self
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn version(&self) -> OpenScenarioVersion {
        self.version
    }

    pub fn set_version(&mut self, version: OpenScenarioVersion) {
        self.version = version;
    }

    pub fn creation_date(&self) -> Option<&str> {
        self.creation_date.as_deref()
    }

    pub fn license(&self) -> Option<&License> {
        self.license.as_ref()
    }

    pub fn properties(&self) -> Option<&Properties> {
        self.properties.as_ref()
    }

    /// Return attributes in the order used by the Python ElementTree API.
    pub fn attributes(&self) -> Vec<(String, String)> {
        let creation_date = self
            .creation_date
            .clone()
            .unwrap_or_else(current_local_date);
        vec![
            ("description".to_owned(), self.description.clone()),
            ("author".to_owned(), self.author.clone()),
            ("revMajor".to_owned(), self.version.major().to_string()),
            ("revMinor".to_owned(), self.version.minor().to_string()),
            ("date".to_owned(), creation_date),
        ]
    }

    /// Serialize the header using the stored date, or the current local date
    /// when the header does not contain one.
    pub fn to_xml(&self) -> Result<String, Error> {
        let creation_date = self
            .creation_date
            .clone()
            .unwrap_or_else(current_local_date);
        self.to_xml_at(&creation_date)
    }

    /// Serialize the header with an explicit timestamp. This is the
    /// deterministic entry point for tests and callers that own time input.
    pub fn to_xml_at(&self, creation_date: &str) -> Result<String, Error> {
        if self.license.is_some() && !self.version.supports_at_least(1, 1) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "License in FileHeader was introduced in OSC 1.1",
            ));
        }
        if self.properties.is_some() && !self.version.supports_at_least(1, 2) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Properties in FileHeader was introduced in OSC 1.2",
            ));
        }

        let mut writer = Writer::new(Vec::new());
        let mut root = BytesStart::new("FileHeader");
        root.push_attribute(("description", self.description.as_str()));
        root.push_attribute(("author", self.author.as_str()));
        root.push_attribute(("revMajor", self.version.major().to_string().as_str()));
        root.push_attribute(("revMinor", self.version.minor().to_string().as_str()));
        root.push_attribute(("date", creation_date));

        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write FileHeader: {error}")))?;

        if let Some(license) = &self.license {
            let mut element = BytesStart::new("License");
            for (name, value) in license.attributes() {
                element.push_attribute((name, value));
            }
            writer
                .write_event(Event::Empty(element))
                .map_err(|error| Error::xml(format!("failed to write License: {error}")))?;
        }

        if let Some(properties) = &self.properties {
            properties.write_to(&mut writer, self.version)?;
        }

        writer
            .write_event(Event::End(BytesEnd::new("FileHeader")))
            .map_err(|error| Error::xml(format!("failed to write FileHeader: {error}")))?;

        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    /// Parse a standalone FileHeader element with corrected semantics.
    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        Self::parse_xml_with_profile(xml, CompatibilityProfile::Current)
    }

    /// Parse a standalone FileHeader element with an explicit compatibility
    /// profile.
    pub fn parse_xml_with_profile(xml: &str, profile: CompatibilityProfile) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if !root.has_tag_name("FileHeader") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML root element `FileHeader`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }

        let author = required_attribute(root, "author")?.to_owned();
        let description = required_attribute(root, "description")?.to_owned();
        let rev_minor = required_i32_attribute(root, "revMinor")?;
        let rev_major = match profile {
            CompatibilityProfile::Current => optional_i32_attribute(root, "revMajor")?.unwrap_or(1),
            CompatibilityProfile::LegacyPython016 => 1,
        };
        let version = OpenScenarioVersion::new(rev_major, rev_minor);

        let mut header = Self::new(author, description, version);

        match profile {
            CompatibilityProfile::Current => {
                if let Some(creation_date) = root.attribute("date") {
                    header = header.with_creation_date(creation_date);
                }
                for child in root.children().filter(roxmltree::Node::is_element) {
                    if child.has_tag_name("License") || child.has_tag_name("license") {
                        header = header.with_license(License::parse_node(child)?);
                    } else if child.has_tag_name("Properties") {
                        header = header.with_properties(Properties::parse_node(child)?);
                    }
                }
            }
            CompatibilityProfile::LegacyPython016 => {
                for child in root.children().filter(roxmltree::Node::is_element) {
                    if child.has_tag_name("license") {
                        header = header.with_license(License::parse_node(child)?);
                    }
                }
            }
        }

        Ok(header)
    }
}

fn required_i32_attribute(node: roxmltree::Node<'_, '_>, name: &str) -> Result<i32, Error> {
    let value = required_attribute(node, name)?;
    i32::from_str(value).map_err(|_| Error::invalid_attribute(name, value, "an integer"))
}

fn optional_i32_attribute(node: roxmltree::Node<'_, '_>, name: &str) -> Result<Option<i32>, Error> {
    node.attribute(name)
        .map(|value| {
            i32::from_str(value).map_err(|_| Error::invalid_attribute(name, value, "an integer"))
        })
        .transpose()
}

fn current_local_date() -> String {
    let now = Local::now().naive_local();
    if now.and_utc().nanosecond() / 1_000 == 0 {
        now.format("%Y-%m-%dT%H:%M:%S").to_string()
    } else {
        now.format("%Y-%m-%dT%H:%M:%S%.6f").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATE: &str = "2026-12-29T12:34:56.789000";

    #[test]
    fn serializes_a_license_with_versioned_fields() {
        let header = FileHeader::new("Ada", "License", OpenScenarioVersion::new(1, 1))
            .with_creation_date(DATE)
            .with_license(
                License::new("MPL-2.0")
                    .with_resource("https://example.com/license")
                    .with_spdx_id("MPL-2.0"),
            );

        let xml = header.to_xml().expect("valid header must serialize");
        assert_eq!(
            xml,
            concat!(
                "<FileHeader description=\"License\" author=\"Ada\" revMajor=\"1\" ",
                "revMinor=\"1\" date=\"2026-12-29T12:34:56.789000\">",
                "<License name=\"MPL-2.0\" resource=\"https://example.com/license\" ",
                "spdxId=\"MPL-2.0\"/></FileHeader>"
            )
        );
    }

    #[test]
    fn escapes_attribute_values() {
        let header = FileHeader::new("Ada & Bob", "A <test>", OpenScenarioVersion::new(1, 4))
            .with_creation_date(DATE);

        let xml = header.to_xml().expect("valid header must serialize");
        assert!(xml.contains("description=\"A &lt;test&gt;\""));
        assert!(xml.contains("author=\"Ada &amp; Bob\""));
    }

    #[test]
    fn rejects_license_before_open_scenario_1_1() {
        let header = FileHeader::new("Ada", "Too early", OpenScenarioVersion::new(1, 0))
            .with_creation_date(DATE)
            .with_license(License::new("MPL-2.0"));

        let error = header
            .to_xml()
            .expect_err("OpenSCENARIO 1.0 has no License");
        assert_eq!(error.code(), ErrorCode::VersionFeature);
        assert_eq!(
            error.message(),
            "License in FileHeader was introduced in OSC 1.1"
        );
    }

    #[test]
    fn rejects_properties_before_open_scenario_1_2() {
        let mut properties = Properties::new();
        properties.add_property("key", "value");
        let header = FileHeader::new("Ada", "Too early", OpenScenarioVersion::new(1, 1))
            .with_creation_date(DATE)
            .with_properties(properties);

        let error = header
            .to_xml()
            .expect_err("OpenSCENARIO 1.1 has no FileHeader Properties");
        assert_eq!(error.code(), ErrorCode::VersionFeature);
        assert_eq!(
            error.message(),
            "Properties in FileHeader was introduced in OSC 1.2"
        );
    }

    #[test]
    fn omits_empty_properties_from_open_scenario_1_3() {
        let header = FileHeader::new("Ada", "Empty", OpenScenarioVersion::new(1, 4))
            .with_creation_date(DATE)
            .with_properties(Properties::new());

        let xml = header.to_xml().expect("empty Properties is allowed");
        assert!(!xml.contains("Properties"));
    }

    #[test]
    fn current_parse_round_trips_valid_header_data() {
        let mut properties = Properties::new();
        properties
            .add_property("mode", "test")
            .add_file("properties.xml");
        let header = FileHeader::new("Ada", "Round trip", OpenScenarioVersion::new(1, 4))
            .with_creation_date(DATE)
            .with_license(License::new("MPL-2.0").with_spdx_id("MPL-2.0"))
            .with_properties(properties);

        let parsed = FileHeader::parse_xml(&header.to_xml().expect("source header must serialize"))
            .expect("serialized header must parse");

        assert_eq!(parsed, header);
    }

    #[test]
    fn legacy_profile_preserves_known_python_parser_loss() {
        let mut properties = Properties::new();
        properties.add_property("mode", "test");
        let header = FileHeader::new("Ada", "Legacy", OpenScenarioVersion::new(1, 4))
            .with_creation_date(DATE)
            .with_license(License::new("MPL-2.0"))
            .with_properties(properties);

        let parsed = FileHeader::parse_xml_with_profile(
            &header.to_xml().expect("source header must serialize"),
            CompatibilityProfile::LegacyPython016,
        )
        .expect("legacy-compatible header must parse");

        assert_eq!(parsed.version(), OpenScenarioVersion::new(1, 4));
        assert!(parsed.creation_date().is_none());
        assert!(parsed.license().is_none());
        assert!(parsed.properties().is_none());
    }

    #[test]
    fn current_profile_retains_revision_major() {
        let xml = concat!(
            "<FileHeader description=\"Major\" author=\"Ada\" revMajor=\"2\" ",
            "revMinor=\"1\" date=\"2026-12-29T12:34:56.789000\"/>"
        );

        let parsed = FileHeader::parse_xml(xml).expect("valid XML must parse");
        assert_eq!(parsed.version(), OpenScenarioVersion::new(2, 1));

        let legacy = FileHeader::parse_xml_with_profile(xml, CompatibilityProfile::LegacyPython016)
            .expect("legacy profile must parse");
        assert_eq!(legacy.version(), OpenScenarioVersion::new(1, 1));
    }

    #[test]
    fn reports_missing_required_attributes() {
        let error = FileHeader::parse_xml("<FileHeader author=\"Ada\" revMinor=\"4\"/>")
            .expect_err("description is required");

        assert_eq!(error.code(), ErrorCode::MissingAttribute);
        assert_eq!(
            error.message(),
            "required XML attribute `description` is missing"
        );
    }
}
