use crate::error::Error;

use super::clothoid::solve_g2_clothoids;
use super::enumerations::{ContactPoint, ElementType, LaneType};
use super::geometry::{AdjustablePlanview, Arc, GeometryType, Line, PlanView, Spiral};
use super::lane::{Lane, LaneSection, Lanes, RoadMark};
use super::lane_def::{LaneDef, LaneSide, create_lanes_merge_split, std_roadmark_broken};
use super::links::{Connection, Junction};
use super::opendrive::Road;

pub const STD_START_CLOTH: f64 = 1e-9;

pub fn standard_lane(offset: f64, roadmark: Option<RoadMark>) -> Lane {
    let mut lane = Lane::with_width(LaneType::Driving, offset, 0.0, 0.0, 0.0, 0.0);
    if let Some(mark) = roadmark {
        lane.add_roadmark(mark);
    }
    lane
}

#[derive(Debug, Clone)]
pub enum RoadGeometry {
    Single(GeometryType),
    Multiple(Vec<GeometryType>),
    Adjustable(AdjustablePlanview),
}

impl From<GeometryType> for RoadGeometry {
    fn from(value: GeometryType) -> Self {
        Self::Single(value)
    }
}
impl From<Line> for RoadGeometry {
    fn from(value: Line) -> Self {
        Self::Single(GeometryType::Line(value))
    }
}
impl From<Arc> for RoadGeometry {
    fn from(value: Arc) -> Self {
        Self::Single(GeometryType::Arc(value))
    }
}
impl From<Spiral> for RoadGeometry {
    fn from(value: Spiral) -> Self {
        Self::Single(GeometryType::Spiral(value))
    }
}
impl From<Vec<GeometryType>> for RoadGeometry {
    fn from(value: Vec<GeometryType>) -> Self {
        Self::Multiple(value)
    }
}
impl From<AdjustablePlanview> for RoadGeometry {
    fn from(value: AdjustablePlanview) -> Self {
        Self::Adjustable(value)
    }
}

impl From<&AdjustablePlanview> for RoadGeometry {
    fn from(value: &AdjustablePlanview) -> Self {
        Self::Adjustable(value.clone())
    }
}

fn lane_side_is_constant(side: &LaneSide) -> bool {
    matches!(side, LaneSide::Constant(_))
}

fn lane_side_length(side: &LaneSide) -> f64 {
    match side {
        LaneSide::Definitions(definitions) => {
            definitions.iter().map(LaneDef::s_end).fold(0.0, f64::max)
        }
        LaneSide::Constant(_) => 0.0,
        LaneSide::Absent => 0.0,
    }
}

#[expect(clippy::too_many_arguments)]
pub fn create_road(
    geometry: impl Into<RoadGeometry>,
    id: i32,
    left_lanes: impl Into<LaneSide>,
    right_lanes: impl Into<LaneSide>,
    road_type: i32,
    center_road_mark: Option<RoadMark>,
    lane_width: f64,
    lane_width_end: Option<f64>,
) -> Result<Road, Error> {
    let left_lanes = left_lanes.into();
    let right_lanes = right_lanes.into();
    if lane_width_end.is_some()
        && (!lane_side_is_constant(&left_lanes) || !lane_side_is_constant(&right_lanes))
    {
        return Err(Error::validation(
            "lane_width_end can only be used when left_lanes and right_lanes are int",
        ));
    }
    let geometry = geometry.into();
    let (planview, raw_length, adjustable) = match geometry {
        RoadGeometry::Adjustable(mut adjustable) => {
            adjustable.left_lane_defs =
                (!matches!(left_lanes, LaneSide::Absent)).then(|| left_lanes.clone());
            adjustable.right_lane_defs =
                (!matches!(right_lanes, LaneSide::Absent)).then(|| right_lanes.clone());
            adjustable.center_road_mark = center_road_mark.clone();
            adjustable.lane_width = Some(lane_width);
            adjustable.lane_width_end = lane_width_end;
            let mut raw_length = lane_side_length(&left_lanes).max(lane_side_length(&right_lanes));
            if raw_length == 0.0 {
                raw_length = 100.0;
            }
            adjustable.lanes_length = Some(raw_length);
            (PlanView::new(), raw_length, Some(adjustable))
        }
        RoadGeometry::Single(geometry) => {
            let total = geometry.length();
            let mut planview = PlanView::new();
            planview.add_geometry(geometry, None)?;
            (planview, total, None)
        }
        RoadGeometry::Multiple(geometries) => {
            let total = geometries.iter().map(GeometryType::length).sum();
            let mut planview = PlanView::new();
            for geometry in geometries {
                planview.add_geometry(geometry, None)?;
            }
            (planview, total, None)
        }
    };
    let lanes = if matches!(&left_lanes, LaneSide::Absent)
        && matches!(&right_lanes, LaneSide::Absent)
        && center_road_mark.is_none()
    {
        Lanes::new(None)
    } else {
        create_lanes_merge_split(
            right_lanes,
            left_lanes,
            raw_length,
            center_road_mark,
            lane_width,
            lane_width_end,
        )?
    };
    if let Some(adjustable) = adjustable {
        Ok(Road::with_adjustable_planview(
            id,
            adjustable,
            lanes,
            road_type,
            None,
            super::enumerations::TrafficRule::Rht,
        ))
    } else {
        Ok(Road::new(
            id,
            planview,
            lanes,
            road_type,
            None,
            super::enumerations::TrafficRule::Rht,
        ))
    }
}

pub fn create_straight_road(
    road_id: i32,
    length: f64,
    junction: i32,
    n_lanes: i32,
    lane_offset: f64,
) -> Road {
    let center = standard_lane(3.0, Some(std_roadmark_broken()));
    // INFALLIBLE: a zero s-coordinate and optional non-negative length are valid.
    let mut section = LaneSection::new(0.0, center).expect("zero lane section coordinate");
    for _ in 0..n_lanes {
        section.add_right_lane(standard_lane(lane_offset, Some(std_roadmark_broken())));
        section.add_left_lane(standard_lane(lane_offset, Some(std_roadmark_broken())));
    }
    let mut lanes = Lanes::new(None);
    lanes.add_lanesection(section);
    let mut planview = PlanView::new();
    // INFALLIBLE: a fresh plan view accepts its first adjustable geometry.
    planview
        .add_geometry(Line::new(length), None)
        .expect("line can always be added");
    Road::new(
        road_id,
        planview,
        lanes,
        junction,
        None,
        super::enumerations::TrafficRule::Rht,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "public helper mirrors the Python generator signature"
)]
pub fn create_cloth_arc_cloth(
    arc_curv: f64,
    arc_angle: f64,
    cloth_angle: f64,
    road_id: i32,
    junction: i32,
    cloth_start: f64,
    n_lanes: i32,
    lane_offset: f64,
) -> Result<Road, Error> {
    let (arc_curv, arc_angle, cloth_start, cloth_angle) = if cloth_angle < 0.0 && arc_curv > 0.0 {
        (-arc_curv, -arc_angle, -cloth_start, -cloth_angle)
    } else {
        (arc_curv, arc_angle, cloth_start, cloth_angle)
    };
    let mut planview = PlanView::new();
    planview.add_geometry(
        Spiral::new(cloth_start, arc_curv, None, Some(cloth_angle), None)?,
        None,
    )?;
    planview.add_geometry(Arc::from_angle(arc_curv, arc_angle)?, None)?;
    planview.add_geometry(
        Spiral::new(arc_curv, cloth_start, None, Some(cloth_angle), None)?,
        None,
    )?;
    let center = standard_lane(3.0, Some(std_roadmark_broken()));
    let mut section = LaneSection::new(0.0, center)?;
    for _ in 0..n_lanes {
        section.add_right_lane(standard_lane(lane_offset, Some(std_roadmark_broken())));
        section.add_left_lane(standard_lane(lane_offset, Some(std_roadmark_broken())));
    }
    let mut lanes = Lanes::new(None);
    lanes.add_lanesection(section);
    Ok(Road::new(
        road_id,
        planview,
        lanes,
        junction,
        None,
        super::enumerations::TrafficRule::Rht,
    ))
}

#[expect(clippy::too_many_arguments)]
pub fn create_3cloths(
    cloth1_start: f64,
    cloth1_end: f64,
    cloth1_length: f64,
    cloth2_start: f64,
    cloth2_end: f64,
    cloth2_length: f64,
    cloth3_start: f64,
    cloth3_end: f64,
    cloth3_length: f64,
    road_id: i32,
    junction: i32,
    n_lanes: i32,
    lane_offset: f64,
    road_marks: Option<RoadMark>,
) -> Result<Road, Error> {
    let mut planview = PlanView::new();
    planview.add_geometry(
        Spiral::new(cloth1_start, cloth1_end, Some(cloth1_length), None, None)?,
        None,
    )?;
    planview.add_geometry(
        Spiral::new(cloth2_start, cloth2_end, Some(cloth2_length), None, None)?,
        None,
    )?;
    planview.add_geometry(
        Spiral::new(cloth3_start, cloth3_end, Some(cloth3_length), None, None)?,
        None,
    )?;
    let mut center = Lane::new(LaneType::Driving);
    if let Some(mark) = &road_marks {
        center.add_roadmark(mark.clone());
    }
    let mut section = LaneSection::new(0.0, center)?;
    for _ in 0..n_lanes {
        let mut left = Lane::with_width(LaneType::Driving, lane_offset, 0.0, 0.0, 0.0, 0.0);
        let mut right = left.clone();
        if let Some(mark) = &road_marks {
            left.add_roadmark(mark.clone());
            right.add_roadmark(mark.clone());
        }
        section.add_left_lane(left);
        section.add_right_lane(right);
    }
    let mut lanes = Lanes::new(None);
    lanes.add_lanesection(section);
    Ok(Road::new(
        road_id,
        planview,
        lanes,
        junction,
        None,
        super::enumerations::TrafficRule::Rht,
    ))
}

pub fn get_lanes_offset(
    road1: &Road,
    road2: &Road,
    contact_point: ContactPoint,
) -> Result<(i32, f64), Error> {
    let first_section = if contact_point == ContactPoint::End {
        0
    } else {
        road1.lanes().lane_sections().len().saturating_sub(1)
    };
    let first = road1
        .lanes()
        .lane_sections()
        .get(first_section)
        .ok_or_else(|| Error::named_exception("IndexError", "list index out of range"))?;
    let second = road2
        .lanes()
        .lane_sections()
        .first()
        .ok_or_else(|| Error::named_exception("IndexError", "list index out of range"))?;
    if first.left_lanes().len() != second.left_lanes().len()
        || first.right_lanes().len() != second.right_lanes().len()
    {
        let message = format!(
            "('Incoming road ', {}, ' and outcoming road ', {}, \
             'do not have the same number of left lanes.')",
            road1.id(),
            road2.id()
        );
        return Err(Error::named_exception("NotSameAmountOfLanesError", message));
    }
    let first_lane = first
        .left_lanes()
        .first()
        .ok_or_else(|| Error::named_exception("IndexError", "list index out of range"))?;
    let first_width = first_lane.widths().first().ok_or_else(|| {
        Error::validation(format!("road {} has a lane without a width", road1.id()))
    })?;
    let width = first_width.get_width(first_width.soffset());
    Ok((first.left_lanes().len() as i32, width))
}

fn junction_straight_length(radius: f64, spiral_part: f64) -> Result<f64, Error> {
    let angle = std::f64::consts::FRAC_PI_2;
    let cloth_angle = angle * spiral_part;
    let spiral_length = 2.0 * (cloth_angle * radius).abs();
    if spiral_length <= 1e-12 {
        return Err(Error::named_exception(
            "ZeroDivisionError",
            "float division by zero",
        ));
    }
    let spiral = Spiral::new(
        STD_START_CLOTH,
        1.0 / radius,
        Some(spiral_length),
        None,
        None,
    )?;
    let (x_end, y_end, _, _) = spiral.get_end_data(0.0, 0.0, 0.0);
    let x0 = x_end - radius * cloth_angle.sin();
    let y0 = y_end - radius * (1.0 - cloth_angle.cos());
    Ok(2.0 * (x0 + radius + y0))
}

#[expect(
    clippy::too_many_arguments,
    reason = "public helper mirrors the Python generator signature"
)]
pub fn create_junction_roads_standalone(
    angles: &[f64],
    radius: f64,
    junction: i32,
    spiral_part: f64,
    arc_part: f64,
    startnum: i32,
    n_lanes: i32,
    lane_width: f64,
) -> Result<Vec<Road>, Error> {
    let mut roads = Vec::new();
    let mut road_id = startnum;
    let straight_length = junction_straight_length(radius, spiral_part)?;
    for first in 0..angles.len() {
        for second in (first + 1)..angles.len() {
            let delta = angles[second] - angles[first] - std::f64::consts::PI;
            let road = if delta == 0.0 {
                create_straight_road(road_id, straight_length, junction, n_lanes, lane_width)
            } else {
                create_cloth_arc_cloth(
                    1.0 / radius,
                    delta * arc_part,
                    delta * spiral_part,
                    road_id,
                    junction,
                    STD_START_CLOTH,
                    n_lanes,
                    lane_width,
                )?
            };
            roads.push(road);
            road_id += 1;
        }
    }
    Ok(roads)
}

pub fn create_junction_roads_from_arc(
    roads: &mut [Road],
    angles: &[f64],
    radius: f64,
    junction: i32,
    arc_part: f64,
    startnum: i32,
) -> Result<Vec<Road>, Error> {
    let spiral_part = (1.0 - arc_part) / 2.0;
    let mut connecting = Vec::new();
    let mut road_id = startnum;
    let straight_length = junction_straight_length(radius, spiral_part)?;
    if roads.len() > angles.len() {
        return Err(Error::named_exception(
            "IndexError",
            "list index out of range",
        ));
    }
    for first in 0..roads.len().saturating_sub(1) {
        let contact = if first == 0 {
            roads[first].add_successor(ElementType::Junction, junction, None, 0)?;
            ContactPoint::End
        } else {
            roads[first].add_predecessor(ElementType::Junction, junction, None, 0)?;
            ContactPoint::Start
        };
        for second in (first + 1)..roads.len() {
            let mut delta = angles[second] - angles[first] - std::f64::consts::PI;
            if delta > std::f64::consts::PI {
                delta = -(2.0 * std::f64::consts::PI - delta);
            }
            let (lane_count, width) = get_lanes_offset(&roads[first], &roads[second], contact)?;
            let mut road = if delta.abs() < 1e-12 {
                create_straight_road(road_id, straight_length, junction, lane_count, width)
            } else {
                create_cloth_arc_cloth(
                    1.0 / radius,
                    delta * arc_part,
                    delta * spiral_part,
                    road_id,
                    junction,
                    STD_START_CLOTH,
                    lane_count,
                    width,
                )?
            };
            road.add_predecessor(ElementType::Road, roads[first].id(), Some(contact), 0)?;
            road.add_successor(
                ElementType::Road,
                roads[second].id(),
                Some(ContactPoint::Start),
                0,
            )?;
            connecting.push(road);
            road_id += 1;
        }
    }
    roads
        .last_mut()
        .ok_or_else(|| Error::named_exception("IndexError", "list index out of range"))?
        .add_predecessor(ElementType::Junction, junction, None, 0)?;
    Ok(connecting)
}

#[expect(clippy::too_many_arguments)]
pub fn create_junction_roads(
    roads: &mut [Road],
    angles: &[f64],
    radii: &[f64],
    junction: i32,
    _arc_part: f64,
    startnum: i32,
    inner_road_marks: Option<RoadMark>,
    outer_road_marks: Option<RoadMark>,
) -> Result<Vec<Road>, Error> {
    if roads.len() != angles.len() {
        return Err(Error::named_exception(
            "GeneralIssueInputArguments",
            "roads and angles do not have the same size.",
        ));
    }
    if radii.len() != 1 && radii.len() != roads.len() {
        return Err(Error::named_exception(
            "GeneralIssueInputArguments",
            "roads and R do not have the same size.",
        ));
    }
    let radii: Vec<f64> = if radii.len() == 1 {
        vec![radii[0]; roads.len()]
    } else {
        radii.to_vec()
    };
    let mut connecting = Vec::new();
    let mut road_id = startnum;
    for first in 0..roads.len().saturating_sub(1) {
        let contact = if first == 0 {
            roads[first].add_successor(ElementType::Junction, junction, None, 0)?;
            ContactPoint::End
        } else {
            roads[first].add_predecessor(ElementType::Junction, junction, None, 0)?;
            ContactPoint::Start
        };
        for second in (first + 1)..roads.len() {
            let mut delta = angles[second] - angles[first] - std::f64::consts::PI;
            if delta > std::f64::consts::PI {
                delta = -(2.0 * std::f64::consts::PI - delta);
            }
            let (lane_count, width) = get_lanes_offset(&roads[first], &roads[second], contact)?;
            let (mut road, straight, middle_curvature) = if delta.abs() < 1e-12 {
                (
                    create_straight_road(
                        road_id,
                        radii[first] + radii[second],
                        junction,
                        lane_count,
                        width,
                    ),
                    true,
                    0.0,
                )
            } else {
                let segments = solve_g2_clothoids(
                    -radii[first],
                    0.0,
                    0.0,
                    STD_START_CLOTH,
                    radii[second] * delta.cos(),
                    radii[second] * delta.sin(),
                    delta,
                    STD_START_CLOTH,
                )
                .ok_or_else(|| {
                    Error::validation(format!(
                        "could not fit a G2 connection between roads {} and {}",
                        roads[first].id(),
                        roads[second].id()
                    ))
                })?;
                let road = create_3cloths(
                    segments[0].start_curvature,
                    segments[0].end_curvature,
                    segments[0].length,
                    segments[1].start_curvature,
                    segments[1].end_curvature,
                    segments[1].length,
                    segments[2].start_curvature,
                    segments[2].end_curvature,
                    segments[2].length,
                    road_id,
                    junction,
                    lane_count,
                    width,
                    inner_road_marks.clone(),
                )?;
                (road, false, segments[1].start_curvature)
            };

            if straight
                && let (Some(section), Some(mark)) = (
                    road.lanes_mut().lane_sections_mut().first_mut(),
                    &inner_road_marks,
                )
            {
                section.center_lane_mut().roadmarks_mut().clear();
                section.center_lane_mut().add_roadmark(mark.clone());
                for lane in section.left_lanes_mut().iter_mut() {
                    lane.roadmarks_mut().clear();
                    lane.add_roadmark(mark.clone());
                }
                for lane in section.right_lanes_mut().iter_mut() {
                    lane.roadmarks_mut().clear();
                    lane.add_roadmark(mark.clone());
                }
            }

            if straight
                && roads.len() == 3
                && let Some(outer) = &outer_road_marks
            {
                let third = [0, 1, 2]
                    .into_iter()
                    .find(|candidate| *candidate != first && *candidate != second)
                    .unwrap_or(0);
                let ai = angles[first];
                let aj = angles[second];
                let ak = angles[third];
                let right_outer = !(ai < aj && ((ak < aj) || (ak > ai)));
                let section = road
                    .lanes_mut()
                    .lane_sections_mut()
                    .first_mut()
                    .ok_or_else(|| {
                        Error::named_exception("IndexError", "list index out of range")
                    })?;
                let lane = if right_outer {
                    section.right_lanes_mut().last_mut().ok_or_else(|| {
                        Error::named_exception("IndexError", "list index out of range")
                    })?
                } else {
                    section.left_lanes_mut().last_mut().ok_or_else(|| {
                        Error::named_exception("IndexError", "list index out of range")
                    })?
                };
                lane.roadmarks_mut().clear();
                lane.add_roadmark(outer.clone());
            }

            if !straight
                && let Some(outer) = &outer_road_marks
                && let Some(section) = road.lanes_mut().lane_sections_mut().first_mut()
            {
                if middle_curvature > 0.0 {
                    if let Some(lane) = section.left_lanes_mut().last_mut() {
                        lane.add_roadmark(outer.clone());
                    }
                } else if middle_curvature < 0.0
                    && let Some(lane) = section.right_lanes_mut().last_mut()
                {
                    lane.add_roadmark(outer.clone());
                }
            }

            road.add_predecessor(ElementType::Road, roads[first].id(), Some(contact), 0)?;
            road.add_successor(
                ElementType::Road,
                roads[second].id(),
                Some(ContactPoint::Start),
                0,
            )?;
            connecting.push(road);
            road_id += 1;
        }
    }
    roads
        .last_mut()
        .ok_or_else(|| Error::named_exception("IndexError", "list index out of range"))?
        .add_predecessor(ElementType::Junction, junction, None, 0)?;
    Ok(connecting)
}

fn create_junction_links(
    connection: &mut Connection,
    lane_count: i32,
    side: i32,
    sign: i32,
    from_offset: i32,
    to_offset: i32,
) {
    for index in 1..=lane_count {
        connection.add_lanelink(side * index + from_offset, side * sign * index + to_offset);
    }
}

pub fn create_junction(
    junction_roads: &[Road],
    id: i32,
    roads: &[Road],
    name: impl Into<String>,
) -> Result<Junction, Error> {
    let mut junction = Junction::default_junction(name, id);
    for road in junction_roads {
        let successor = road
            .successor()
            .ok_or_else(|| Error::validation("junction road has no successor"))?;
        let successor_id = successor
            .element_id()
            .parse::<i32>()
            .map_err(|_| Error::validation("linked road ID is not an integer"))?;
        if get_road_by_id(roads, successor_id).is_none() {
            return Err(Error::validation("linked road was not supplied"));
        }
        let successor_sign = if successor.contact_point() == Some(ContactPoint::Start) {
            1
        } else {
            -1
        };
        let successor_offset = road
            .lane_offset_successor(successor_id)
            .ok_or_else(|| Error::validation("successor lane offset is missing"))?;
        let last_section = road
            .lanes()
            .lane_sections()
            .last()
            .ok_or_else(|| Error::validation("junction road has no lane section"))?;
        let mut successor_connection = Connection::new(successor_id, road.id(), ContactPoint::End);
        create_junction_links(
            &mut successor_connection,
            last_section.right_lanes().len() as i32,
            -1,
            successor_sign,
            0,
            successor_offset,
        );
        create_junction_links(
            &mut successor_connection,
            last_section.left_lanes().len() as i32,
            1,
            successor_sign,
            0,
            successor_offset,
        );
        junction.add_connection(successor_connection);

        let predecessor = road
            .predecessor()
            .ok_or_else(|| Error::validation("junction road has no predecessor"))?;
        let predecessor_id = predecessor
            .element_id()
            .parse::<i32>()
            .map_err(|_| Error::validation("linked road ID is not an integer"))?;
        if get_road_by_id(roads, predecessor_id).is_none() {
            return Err(Error::validation("linked road was not supplied"));
        }
        let predecessor_sign = if predecessor.contact_point() == Some(ContactPoint::Start) {
            -1
        } else {
            1
        };
        let predecessor_offset = road
            .lane_offset_predecessor(predecessor_id)
            .ok_or_else(|| Error::validation("predecessor lane offset is missing"))?;
        let first_section = road
            .lanes()
            .lane_sections()
            .first()
            .ok_or_else(|| Error::validation("junction road has no lane section"))?;
        let mut predecessor_connection =
            Connection::new(predecessor_id, road.id(), ContactPoint::Start);
        create_junction_links(
            &mut predecessor_connection,
            first_section.right_lanes().len() as i32,
            -1,
            predecessor_sign,
            predecessor_offset,
            0,
        );
        create_junction_links(
            &mut predecessor_connection,
            first_section.left_lanes().len() as i32,
            1,
            predecessor_sign,
            predecessor_offset,
            0,
        );
        junction.add_connection(predecessor_connection);
    }
    Ok(junction)
}

pub fn create_direct_junction(
    _roads: &[Road],
    _id: i32,
    _name: impl Into<String>,
) -> Result<Junction, Error> {
    Err(Error::named_exception(
        "RemovedFunctionality",
        "The create_direct_junction has been removed, due to its very limited functionality, \
         please try the xodr.DirectJunctionCreator instead.",
    ))
}

pub fn get_road_by_id(roads: &[Road], id: i32) -> Option<&Road> {
    roads.iter().find(|road| road.id() == id)
}
