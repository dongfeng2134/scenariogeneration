//! Pure Rust OpenDRIVE engine.

pub mod clothoid;
pub mod common_junction;
pub mod elevation;
pub mod enumerations;
pub mod generators;
pub mod geometry;
pub mod junction_creator;
pub mod lane;
pub mod lane_def;
pub mod links;
pub mod opendrive;
pub mod road_linkers;
pub mod signals_objects;
mod utils;
pub mod validation;
mod xml;

pub use clothoid::{ClothoidSegment, solve_g2_clothoids};
pub use common_junction::CommonJunctionCreator;
pub use elevation::{
    CrossSectionCoefficients, CrossSectionStrip, CrossSectionStripProfile, CrossSectionStripWidth,
    CrossSectionSurface, CrossSectionSurfaceStrips, CrossSectionTOffset, ElevationCalculator,
    ElevationProfile, ElevationType, LateralProfile, Poly3Profile,
};
pub use enumerations::*;
pub use generators::{
    RoadGeometry, STD_START_CLOTH, create_3cloths, create_cloth_arc_cloth, create_direct_junction,
    create_junction, create_junction_roads, create_junction_roads_from_arc,
    create_junction_roads_standalone, create_road, create_straight_road, get_lanes_offset,
    get_road_by_id, standard_lane,
};
pub use geometry::{
    AdjustablePlanview, Arc, Geometry, GeometryType, Line, ParamPoly3, PlanView, Spiral, wrap_pi,
};
pub use junction_creator::{DirectJunctionCreator, JunctionCreator, LaneSelection, RoadConnection};
pub use lane::{
    ExplicitRoadLine, Lane, LaneAccess, LaneAccessRestriction, LaneOffset, LaneSection, Lanes,
    Poly3Struct, RoadLine, RoadMark,
};
pub use lane_def::{
    LaneDef, LaneSide, create_lane_lists, create_lanes_merge_split, std_roadmark_broken,
    std_roadmark_broken_broken, std_roadmark_broken_long_line, std_roadmark_broken_solid,
    std_roadmark_broken_tight, std_roadmark_solid, std_roadmark_solid_broken,
    std_roadmark_solid_solid,
};
pub use links::{
    BoundarySegment, BoundarySegmentJoint, BoundarySegmentLane, Connection, ConnectionLaneLink,
    CrossPath, CrossPathLaneLink, Junction, JunctionBoundary, JunctionElevationGrid,
    JunctionElevationGridElevation, JunctionGroup, JunctionPredecessorSuccessor,
    JunctionRoadSection, LaneLink, LaneLinker, Link, Links,
};
pub use opendrive::{
    Crg, DefaultRegulations, Header, License, OpenDrive, Regulation, Road, RoadObjectKind,
    RoadRegulation, RoadSignalKind, RoadTypeEntry, RoadsideObjectOptions, SignalRegulation,
    are_roads_connected, are_roads_consecutive, connection_lateral_offset, create_lane_links,
    create_lane_links_from_ids, get_lane_sec_and_s_for_lane_calc, related_lanesection,
};
pub use road_linkers::{
    AdjustableJunctionData, AdjustableLinkData, AdjustableRoadAdjuster, BaseAdjusterFactory,
    ConnectionLayout, Contact, ContinuedLine, ElevationRoadAdjuster, LaneBoundary, Pose, Profile,
    RoadAdjuster, RoadBuilder, RoadConnectionData, RoadmarkRoadAdjuster, SimpleRoadAdjuster,
    adjust_by_priority, wrap_2pi,
};
pub use signals_objects::{
    Corner, CornerLocal, CornerRoad, CurveLocal, Dependency, Marking, ObjectReference,
    ObjectRepeat, Outline, ParkingSpace, Reference, RoadObject, Signal, SignalReference,
    SignalRestriction, SignalSemantics, Skeleton, SkeletonPolyline, SkeletonVertex, StaticBoard,
    Tunnel, Validity, VertexLocal, VertexRoad,
};
pub use utils::{DataQuality, UserData, XodrBase, coeffs_for_poly3};
pub use validation::validate_schema_xml;
pub use xml::XmlElement;

pub type Object = RoadObject;
pub type CRG = Crg;
pub type CRGMode = CrgMode;
pub type CRGPurpose = CrgPurpose;
