mod axle;
mod axles;
mod diagnostics;
mod entity;
mod entity_ref;
mod enums;
mod file_header;
mod license;
mod numeric;
mod parameter;
mod parameter_declarations;
mod properties;
mod value_constraint;
mod variable;
mod variable_declarations;
mod version;
mod versioned_enum;

pub use axle::Axle;
pub use axles::Axles;
pub use diagnostics::{RenderedAttributes, RenderedXml, Warning, WarningCode};
pub use entity::{Entity, EntityMembers};
pub use entity_ref::EntityRef;
pub use enums::{ObjectType, ParameterType, Rule};
pub use file_header::FileHeader;
pub use license::License;
pub use numeric::NumericValue;
pub use parameter::Parameter;
pub use parameter_declarations::ParameterDeclarations;
pub use properties::{Properties, Property};
pub use value_constraint::{ValueConstraint, ValueConstraintGroup};
pub use variable::Variable;
pub use variable_declarations::VariableDeclarations;
pub use version::OpenScenarioVersion;

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

/// A supported XOSC element handled by the generic document front door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XoscFragment {
    Axles(Axles),
    Entity(Entity),
    FileHeader(FileHeader),
    ParameterDeclarations(ParameterDeclarations),
    VariableDeclarations(VariableDeclarations),
}

/// Parse a supported XOSC root element without guessing from partial parses.
pub fn parse_xml_fragment(xml: &str, profile: CompatibilityProfile) -> Result<XoscFragment, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    match document.root_element().tag_name().name() {
        "Axles" => Axles::parse_xml(xml).map(XoscFragment::Axles),
        "EntitySelection" => Entity::parse_xml(xml).map(XoscFragment::Entity),
        "FileHeader" => {
            FileHeader::parse_xml_with_profile(xml, profile).map(XoscFragment::FileHeader)
        }
        "ParameterDeclarations" => {
            ParameterDeclarations::parse_xml(xml).map(XoscFragment::ParameterDeclarations)
        }
        "VariableDeclarations" => {
            VariableDeclarations::parse_xml(xml).map(XoscFragment::VariableDeclarations)
        }
        name => Err(Error::new(
            ErrorCode::Xml,
            format!("unsupported XOSC root element `{name}`"),
        )),
    }
}
