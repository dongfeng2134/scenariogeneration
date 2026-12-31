use std::borrow::Cow;

use quick_xml::Reader;
use quick_xml::events::{BytesRef, BytesStart, Event};
use xsd_schema::SchemaSet;
use xsd_schema::validation::{
    CollectingValidationSink, SchemaValidator, SchemaValidity, ValidationFlags,
    drive_quick_xml_bytes,
};

use crate::error::Error;

/// Header fields needed to choose and run an embedded schema validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlHeader {
    root: String,
    revision: Option<(String, String)>,
    may_have_schema_location: bool,
}

impl XmlHeader {
    /// Local name of the document root element.
    pub fn root(&self) -> &str {
        &self.root
    }

    /// `revMajor` and `revMinor` from the direct header child, when present.
    pub fn revision(&self) -> Option<(&str, &str)> {
        self.revision
            .as_ref()
            .map(|(major, minor)| (major.as_str(), minor.as_str()))
    }
}

/// Inspect the root and direct header element in one streaming XML pass.
///
/// The pass checks the full document for well-formedness so malformed XML is
/// rejected before schema validation starts.
pub fn inspect_xml_header(xml: &str) -> Result<XmlHeader, Error> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_comments = true;
    let mut depth = 0usize;
    let mut root = None;
    let mut header_seen = false;
    let mut revision = None;
    let mut may_have_schema_location = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        match event {
            Event::Start(start) => {
                inspect_element_start(
                    &start,
                    depth,
                    &mut root,
                    &mut header_seen,
                    &mut revision,
                    &mut may_have_schema_location,
                )?;
                depth += 1;
            }
            Event::Empty(start) => {
                inspect_element_start(
                    &start,
                    depth,
                    &mut root,
                    &mut header_seen,
                    &mut revision,
                    &mut may_have_schema_location,
                )?;
            }
            Event::End(_) => {
                if depth == 0 {
                    return Err(Error::xml(
                        "failed to parse XML: unexpected closing element",
                    ));
                }
                depth -= 1;
            }
            Event::Text(text) if depth == 0 && !text.as_ref().trim().is_empty() => {
                return Err(Error::xml(
                    "failed to parse XML: text outside the root element",
                ));
            }
            Event::CData(_) if depth == 0 => {
                return Err(Error::xml(
                    "failed to parse XML: character data outside the root element",
                ));
            }
            Event::GeneralRef(reference) => {
                if depth == 0 {
                    return Err(Error::xml(
                        "failed to parse XML: reference outside the root element",
                    ));
                }
                validate_reference(&reference)?;
            }
            Event::DocType(_) => {
                return Err(Error::xml(
                    "failed to parse XML: document type declarations are not supported",
                ));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if depth != 0 {
        return Err(Error::xml("failed to parse XML: unclosed element"));
    }
    let root = root.ok_or_else(|| Error::xml("failed to parse XML: missing root element"))?;
    Ok(XmlHeader {
        root,
        revision,
        may_have_schema_location,
    })
}

/// Validate a document using a header returned by [`inspect_xml_header`] for
/// the same XML.
pub fn validate_xml_header(xml: &str, header: &XmlHeader) -> Result<bool, Error> {
    match header.root() {
        "OpenSCENARIO" => crate::xosc::validate_schema_xml_with_header(xml, header),
        "OpenDRIVE" => crate::xodr::validation::validate_schema_xml_with_header(xml, header),
        _ => Ok(false),
    }
}

pub(crate) fn validation_xml<'a>(xml: &'a str, header: &XmlHeader) -> Result<Cow<'a, str>, Error> {
    if !header.may_have_schema_location {
        return Ok(Cow::Borrowed(xml));
    }
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    crate::format::validation_copy(xml, &document)
}

pub(crate) fn validate_instance(schema: &SchemaSet, xml: &str) -> Result<bool, Error> {
    let validator = SchemaValidator::new(schema, ValidationFlags::default());
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let mut runtime = validator.start_run(CollectingValidationSink {
        errors: &mut errors,
        warnings: &mut warnings,
    });
    let outcome = drive_quick_xml_bytes(xml.as_bytes(), &mut runtime, schema)
        .map_err(|error| Error::xml(format!("failed to validate XML: {error}")))?;
    drop(runtime);
    Ok(errors.is_empty() && outcome.root_validity == Some(SchemaValidity::Valid))
}

fn inspect_element_start(
    start: &BytesStart<'_>,
    depth: usize,
    root: &mut Option<String>,
    header_seen: &mut bool,
    revision: &mut Option<(String, String)>,
    may_have_schema_location: &mut bool,
) -> Result<(), Error> {
    let name = start.name().local_name().as_ref().to_owned();
    if depth == 0 {
        if root.is_some() {
            return Err(Error::xml("failed to parse XML: multiple root elements"));
        }
        *root = Some(name.clone());
    }
    let is_header = if depth == 1 && !*header_seen {
        let expected = match root.as_deref() {
            Some("OpenSCENARIO") => Some("FileHeader"),
            Some("OpenDRIVE") => Some("header"),
            _ => None,
        };
        if expected == Some(name.as_str()) {
            *header_seen = true;
            true
        } else {
            false
        }
    } else {
        false
    };
    let (major, minor) = attributes(start, is_header, may_have_schema_location)?;
    if is_header {
        *revision = major.zip(minor);
    }
    Ok(())
}

fn attributes(
    start: &BytesStart<'_>,
    capture_revision: bool,
    may_have_schema_location: &mut bool,
) -> Result<(Option<String>, Option<String>), Error> {
    let mut major = None;
    let mut minor = None;
    for attribute in start.attributes() {
        let attribute =
            attribute.map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let local_name = attribute.key.local_name();
        if matches!(
            local_name.as_ref(),
            "schemaLocation" | "noNamespaceSchemaLocation"
        ) {
            *may_have_schema_location = true;
        }
        let value = attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        if capture_revision {
            match attribute.key.as_ref() {
                "revMajor" => major = Some(value.into_owned()),
                "revMinor" => minor = Some(value.into_owned()),
                _ => {}
            }
        }
    }
    Ok((major, minor))
}

fn validate_reference(reference: &BytesRef<'_>) -> Result<(), Error> {
    if matches!(reference.as_ref(), "amp" | "lt" | "gt" | "quot" | "apos") {
        return Ok(());
    }
    reference
        .resolve_char_ref()
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?
        .map(|_| ())
        .ok_or_else(|| {
            Error::xml(format!(
                "failed to parse XML: unknown entity reference `{}`",
                reference.as_ref()
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_scan_handles_namespaces_and_empty_elements() {
        let header = inspect_xml_header(
            "<?xml version='1.0'?><OpenDRIVE xmlns='urn:test'><header revMajor='1' revMinor='9'/></OpenDRIVE>",
        )
        .unwrap();
        assert_eq!(header.root(), "OpenDRIVE");
        assert_eq!(header.revision(), Some(("1", "9")));
    }

    #[test]
    fn header_scan_rejects_malformed_tail_and_doctype() {
        assert!(inspect_xml_header("<OpenDRIVE><header/></OpenDRIVE><extra/>").is_err());
        assert!(inspect_xml_header("<!DOCTYPE OpenDRIVE><OpenDRIVE/>").is_err());
        assert!(inspect_xml_header("<OpenDRIVE><header/>&unknown;</OpenDRIVE>").is_err());
        assert!(inspect_xml_header("<OpenDRIVE bad==x/>").is_err());
        assert!(inspect_xml_header("<OpenDRIVE a='1' a='2'/>").is_err());
        assert!(inspect_xml_header("<OpenDRIVE a='&unknown;'/>").is_err());
    }
}
