mod axle;
mod axles;
mod bounding_box;
mod catalog_reference;
mod controller;
mod diagnostics;
mod dynamics_constraints;
mod entities;
mod entity;
mod entity_ref;
mod enums;
mod external_object_reference;
mod file_header;
mod hitch_coupler;
mod license;
mod misc_object;
mod numeric;
mod parameter;
mod parameter_assignment;
mod parameter_declarations;
mod pedestrian;
mod properties;
mod scenario_object;
mod value_constraint;
mod variable;
mod variable_declarations;
mod vehicle;
mod version;
mod versioned_enum;

pub use axle::Axle;
pub use axles::Axles;
pub use bounding_box::{BoundingBox, Center, Dimensions};
pub use catalog_reference::CatalogReference;
pub use controller::Controller;
pub use diagnostics::{RenderedAttributes, RenderedXml, Warning, WarningCode};
pub use dynamics_constraints::DynamicsConstraints;
pub use entities::Entities;
pub use entity::{Entity, EntityMembers};
pub use entity_ref::EntityRef;
pub use enums::{
    ControllerType, MiscObjectCategory, ObjectType, ParameterType, PedestrianCategory, Role, Rule,
    VehicleCategory,
};
pub use external_object_reference::ExternalObjectReference;
pub use file_header::FileHeader;
pub use hitch_coupler::HitchCoupler;
pub use license::License;
pub use misc_object::MiscObject;
pub use numeric::NumericValue;
pub use parameter::Parameter;
pub use parameter_assignment::ParameterAssignment;
pub use parameter_declarations::ParameterDeclarations;
pub use pedestrian::Pedestrian;
pub use properties::{Properties, Property};
pub use scenario_object::{ControllerEntry, EntityObject, ScenarioObject};
pub use value_constraint::{ValueConstraint, ValueConstraintGroup};
pub use variable::Variable;
pub use variable_declarations::VariableDeclarations;
pub use vehicle::{Vehicle, VehicleTrailer};
pub use version::OpenScenarioVersion;

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

/// A supported XOSC element handled by the generic document front door.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XoscFragment {
    Axles(Axles),
    BoundingBox(BoundingBox),
    Entity(Entity),
    Entities(Entities),
    FileHeader(FileHeader),
    ParameterDeclarations(ParameterDeclarations),
    Pedestrian(Pedestrian),
    MiscObject(MiscObject),
    Vehicle(Box<Vehicle>),
    VariableDeclarations(VariableDeclarations),
}

/// Parse a supported XOSC root element without guessing from partial parses.
pub fn parse_xml_fragment(xml: &str, profile: CompatibilityProfile) -> Result<XoscFragment, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    match document.root_element().tag_name().name() {
        "Axles" => Axles::parse_xml(xml).map(XoscFragment::Axles),
        "BoundingBox" => BoundingBox::parse_xml(xml).map(XoscFragment::BoundingBox),
        "EntitySelection" => Entity::parse_xml(xml).map(XoscFragment::Entity),
        "Entities" => Entities::parse_xml(xml).map(XoscFragment::Entities),
        "FileHeader" => {
            FileHeader::parse_xml_with_profile(xml, profile).map(XoscFragment::FileHeader)
        }
        "ParameterDeclarations" => {
            ParameterDeclarations::parse_xml(xml).map(XoscFragment::ParameterDeclarations)
        }
        "Pedestrian" => Pedestrian::parse_xml(xml).map(XoscFragment::Pedestrian),
        "MiscObject" => MiscObject::parse_xml(xml).map(XoscFragment::MiscObject),
        "Vehicle" => {
            Vehicle::parse_xml(xml).map(|vehicle| XoscFragment::Vehicle(Box::new(vehicle)))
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
