mod diagnostics;
mod enums;
mod file_header;
mod license;
mod parameter;
mod parameter_declarations;
mod properties;
mod value_constraint;
mod version;
mod versioned_enum;

pub use diagnostics::{RenderedAttributes, RenderedXml, Warning, WarningCode};
pub use enums::{ParameterType, Rule};
pub use file_header::FileHeader;
pub use license::License;
pub use parameter::Parameter;
pub use parameter_declarations::ParameterDeclarations;
pub use properties::{Properties, Property};
pub use value_constraint::{ValueConstraint, ValueConstraintGroup};
pub use version::OpenScenarioVersion;

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

/// A supported XOSC element handled by the generic document front door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XoscFragment {
    FileHeader(FileHeader),
    ParameterDeclarations(ParameterDeclarations),
}

/// Parse a supported XOSC root element without guessing from partial parses.
pub fn parse_xml_fragment(xml: &str, profile: CompatibilityProfile) -> Result<XoscFragment, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    match document.root_element().tag_name().name() {
        "FileHeader" => {
            FileHeader::parse_xml_with_profile(xml, profile).map(XoscFragment::FileHeader)
        }
        "ParameterDeclarations" => {
            ParameterDeclarations::parse_xml(xml).map(XoscFragment::ParameterDeclarations)
        }
        name => Err(Error::new(
            ErrorCode::Xml,
            format!("unsupported XOSC root element `{name}`"),
        )),
    }
}
