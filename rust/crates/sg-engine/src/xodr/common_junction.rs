use std::f64::consts::PI;

use crate::error::Error;

use super::clothoid::solve_g2_clothoids;
use super::enumerations::{ContactPoint, ElementType};
use super::generators::{STD_START_CLOTH, create_road};
use super::geometry::{GeometryType, Line, Spiral};
use super::junction_creator::{JunctionCreator, LaneSelection, RoadConnection};
use super::lane::LaneSection;
use super::lane_def::{LaneDef, LaneSide, std_roadmark_solid};
use super::links::{Connection, Junction};
use super::opendrive::{OpenDrive, Road, related_lanesection};

const TAU: f64 = 2.0 * PI;

#[derive(Debug, Clone, Copy)]
struct IncomingPlacement {
    x: f64,
    y: f64,
    heading: f64,
    radius: Option<f64>,
    angle: Option<f64>,
}

#[derive(Debug, Clone)]
struct IncomingRoad {
    road: Road,
    x: f64,
    y: f64,
    heading: f64,
    radius: Option<f64>,
    angle: Option<f64>,
    connection: RoadConnection,
    lane_offset_successor: Vec<(i32, i32)>,
    lane_offset_predecessor: Vec<(i32, i32)>,
}

impl IncomingRoad {
    fn road_id(&self) -> i32 {
        self.road.id()
    }

    fn contact_point(&self) -> ContactPoint {
        self.connection.contact_point_for_road()
    }

    fn connected_section_index(&self) -> isize {
        match self.connection {
            RoadConnection::Successor => -1,
            RoadConnection::Predecessor => 0,
        }
    }

    fn section(&self) -> Option<&LaneSection> {
        let sections = self.road.lanes().lane_sections();
        match self.connection {
            RoadConnection::Successor => sections.last(),
            RoadConnection::Predecessor => sections.first(),
        }
    }

    fn left_lanes(&self) -> i32 {
        self.section()
            .map(|section| section.left_lanes().len() as i32)
            .unwrap_or(0)
    }

    fn right_lanes(&self) -> i32 {
        self.section()
            .map(|section| section.right_lanes().len() as i32)
            .unwrap_or(0)
    }

    fn set_connecting_offset(&mut self, connecting_road_id: i32, offset: i32) {
        match self.connection {
            RoadConnection::Successor => self
                .lane_offset_successor
                .push((connecting_road_id, offset)),
            RoadConnection::Predecessor => self
                .lane_offset_predecessor
                .push((connecting_road_id, offset)),
        }
    }
}

fn wrapped_junction_angle(delta: f64) -> f64 {
    if delta > PI { -(TAU - delta) } else { delta }
}

fn junction_index_error() -> Error {
    Error::named_exception("IndexError", "list index out of range")
}

fn lane_link_sequence(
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

fn segments_to_geometries(
    segments: [super::clothoid::ClothoidSegment; 3],
) -> Result<Vec<GeometryType>, Error> {
    segments
        .into_iter()
        .map(|segment| {
            Spiral::new(
                segment.start_curvature,
                segment.end_curvature,
                Some(segment.length),
                None,
                None,
            )
            .map(GeometryType::Spiral)
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct CommonJunctionCreator {
    id: i32,
    startnum: i32,
    incoming: Vec<IncomingRoad>,
    junction_roads: Vec<Road>,
    junction: Junction,
    height: Option<f64>,
    circular: bool,
    generic: bool,
}

impl CommonJunctionCreator {
    pub fn new(id: i32, name: impl Into<String>, startnum: i32) -> Self {
        Self {
            id,
            startnum,
            incoming: Vec::new(),
            junction_roads: Vec::new(),
            junction: Junction::default_junction(name.into(), id),
            height: None,
            circular: false,
            generic: false,
        }
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn junction(&self) -> &Junction {
        &self.junction
    }

    pub fn get_connecting_roads(&self) -> &[Road] {
        &self.junction_roads
    }

    pub fn incoming_roads(&self) -> Vec<&Road> {
        self.incoming.iter().map(|road| &road.road).collect()
    }

    pub fn start_number(&self) -> i32 {
        self.startnum
    }

    fn add_incoming(
        &mut self,
        road: &mut Road,
        placement: IncomingPlacement,
        road_connection: Option<RoadConnection>,
    ) -> Result<(), Error> {
        let IncomingPlacement {
            x,
            y,
            heading,
            radius,
            angle,
        } = placement;
        let provided_connection = road_connection;
        let connection = match road_connection {
            Some(connection) => connection,
            None => {
                if road
                    .successor()
                    .is_some_and(|link| link.element_id() == self.id.to_string())
                {
                    RoadConnection::Successor
                } else if road
                    .predecessor()
                    .is_some_and(|link| link.element_id() == self.id.to_string())
                {
                    RoadConnection::Predecessor
                } else {
                    return Err(Error::named_exception(
                        "UndefinedRoadNetwork",
                        format!(
                            "road : {} is not connected to junction: {}",
                            road.id(),
                            self.id
                        ),
                    ));
                }
            }
        };
        if road.is_adjustable_planview() {
            if road.lanes().lane_sections().is_empty() {
                return Err(Error::named_exception(
                    "GeneralIssueInputArguments",
                    format!(
                        "road {} has an AdjustablePlanview without lanes; lanes cannot be taken \
                         from the neighbors through junction {}, define the lanes of the road.",
                        road.id(),
                        self.id
                    ),
                ));
            }
            if connection == RoadConnection::Successor {
                return Err(Error::named_exception(
                    "GeneralIssueInputArguments",
                    format!(
                        "road {} has an AdjustablePlanview and can only connect to the common \
                         junction {} with its start (predecessor), not with its end.",
                        road.id(),
                        self.id
                    ),
                ));
            }
        }
        if let Some(connection) = provided_connection {
            match connection {
                RoadConnection::Successor => {
                    road.add_successor(ElementType::Junction, self.id, None, 0)?;
                }
                RoadConnection::Predecessor => {
                    road.add_predecessor(ElementType::Junction, self.id, None, 0)?;
                }
            }
        }
        self.incoming.push(IncomingRoad {
            road: road.clone(),
            x,
            y,
            heading,
            radius,
            angle,
            connection,
            lane_offset_successor: Vec::new(),
            lane_offset_predecessor: Vec::new(),
        });
        Ok(())
    }

    pub fn add_incoming_road_cartesian_geometry(
        &mut self,
        road: &mut Road,
        x: f64,
        y: f64,
        heading: f64,
        road_connection: Option<RoadConnection>,
    ) -> Result<(), Error> {
        self.generic = true;
        self.add_incoming(
            road,
            IncomingPlacement {
                x,
                y,
                heading,
                radius: None,
                angle: None,
            },
            road_connection,
        )
    }

    pub fn add_incoming_road_circular_geometry(
        &mut self,
        road: &mut Road,
        radius: f64,
        angle: f64,
        road_connection: Option<RoadConnection>,
    ) -> Result<(), Error> {
        self.circular = true;
        self.add_incoming(
            road,
            IncomingPlacement {
                x: radius * angle.cos(),
                y: radius * angle.sin(),
                heading: angle + PI,
                radius: Some(radius),
                angle: Some(angle),
            },
            road_connection,
        )
    }

    pub fn add_constant_elevation(&mut self, height: f64) {
        self.height = Some(height);
        for road in &mut self.junction_roads {
            road.add_elevation(0.0, height, 0.0, 0.0, 0.0);
        }
    }

    fn incoming_index(&self, road_id: i32) -> Result<usize, Error> {
        self.incoming
            .iter()
            .position(|road| road.road_id() == road_id)
            .ok_or_else(junction_index_error)
    }

    pub fn contact_point_for_connecting_road(&self, road_id: i32) -> Result<ContactPoint, Error> {
        let index = self.incoming_index(road_id)?;
        Ok(self.incoming[index].contact_point())
    }

    pub fn connecting_lane_section(&self, road_index: usize) -> Result<isize, Error> {
        self.incoming
            .get(road_index)
            .map(IncomingRoad::connected_section_index)
            .ok_or_else(junction_index_error)
    }

    pub fn minimum_lanes_to_connect(
        incoming: &Road,
        linked: &Road,
    ) -> Result<(Vec<i32>, Vec<i32>), Error> {
        let (_, _, incoming_section) = related_lanesection(incoming, linked);
        let (_, sign, linked_section) = related_lanesection(linked, incoming);
        let incoming_section = incoming_section.ok_or_else(junction_index_error)?;
        let linked_section = linked_section.ok_or_else(junction_index_error)?;
        let incoming_lanes = incoming
            .lanes()
            .lane_sections()
            .get(incoming_section)
            .ok_or_else(junction_index_error)?;
        let linked_lanes = linked
            .lanes()
            .lane_sections()
            .get(linked_section)
            .ok_or_else(junction_index_error)?;
        let incoming_left = incoming_lanes.left_lanes().len() as i32;
        let incoming_right = incoming_lanes.right_lanes().len() as i32;
        let linked_left = linked_lanes.left_lanes().len() as i32;
        let linked_right = linked_lanes.right_lanes().len() as i32;
        let mut incoming_ids = Vec::new();
        let mut linked_ids = Vec::new();
        match sign {
            Some(1) => {
                for index in 1..=incoming_left.min(linked_left) {
                    incoming_ids.push(index);
                    linked_ids.push(index);
                }
                for index in 1..=incoming_right.min(linked_right) {
                    incoming_ids.push(-index);
                    linked_ids.push(-index);
                }
            }
            Some(-1) => {
                for index in 1..=incoming_left.min(linked_right) {
                    incoming_ids.push(index);
                    linked_ids.push(-index);
                }
                for index in 1..=incoming_right.min(linked_left) {
                    incoming_ids.push(-index);
                    linked_ids.push(index);
                }
            }
            _ => {}
        }
        Ok((incoming_ids, linked_ids))
    }

    pub fn minimum_lanes_for_roads(
        &self,
        incoming_road_id: i32,
        linked_road_id: i32,
    ) -> Result<(Vec<i32>, Vec<i32>), Error> {
        let incoming = &self.incoming[self.incoming_index(incoming_road_id)?].road;
        let linked = &self.incoming[self.incoming_index(linked_road_id)?].road;
        Self::minimum_lanes_to_connect(incoming, linked)
    }

    fn lane_widths(&self, road_index: usize, left: bool) -> Result<Vec<f64>, Error> {
        let incoming = self
            .incoming
            .get(road_index)
            .ok_or_else(junction_index_error)?;
        let section = incoming.section().ok_or_else(junction_index_error)?;
        let local_s = match incoming.connection {
            RoadConnection::Predecessor => 0.0,
            RoadConnection::Successor => incoming.road.planview().get_total_length() - section.s(),
        };
        let lanes = if left {
            section.left_lanes()
        } else {
            section.right_lanes()
        };
        Ok(lanes.iter().map(|lane| lane.get_width(local_s)).collect())
    }

    fn lane_width(&self, lane_id: i32, road_index: usize) -> Result<f64, Error> {
        if lane_id == 0 {
            return Err(junction_index_error());
        }
        let incoming = self
            .incoming
            .get(road_index)
            .ok_or_else(junction_index_error)?;
        let section = incoming.section().ok_or_else(junction_index_error)?;
        let lanes = if lane_id < 0 {
            section.right_lanes()
        } else {
            section.left_lanes()
        };
        lanes
            .get(lane_id.unsigned_abs() as usize - 1)
            .map(|lane| lane.get_width(0.0))
            .ok_or_else(junction_index_error)
    }

    fn lane_offset_before(&self, lane_id: i32, road_index: usize) -> Result<f64, Error> {
        if lane_id == 0 {
            return Err(junction_index_error());
        }
        let incoming = self
            .incoming
            .get(road_index)
            .ok_or_else(junction_index_error)?;
        let section = incoming.section().ok_or_else(junction_index_error)?;
        let lanes = if lane_id < 0 {
            section.right_lanes()
        } else {
            section.left_lanes()
        };
        let count = lane_id.unsigned_abs() as usize;
        if lanes.len() < count {
            return Err(junction_index_error());
        }
        Ok(lanes
            .iter()
            .take(count - 1)
            .map(|lane| lane.get_width(0.0))
            .sum())
    }

    pub fn get_lane_defs(
        &self,
        first_index: usize,
        second_index: usize,
        connecting_road_length: f64,
        allow_empty_lane: bool,
    ) -> Result<(LaneSide, LaneSide), Error> {
        let incoming = self
            .incoming
            .get(first_index)
            .ok_or_else(junction_index_error)?;
        let outgoing = self
            .incoming
            .get(second_index)
            .ok_or_else(junction_index_error)?;
        let (left_start, right_start, n_left, n_right) = match incoming.connection {
            RoadConnection::Successor => (
                self.lane_widths(first_index, true)?,
                self.lane_widths(first_index, false)?,
                incoming.left_lanes(),
                incoming.right_lanes(),
            ),
            RoadConnection::Predecessor => (
                self.lane_widths(first_index, false)?,
                self.lane_widths(first_index, true)?,
                incoming.right_lanes(),
                incoming.left_lanes(),
            ),
        };
        let (left_end, right_end) = match outgoing.connection {
            RoadConnection::Successor => (
                self.lane_widths(second_index, false)?,
                self.lane_widths(second_index, true)?,
            ),
            RoadConnection::Predecessor => (
                self.lane_widths(second_index, true)?,
                self.lane_widths(second_index, false)?,
            ),
        };
        let make_side =
            |start: Vec<f64>, end: Vec<f64>, lane_count: i32, allow_empty: bool| -> LaneSide {
                if start.len() == end.len() {
                    LaneSide::Definitions(vec![LaneDef::new(
                        0.0,
                        connecting_road_length,
                        lane_count,
                        lane_count,
                        None,
                        start,
                        end,
                    )])
                } else if allow_empty {
                    let count = start.len().min(end.len());
                    LaneSide::Definitions(vec![LaneDef::new(
                        0.0,
                        connecting_road_length,
                        count as i32,
                        count as i32,
                        None,
                        start.into_iter().take(count).collect(),
                        end.into_iter().take(count).collect(),
                    )])
                } else {
                    LaneSide::Constant(0)
                }
            };
        Ok((
            make_side(left_start, left_end, n_left, allow_empty_lane),
            make_side(right_start, right_end, n_right, allow_empty_lane),
        ))
    }

    fn geometry_from_circular(
        &self,
        first: usize,
        second: usize,
    ) -> Result<Vec<GeometryType>, Error> {
        let first_road = self.incoming.get(first).ok_or_else(junction_index_error)?;
        let second_road = self.incoming.get(second).ok_or_else(junction_index_error)?;
        let radius_first = first_road.radius.ok_or_else(junction_index_error)?;
        let radius_second = second_road.radius.ok_or_else(junction_index_error)?;
        let angle_first = first_road.angle.ok_or_else(junction_index_error)?;
        let angle_second = second_road.angle.ok_or_else(junction_index_error)?;
        let delta = wrapped_junction_angle(angle_second - angle_first - PI);
        if delta == 0.0 {
            return Ok(vec![GeometryType::Line(Line::new(
                radius_first + radius_second,
            ))]);
        }
        let segments = solve_g2_clothoids(
            -radius_first,
            0.0,
            0.0,
            STD_START_CLOTH,
            radius_second * delta.cos(),
            radius_second * delta.sin(),
            delta,
            STD_START_CLOTH,
        )
        .ok_or_else(|| {
            Error::validation(format!(
                "could not fit a circular G2 connection between roads {} and {}",
                first_road.road_id(),
                second_road.road_id()
            ))
        })?;
        segments_to_geometries(segments)
    }

    fn geometry_from_cartesian(
        &self,
        first: usize,
        second: usize,
    ) -> Result<Vec<GeometryType>, Error> {
        let first_road = self.incoming.get(first).ok_or_else(junction_index_error)?;
        let second_road = self.incoming.get(second).ok_or_else(junction_index_error)?;
        let segments = solve_g2_clothoids(
            first_road.x,
            first_road.y,
            first_road.heading,
            STD_START_CLOTH,
            second_road.x,
            second_road.y,
            second_road.heading - PI,
            STD_START_CLOTH,
        )
        .ok_or_else(|| {
            Error::validation(format!(
                "could not fit a Cartesian G2 connection between roads {} and {}",
                first_road.road_id(),
                second_road.road_id()
            ))
        })?;
        segments_to_geometries(segments)
    }

    fn connection_geometry(&self, first: usize, second: usize) -> Result<Vec<GeometryType>, Error> {
        if self.circular {
            self.geometry_from_circular(first, second)
        } else if self.generic {
            self.geometry_from_cartesian(first, second)
        } else {
            Err(Error::validation(
                "junction geometry requires circular or Cartesian incoming roads",
            ))
        }
    }

    fn add_creation_height(&self, road: &mut Road) -> Result<(), Error> {
        if let Some(height) = self.height {
            road.add_elevation(0.0, height, 0.0, 0.0, 0.0);
            road.add_superelevation(0.0, 0.0, 0.0, 0.0, 0.0)?;
        }
        Ok(())
    }

    fn add_connection_full(&mut self, connecting_road: &Road) -> Result<(), Error> {
        let successor = connecting_road
            .successor()
            .and_then(|link| link.element_id().parse::<i32>().ok())
            .ok_or_else(junction_index_error)?;
        let predecessor = connecting_road
            .predecessor()
            .and_then(|link| link.element_id().parse::<i32>().ok())
            .ok_or_else(junction_index_error)?;

        let successor_incoming = self
            .incoming
            .iter()
            .find(|incoming| incoming.road_id() == successor)
            .ok_or_else(junction_index_error)?;
        let (_, successor_sign, _) = related_lanesection(connecting_road, &successor_incoming.road);
        let successor_sign = successor_sign.ok_or_else(|| {
            Error::validation("unable to determine the successor lane linking sign")
        })?;
        let successor_offset = connecting_road
            .lane_offset_successor(successor)
            .ok_or_else(junction_index_error)?;
        let last_section = connecting_road
            .lanes()
            .lane_sections()
            .last()
            .ok_or_else(junction_index_error)?;
        let mut successor_connection =
            Connection::new(successor, connecting_road.id(), ContactPoint::End);
        lane_link_sequence(
            &mut successor_connection,
            last_section.right_lanes().len() as i32,
            -1,
            successor_sign,
            0,
            successor_offset,
        );
        lane_link_sequence(
            &mut successor_connection,
            last_section.left_lanes().len() as i32,
            1,
            successor_sign,
            0,
            successor_offset,
        );

        let predecessor_incoming = self
            .incoming
            .iter()
            .find(|incoming| incoming.road_id() == predecessor)
            .ok_or_else(junction_index_error)?;
        let (_, predecessor_sign, _) =
            related_lanesection(connecting_road, &predecessor_incoming.road);
        let predecessor_sign = predecessor_sign.ok_or_else(|| {
            Error::validation("unable to determine the predecessor lane linking sign")
        })?;
        let predecessor_offset = connecting_road
            .lane_offset_predecessor(predecessor)
            .ok_or_else(junction_index_error)?;
        let first_section = connecting_road
            .lanes()
            .lane_sections()
            .first()
            .ok_or_else(junction_index_error)?;
        let mut predecessor_connection =
            Connection::new(predecessor, connecting_road.id(), ContactPoint::Start);
        lane_link_sequence(
            &mut predecessor_connection,
            first_section.right_lanes().len() as i32,
            -1,
            predecessor_sign,
            predecessor_offset,
            0,
        );
        lane_link_sequence(
            &mut predecessor_connection,
            first_section.left_lanes().len() as i32,
            1,
            predecessor_sign,
            predecessor_offset,
            0,
        );

        self.junction.add_connection(successor_connection);
        self.junction.add_connection(predecessor_connection);
        Ok(())
    }

    fn create_connecting_roads_equal_lanes(
        &mut self,
        first_index: usize,
        second_index: usize,
    ) -> Result<(), Error> {
        let first = self
            .incoming
            .get(first_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let second = self
            .incoming
            .get(second_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let geometry = self.connection_geometry(first_index, second_index)?;
        let length: f64 = geometry.iter().map(GeometryType::length).sum();
        let (left_lanes, right_lanes) =
            self.get_lane_defs(first_index, second_index, length, false)?;
        let mut connecting_road = create_road(
            geometry,
            self.startnum,
            left_lanes,
            right_lanes,
            self.id,
            Some(std_roadmark_solid()),
            1.0,
            None,
        )?;
        self.add_creation_height(&mut connecting_road)?;
        connecting_road.add_predecessor(
            ElementType::Road,
            first.road_id(),
            Some(first.contact_point()),
            0,
        )?;
        connecting_road.add_successor(
            ElementType::Road,
            second.road_id(),
            Some(second.contact_point()),
            0,
        )?;
        self.add_connection_full(&connecting_road)?;
        self.junction_roads.push(connecting_road);
        self.startnum += 1;
        Ok(())
    }

    fn create_connecting_roads_unequal_lanes(
        &mut self,
        first_index: usize,
        second_index: usize,
    ) -> Result<(), Error> {
        let first = self
            .incoming
            .get(first_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let second = self
            .incoming
            .get(second_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let geometry = self.connection_geometry(first_index, second_index)?;
        let length: f64 = geometry.iter().map(GeometryType::length).sum();
        let (left_lanes, right_lanes) =
            self.get_lane_defs(first_index, second_index, length, true)?;
        let mut connecting_road = create_road(
            geometry,
            self.startnum,
            left_lanes,
            right_lanes,
            self.id,
            Some(std_roadmark_solid()),
            3.0,
            None,
        )?;
        self.add_creation_height(&mut connecting_road)?;
        connecting_road.add_predecessor(
            ElementType::Road,
            first.road_id(),
            Some(first.contact_point()),
            0,
        )?;
        connecting_road.add_successor(
            ElementType::Road,
            second.road_id(),
            Some(second.contact_point()),
            0,
        )?;

        let (first_ids, connecting_ids) =
            Self::minimum_lanes_to_connect(&first.road, &connecting_road)?;
        if first_ids.len() != connecting_ids.len() {
            return Err(junction_index_error());
        }
        let mut first_connection =
            Connection::new(first.road_id(), connecting_road.id(), ContactPoint::Start);
        for (road_lane, connecting_lane) in first_ids.iter().zip(&connecting_ids) {
            first_connection.add_lanelink(*road_lane, *connecting_lane);
        }

        let (second_ids, connecting_ids) =
            Self::minimum_lanes_to_connect(&second.road, &connecting_road)?;
        if second_ids.len() != connecting_ids.len() {
            return Err(junction_index_error());
        }
        let mut second_connection =
            Connection::new(second.road_id(), connecting_road.id(), ContactPoint::End);
        for (road_lane, connecting_lane) in second_ids.iter().zip(&connecting_ids) {
            second_connection.add_lanelink(*road_lane, *connecting_lane);
        }
        self.junction.add_connection(first_connection);
        self.junction.add_connection(second_connection);
        self.junction_roads.push(connecting_road);
        self.startnum += 1;
        Ok(())
    }

    fn create_connecting_road_with_lane_input(
        &mut self,
        first_index: usize,
        second_index: usize,
        first_lane: i32,
        second_lane: i32,
    ) -> Result<(), Error> {
        if first_lane == 0 || second_lane == 0 {
            return Err(junction_index_error());
        }
        let first = self
            .incoming
            .get(first_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let second = self
            .incoming
            .get(second_index)
            .cloned()
            .ok_or_else(junction_index_error)?;
        let same_connection = first.connection == second.connection;
        let same_sign = first_lane.signum() == second_lane.signum();
        if (same_connection && same_sign) || (!same_connection && !same_sign) {
            return Err(Error::named_exception(
                "MixingDrivingDirection",
                format!(
                    "driving direction not consistent when trying to make connection between \
                     roads:{} and {}",
                    first.road_id(),
                    second.road_id()
                ),
            ));
        }
        let start_offset = self.lane_offset_before(first_lane, first_index)?;
        let end_offset = self.lane_offset_before(second_lane, second_index)?;
        let start_width = self.lane_width(first_lane, first_index)?;
        let end_width = self.lane_width(second_lane, second_index)?;
        let first_sign = first_lane.signum();
        let second_sign = second_lane.signum();
        let angle_offset_start = if first.connection == RoadConnection::Successor {
            first_sign as f64 * PI / 2.0
        } else {
            -(first_sign as f64) * PI / 2.0
        };
        let angle_offset_end = if second.connection == RoadConnection::Successor {
            -(second_sign as f64) * PI / 2.0
        } else {
            second_sign as f64 * PI / 2.0
        };

        let (start_x, start_y, start_heading, end_x, end_y, end_heading) = if self.circular {
            let radius_first = first.radius.ok_or_else(junction_index_error)?;
            let radius_second = second.radius.ok_or_else(junction_index_error)?;
            let angle_first = first.angle.ok_or_else(junction_index_error)?;
            let angle_second = second.angle.ok_or_else(junction_index_error)?;
            let delta = wrapped_junction_angle(angle_second - angle_first - PI);
            (
                -radius_first,
                start_offset * angle_offset_start.sin(),
                0.0,
                radius_second * delta.cos() + end_offset * (delta + angle_offset_end).cos(),
                radius_second * delta.sin() + end_offset * (delta + angle_offset_end).sin(),
                delta,
            )
        } else if self.generic {
            (
                first.x + start_offset * (first.heading + angle_offset_start).cos(),
                first.y + start_offset * (first.heading + angle_offset_start).sin(),
                first.heading,
                second.x + end_offset * (second.heading - angle_offset_end).cos(),
                second.y + end_offset * (second.heading - angle_offset_end).sin(),
                second.heading - PI,
            )
        } else {
            return Err(Error::validation(
                "junction geometry requires circular or Cartesian incoming roads",
            ));
        };
        let segments = solve_g2_clothoids(
            start_x,
            start_y,
            start_heading,
            STD_START_CLOTH,
            end_x,
            end_y,
            end_heading,
            STD_START_CLOTH,
        )
        .ok_or_else(|| {
            Error::validation(format!(
                "could not fit a lane-connection G2 curve between roads {} and {}",
                first.road_id(),
                second.road_id()
            ))
        })?;
        let geometry = segments_to_geometries(segments)?;
        let (left_lanes, right_lanes) = match first.connection {
            RoadConnection::Successor => {
                if first_lane < 0 {
                    (0, 1)
                } else {
                    (1, 0)
                }
            }
            RoadConnection::Predecessor => {
                if first_lane < 0 {
                    (1, 0)
                } else {
                    (0, 1)
                }
            }
        };
        let mut connecting_road = create_road(
            geometry,
            self.startnum,
            LaneSide::Constant(left_lanes),
            LaneSide::Constant(right_lanes),
            self.id,
            Some(std_roadmark_solid()),
            start_width,
            Some(end_width),
        )?;
        self.add_creation_height(&mut connecting_road)?;

        let mut predecessor_offset = first_lane.signum() * (first_lane.unsigned_abs() as i32 - 1);
        if first.connection == RoadConnection::Predecessor {
            predecessor_offset = -predecessor_offset;
        }
        let mut successor_offset = second_lane.signum() * (second_lane.unsigned_abs() as i32 - 1);
        if second.connection == RoadConnection::Successor {
            successor_offset = -successor_offset;
        }
        connecting_road.add_predecessor(
            ElementType::Road,
            first.road_id(),
            Some(first.contact_point()),
            predecessor_offset,
        )?;
        connecting_road.add_successor(
            ElementType::Road,
            second.road_id(),
            Some(second.contact_point()),
            successor_offset,
        )?;

        self.incoming[first_index].set_connecting_offset(connecting_road.id(), -predecessor_offset);
        self.incoming[second_index].set_connecting_offset(connecting_road.id(), -successor_offset);

        let mut connection =
            Connection::new(first.road_id(), connecting_road.id(), ContactPoint::Start);
        connection.add_lanelink(first_lane, if left_lanes > 0 { 1 } else { -1 });
        self.junction_roads.push(connecting_road);
        self.junction.add_connection(connection);
        self.startnum += 1;
        Ok(())
    }

    pub fn add_connection(
        &mut self,
        road_one_id: i32,
        road_two_id: i32,
        lane_one_id: Option<LaneSelection>,
        lane_two_id: Option<LaneSelection>,
    ) -> Result<(), Error> {
        let first_index = self.incoming_index(road_one_id)?;
        let second_index = self.incoming_index(road_two_id)?;
        let automatic = matches!(
            (&lane_one_id, &lane_two_id),
            (None, None) | (Some(LaneSelection::All), Some(LaneSelection::All))
        );
        if automatic {
            let first = &self.incoming[first_index];
            let second = &self.incoming[second_index];
            let equal_lanes = first.left_lanes() == first.right_lanes()
                && second.left_lanes() == second.right_lanes()
                && first.left_lanes() == second.right_lanes();
            return if equal_lanes {
                self.create_connecting_roads_equal_lanes(first_index, second_index)
            } else {
                self.create_connecting_roads_unequal_lanes(first_index, second_index)
            };
        }
        let (Some(lane_one_id), Some(lane_two_id)) = (lane_one_id, lane_two_id) else {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "if lane input is used, both has to be provided",
            ));
        };
        let (LaneSelection::Ids(first_lanes), LaneSelection::Ids(second_lanes)) =
            (lane_one_id, lane_two_id)
        else {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "if lane input is used, both has to be provided",
            ));
        };
        for (index, first_lane) in first_lanes.iter().copied().enumerate() {
            let second_lane = second_lanes
                .get(index)
                .copied()
                .ok_or_else(junction_index_error)?;
            self.create_connecting_road_with_lane_input(
                first_index,
                second_index,
                first_lane,
                second_lane,
            )?;
        }
        Ok(())
    }
}

impl JunctionCreator for CommonJunctionCreator {
    fn junction(&self) -> &Junction {
        &self.junction
    }

    fn connecting_roads(&self) -> &[Road] {
        &self.junction_roads
    }

    fn apply_to(&mut self, open_drive: &mut OpenDrive) -> Result<(), Error> {
        for incoming in &self.incoming {
            if let Some(road) = open_drive.road_mut(incoming.road_id()) {
                for (connecting_id, offset) in &incoming.lane_offset_successor {
                    road.set_lane_offset_successor(*connecting_id, *offset);
                }
                for (connecting_id, offset) in &incoming.lane_offset_predecessor {
                    road.set_lane_offset_predecessor(*connecting_id, *offset);
                }
            }
        }
        for road in &self.junction_roads {
            if open_drive.road(road.id()).is_none() {
                open_drive.add_road(road.clone())?;
            }
        }
        open_drive.add_junction(self.junction.clone())?;
        Ok(())
    }
}
