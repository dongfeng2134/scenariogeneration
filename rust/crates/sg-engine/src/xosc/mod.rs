pub mod actions;
mod axle;
mod axles;
mod bounding_box;
mod catalog;
mod catalog_reference;
mod controller;
mod diagnostics;
mod distributions;
mod dynamics_constraints;
mod entities;
mod entity;
mod entity_distributions;
mod entity_ref;
mod enums;
mod external_object_reference;
mod file_header;
mod hitch_coupler;
mod license;
mod misc_object;
mod numeric;
mod orientation;
mod parameter;
mod parameter_assignment;
mod parameter_declarations;
mod pedestrian;
mod position_basic;
mod position_navigation;
mod position_route;
mod position_shape;
mod properties;
mod scenario;
mod scenario_object;
mod storyboard;
mod time_reference;
mod traffic_definition;
mod traffic_signal;
mod transition_dynamics;
mod triggers;
mod utilities;
mod value_constraint;
mod variable;
mod variable_declarations;
mod vehicle;
mod version;
mod versioned_enum;
mod xml;
mod xosc_reader;

pub use axle::Axle;
pub use axles::Axles;
pub use bounding_box::{BoundingBox, Center, Dimensions};
pub use catalog::Catalog;
pub use catalog_reference::CatalogReference;
pub use controller::Controller;
pub use diagnostics::{RenderedAttributes, RenderedXml, Warning, WarningCode};
pub use distributions::{
    Deterministic, DeterministicDistribution, DeterministicMultiParameterDistribution,
    DistributionElement, DistributionRange, DistributionSet, Histogram, HistogramBin,
    LogNormalDistribution, NormalDistribution, ParameterDistribution, ParameterValueDistribution,
    ParameterValueSet, PoissonDistribution, ProbabilityDistributionSet, Range, Stochastic,
    StochasticDistribution, UniformDistribution,
};
pub use dynamics_constraints::DynamicsConstraints;
pub use entities::Entities;
pub use entity::{Entity, EntityMembers};
pub use entity_distributions::{
    DistributionController, DistributionEntity, EntityDistribution, EntityDistributionEntry,
    TrafficDistribution, TrafficDistributionEntry,
};
pub use entity_ref::EntityRef;
pub use enums::{
    AngleType, ConditionEdge, ControllerType, DirectionalDimension, DynamicsDimension,
    DynamicsShapes, FollowingMode, LaneLayerType, MiscObjectCategory, ObjectType, ParameterType,
    PedestrianCategory, Priority, ReferenceContext, RelativeDistanceType, Role, RouteStrategy,
    RoutingAlgorithm, Rule, StoryboardElementState, StoryboardElementType, TriggeringEntitiesRule,
    VehicleCategory,
};
pub use external_object_reference::ExternalObjectReference;
pub use file_header::FileHeader;
pub use hitch_coupler::HitchCoupler;
pub use license::License;
pub use misc_object::MiscObject;
pub use numeric::{IntegerValue, NumericValue};
pub use orientation::Orientation;
pub use parameter::Parameter;
pub use parameter_assignment::ParameterAssignment;
pub use parameter_declarations::ParameterDeclarations;
pub use pedestrian::Pedestrian;
pub use position_basic::{
    GeoPosition, LanePosition, Position, RelativeLanePosition, RelativeObjectPosition,
    RelativeRoadPosition, RelativeWorldPosition, RoadPosition, WorldPosition,
};
pub use position_navigation::{Polygon, RoadCursor, RoadRange, Route, Trajectory, Waypoint};
pub use position_route::{
    RoutePositionInLaneCoordinates, RoutePositionInRoadCoordinates, RoutePositionOfCurrentEntity,
    RouteRef, TrajectoryPosition, TrajectoryRef,
};
pub use position_shape::{
    Clothoid, ClothoidSpline, ClothoidSplineSegment, ControlPoint, Motion, Nurbs, Polyline,
    TrajectoryShape,
};
pub use properties::{Properties, Property};
pub use scenario::{RoadNetwork, Scenario};
pub use scenario_object::{ControllerEntry, EntityObject, ScenarioObject};
pub use storyboard::{
    Act, Actors, Event, Init, Maneuver, ManeuverGroup, ManeuverReference, Story, StoryBoard,
};
pub use time_reference::TimeReference;
pub use traffic_definition::TrafficDefinition;
pub use traffic_signal::{Phase, TrafficSignalController, TrafficSignalState};
pub use transition_dynamics::TransitionDynamics;
pub use triggers::*;
pub use utilities::*;
pub use value_constraint::{ValueConstraint, ValueConstraintGroup};
pub use variable::Variable;
pub use variable_declarations::VariableDeclarations;
pub use vehicle::{Vehicle, VehicleTrailer};
pub use version::OpenScenarioVersion;
pub(crate) use xosc_reader::validate_schema_xml_with_header;
pub use xosc_reader::{
    CatalogLoader, CatalogObject, OpenScenarioDocument, parse_open_scenario, read_catalog,
    read_parameter_declarations, validate_schema_xml,
};

use crate::compatibility::CompatibilityProfile;
use crate::error::{Error, ErrorCode};

pub use actions::*;

/// A supported XOSC element handled by the generic document front door.
#[expect(
    clippy::large_enum_variant,
    reason = "schema variants stay inline to preserve the public model API"
)]
#[derive(Debug, Clone, PartialEq)]
pub enum XoscFragment {
    Act(Act),
    Action(Action),
    Axles(Axles),
    BoundingBox(BoundingBox),
    Catalog(Catalog),
    CatalogReference(CatalogReference),
    ClothoidSplineSegment(ClothoidSplineSegment),
    Controller(Controller),
    DynamicsConstraints(DynamicsConstraints),
    Environment(Environment),
    Entity(Entity),
    EntityDistribution(EntityDistribution),
    Entities(Entities),
    Event(Event),
    ExternalObjectReference(ExternalObjectReference),
    FileHeader(FileHeader),
    GlobalAction(Box<GlobalAction>),
    HitchCoupler(HitchCoupler),
    Init(Init),
    License(License),
    Maneuver(Maneuver),
    ManeuverGroup(ManeuverGroup),
    Motion(Motion),
    Orientation(Orientation),
    Parameter(Parameter),
    ParameterDeclarations(ParameterDeclarations),
    ParameterValueDistribution(ParameterValueDistribution),
    Pedestrian(Pedestrian),
    Polygon(Polygon),
    Position(Position),
    Properties(Properties),
    PrivateAction(Box<PrivateAction>),
    RoadNetwork(RoadNetwork),
    RoadRange(RoadRange),
    Route(Route),
    Scenario(Box<Scenario>),
    ScenarioObject(ScenarioObject),
    Shape(TrajectoryShape),
    Story(Story),
    StoryBoard(Box<StoryBoard>),
    TimeReference(TimeReference),
    TrafficDefinition(TrafficDefinition),
    TrafficDistribution(TrafficDistribution),
    TrafficSignalController(TrafficSignalController),
    Trajectory(Trajectory),
    TransitionDynamics(TransitionDynamics),
    UserDefinedAction(Box<UserDefinedAction>),
    Waypoint(Waypoint),
    MiscObject(MiscObject),
    Vehicle(Box<Vehicle>),
    VariableDeclarations(VariableDeclarations),
}

impl XoscFragment {
    pub fn document_version(&self) -> OpenScenarioVersion {
        match self {
            Self::FileHeader(header) => header.version(),
            Self::ParameterValueDistribution(document) => document.header().version(),
            Self::Scenario(document) => document.header().version(),
            _ => OpenScenarioVersion::latest(),
        }
    }

    pub fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        match self {
            Self::Act(value) => value.to_xml_with_warnings(version),
            Self::Action(value) => value.to_xml_with_warnings(version),
            Self::FileHeader(value) => value.to_xml().map(|xml| (xml, Vec::new())),
            Self::GlobalAction(value) => value.to_xml_with_warnings(version),
            Self::ParameterDeclarations(value) => Ok(value
                .to_xml(version)?
                .map(RenderedXml::into_parts)
                .unwrap_or_default()),
            Self::VariableDeclarations(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::Axles(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::BoundingBox(value) => value.to_xml().map(|xml| (xml, Vec::new())),
            Self::Catalog(value) => value.to_xml().map(|xml| (xml, Vec::new())),
            Self::CatalogReference(value) => value.to_xml().map(|xml| (xml, Vec::new())),
            Self::ClothoidSplineSegment(value) => value.to_xml_with_warnings(version),
            Self::Controller(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::DynamicsConstraints(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::Environment(value) => value.to_xml_with_warnings(version),
            Self::Entity(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::EntityDistribution(value) => value.to_xml_with_warnings(version),
            Self::Entities(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::Event(value) => value.to_xml_with_warnings(version),
            Self::ExternalObjectReference(value) => {
                value.to_xml(version).map(|xml| (xml, Vec::new()))
            }
            Self::HitchCoupler(value) => {
                value.to_xml("Hitch", version).map(|xml| (xml, Vec::new()))
            }
            Self::Init(value) => value.to_xml_with_warnings(version),
            Self::License(value) => value.to_xml().map(|xml| (xml, Vec::new())),
            Self::Maneuver(value) => value.to_xml_with_warnings(version),
            Self::ManeuverGroup(value) => value.to_xml_with_warnings(version),
            Self::Motion(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::Orientation(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::Parameter(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::ParameterValueDistribution(value) => {
                value.to_xml(version).map(|xml| (xml, Vec::new()))
            }
            Self::Pedestrian(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::Polygon(value) => value.to_xml_with_warnings(version),
            Self::Position(value) => value.to_xml_with_warnings("Position", version),
            Self::Properties(value) => value
                .to_xml(version)
                .map(|xml| (xml.unwrap_or_default(), Vec::new())),
            Self::PrivateAction(value) => value.to_xml_with_warnings(version),
            Self::RoadNetwork(value) => value.to_xml_with_warnings(version),
            Self::RoadRange(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::Route(value) => value.to_xml_with_warnings(version),
            Self::Scenario(value) => value.to_xml_with_warnings(version),
            Self::ScenarioObject(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::Shape(value) => value.to_xml_with_warnings(version),
            Self::Story(value) => value.to_xml_with_warnings(version),
            Self::StoryBoard(value) => value.to_xml_with_warnings(version),
            Self::TimeReference(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::TrafficDefinition(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::TrafficDistribution(value) => value.to_xml_with_warnings(version),
            Self::TrafficSignalController(value) => {
                value.to_xml(version).map(|xml| (xml, Vec::new()))
            }
            Self::Trajectory(value) => value.to_xml_with_warnings(version),
            Self::TransitionDynamics(value) => value.to_xml(version).map(|xml| (xml, Vec::new())),
            Self::UserDefinedAction(value) => value.to_xml_with_warnings(version),
            Self::Waypoint(value) => value.to_xml_with_warnings(version),
            Self::MiscObject(value) => value.to_xml(version).map(RenderedXml::into_parts),
            Self::Vehicle(value) => value.to_xml(version).map(RenderedXml::into_parts),
        }
    }
}

/// Parse a supported XOSC root element without guessing from partial parses.
pub fn parse_xml_fragment(xml: &str, profile: CompatibilityProfile) -> Result<XoscFragment, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    match document.root_element().tag_name().name() {
        "Act" => Act::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Act),
        "Action" => Action::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Action),
        "Axles" => Axles::parse_xml(xml).map(XoscFragment::Axles),
        "BoundingBox" => BoundingBox::parse_xml(xml).map(XoscFragment::BoundingBox),
        "CatalogLocations" => Catalog::parse_xml(xml).map(XoscFragment::Catalog),
        "CatalogReference" => CatalogReference::parse_xml(xml).map(XoscFragment::CatalogReference),
        "ClothoidSplineSegment" => {
            ClothoidSplineSegment::parse_xml(xml, OpenScenarioVersion::latest())
                .map(XoscFragment::ClothoidSplineSegment)
        }
        "Controller" => Controller::parse_xml(xml).map(XoscFragment::Controller),
        "DynamicConstraints" => {
            DynamicsConstraints::parse_xml(xml).map(XoscFragment::DynamicsConstraints)
        }
        "Environment" => Environment::parse_xml(xml, OpenScenarioVersion::latest())
            .map(XoscFragment::Environment),
        "EntitySelection" => Entity::parse_xml(xml).map(XoscFragment::Entity),
        "EntityDistribution" => EntityDistribution::parse_xml(xml, OpenScenarioVersion::latest())
            .map(XoscFragment::EntityDistribution),
        "Entities" => Entities::parse_xml(xml).map(XoscFragment::Entities),
        "Event" => Event::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Event),
        "ExternalObjectReference" => {
            ExternalObjectReference::parse_xml(xml).map(XoscFragment::ExternalObjectReference)
        }
        "FileHeader" => {
            FileHeader::parse_xml_with_profile(xml, profile).map(XoscFragment::FileHeader)
        }
        "GlobalAction" => GlobalAction::parse_xml(xml, OpenScenarioVersion::latest())
            .map(|action| XoscFragment::GlobalAction(Box::new(action))),
        "TrailerHitch" | "Hitch" => HitchCoupler::parse_xml(xml).map(XoscFragment::HitchCoupler),
        "Init" => Init::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Init),
        "License" => License::parse_xml(xml).map(XoscFragment::License),
        "Maneuver" => {
            Maneuver::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Maneuver)
        }
        "ManeuverGroup" => ManeuverGroup::parse_xml(xml, OpenScenarioVersion::latest())
            .map(XoscFragment::ManeuverGroup),
        "Motion" => Motion::parse_xml(xml).map(XoscFragment::Motion),
        "Orientation" => Orientation::parse_xml(xml).map(XoscFragment::Orientation),
        "ParameterDeclaration" => Parameter::parse_xml(xml).map(XoscFragment::Parameter),
        "ParameterDeclarations" => {
            ParameterDeclarations::parse_xml(xml).map(XoscFragment::ParameterDeclarations)
        }
        "OpenSCENARIO"
            if document.root_element().children().any(|child| {
                child.is_element() && child.has_tag_name("ParameterValueDistribution")
            }) =>
        {
            ParameterValueDistribution::parse_xml(xml, OpenScenarioVersion::latest())
                .map(XoscFragment::ParameterValueDistribution)
        }
        "OpenSCENARIO"
            if document
                .root_element()
                .children()
                .any(|child| child.is_element() && child.has_tag_name("Storyboard")) =>
        {
            Scenario::parse_xml(xml).map(|scenario| XoscFragment::Scenario(Box::new(scenario)))
        }
        "Pedestrian" => Pedestrian::parse_xml(xml).map(XoscFragment::Pedestrian),
        "Polygon" => {
            Polygon::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Polygon)
        }
        "Position" => {
            Position::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Position)
        }
        "Properties" => Properties::parse_xml(xml).map(XoscFragment::Properties),
        "PrivateAction" => PrivateAction::parse_xml(xml, OpenScenarioVersion::latest())
            .map(|action| XoscFragment::PrivateAction(Box::new(action))),
        "RoadNetwork" => RoadNetwork::parse_xml(xml, OpenScenarioVersion::latest())
            .map(XoscFragment::RoadNetwork),
        "RoadRange" => RoadRange::parse_xml(xml).map(XoscFragment::RoadRange),
        "Route" => Route::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Route),
        "ScenarioObject" => ScenarioObject::parse_xml(xml).map(XoscFragment::ScenarioObject),
        "Shape" => {
            TrajectoryShape::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Shape)
        }
        "Story" => Story::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Story),
        "Storyboard" => StoryBoard::parse_xml(xml, OpenScenarioVersion::latest())
            .map(|storyboard| XoscFragment::StoryBoard(Box::new(storyboard))),
        "TimeReference" => TimeReference::parse_xml(xml).map(XoscFragment::TimeReference),
        "TrafficDefinition" => {
            TrafficDefinition::parse_xml(xml).map(XoscFragment::TrafficDefinition)
        }
        "TrafficDistribution" => TrafficDistribution::parse_xml(xml, OpenScenarioVersion::latest())
            .map(XoscFragment::TrafficDistribution),
        "TrafficSignalController" => {
            TrafficSignalController::parse_xml(xml).map(XoscFragment::TrafficSignalController)
        }
        "Trajectory" => {
            Trajectory::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Trajectory)
        }
        "TransitionDynamics" => {
            TransitionDynamics::parse_xml(xml).map(XoscFragment::TransitionDynamics)
        }
        "UserDefinedAction" => UserDefinedAction::parse_xml(xml, OpenScenarioVersion::latest())
            .map(|action| XoscFragment::UserDefinedAction(Box::new(action))),
        "Waypoint" => {
            Waypoint::parse_xml(xml, OpenScenarioVersion::latest()).map(XoscFragment::Waypoint)
        }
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
