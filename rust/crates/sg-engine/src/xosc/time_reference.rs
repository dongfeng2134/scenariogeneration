use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::Error;

use super::enums::ReferenceContext;
use super::numeric::NumericValue;
use super::version::OpenScenarioVersion;

/// Absolute/relative timing settings or an explicit `<None/>` marker.
#[derive(Debug, Clone)]
pub struct TimeReference {
    reference_domain: Option<ReferenceContext>,
    scale: Option<NumericValue>,
    offset: Option<NumericValue>,
}

impl TimeReference {
    pub fn new(
        reference_domain: Option<ReferenceContext>,
        scale: Option<NumericValue>,
        offset: Option<NumericValue>,
    ) -> Result<Self, Error> {
        let present = usize::from(reference_domain.is_some())
            + usize::from(scale.is_some())
            + usize::from(offset.is_some());
        if present != 0 && present != 3 {
            return Err(Error::validation("missing inputs for time reference"));
        }
        Ok(Self {
            reference_domain,
            scale,
            offset,
        })
    }

    pub fn only_nones(&self) -> bool {
        self.reference_domain.is_none() && self.scale.is_none() && self.offset.is_none()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        if self.only_nones() {
            return Err(Error::validation("time reference has no timing attributes"));
        }
        Ok(vec![
            (
                "domainAbsoluteRelative".to_owned(),
                self.reference_domain
                    .as_ref()
                    .ok_or_else(|| Error::validation("missing inputs for time reference"))?
                    .wire_name(version)?
                    .0
                    .to_owned(),
            ),
            (
                "scale".to_owned(),
                self.scale
                    .as_ref()
                    .ok_or_else(|| Error::validation("missing inputs for time reference"))?
                    .python_string(),
            ),
            (
                "offset".to_owned(),
                self.offset
                    .as_ref()
                    .ok_or_else(|| Error::validation("missing inputs for time reference"))?
                    .python_string(),
            ),
        ])
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        writer
            .write_event(Event::Start(BytesStart::new("TimeReference")))
            .map_err(|error| Error::xml(format!("failed to write TimeReference: {error}")))?;
        if self.only_nones() {
            writer
                .write_event(Event::Empty(BytesStart::new("None")))
                .map_err(|error| Error::xml(format!("failed to write None: {error}")))?;
        } else {
            let mut timing = BytesStart::new("Timing");
            for (name, value) in self.attributes(version)? {
                timing.push_attribute((name.as_str(), value.as_str()));
            }
            writer
                .write_event(Event::Empty(timing))
                .map_err(|error| Error::xml(format!("failed to write Timing: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("TimeReference")))
            .map_err(|error| Error::xml(format!("failed to write TimeReference: {error}")))?;
        String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        if root
            .children()
            .any(|child| child.is_element() && child.has_tag_name("None"))
        {
            return Self::new(None, None, None);
        }
        let timing = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Timing"))
            .ok_or_else(|| Error::missing_field("Timing", "TimeReference"))?;
        Self::new(
            timing
                .attribute("domainAbsoluteRelative")
                .map(ReferenceContext::parse)
                .transpose()?,
            timing
                .attribute("scale")
                .map(NumericValue::parse)
                .transpose()?,
            timing
                .attribute("offset")
                .map(NumericValue::parse)
                .transpose()?,
        )
    }
}

impl PartialEq for TimeReference {
    fn eq(&self, other: &Self) -> bool {
        if self.only_nones() || other.only_nones() {
            return self.only_nones() && other.only_nones();
        }
        self.reference_domain == other.reference_domain
            && self.scale.as_ref().map(NumericValue::python_string)
                == other.scale.as_ref().map(NumericValue::python_string)
            && self.offset.as_ref().map(NumericValue::python_string)
                == other.offset.as_ref().map(NumericValue::python_string)
    }
}

impl Eq for TimeReference {}
