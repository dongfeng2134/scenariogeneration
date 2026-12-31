use std::collections::HashMap;
use std::f64::consts::TAU;

use super::enumerations::{ContactPoint, ElementType, LaneLayer};
use super::lane::{ExplicitRoadLine, Lane, LaneSection, Lanes, RoadLine};
use super::opendrive::{OpenDrive, Road};
use super::utils::float_string;

pub fn wrap_2pi(angle: f64) -> f64 {
    angle.rem_euclid(TAU)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}

impl Pose {
    pub fn new(x: f64, y: f64, h: f64) -> Self {
        Self { x, y, h }
    }

    pub fn of(road: &Road, at_end: bool) -> Self {
        let (x, y, h) = if at_end {
            road.planview().end_pose()
        } else {
            road.planview().start_pose()
        };
        Self { x, y, h }
    }

    pub fn turned(self, angle: f64) -> Self {
        Self {
            h: wrap_2pi(self.h + angle),
            ..self
        }
    }

    pub fn shifted(self, lateral: f64) -> Self {
        Self {
            x: self.x - lateral * self.h.sin(),
            y: self.y + lateral * self.h.cos(),
            h: self.h,
        }
    }

    pub fn along(self, other: Self) -> f64 {
        (other.x - self.x) * self.h.cos() + (other.y - self.y) * self.h.sin()
    }

    pub fn lateral(self, other: Self) -> f64 {
        -(other.x - self.x) * self.h.sin() + (other.y - self.y) * self.h.cos()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Contact<'a> {
    pub road: &'a Road,
    pub at_end: bool,
}

impl<'a> Contact<'a> {
    pub fn new(road: &'a Road, at_end: bool) -> Self {
        Self { road, at_end }
    }

    pub fn s(&self) -> f64 {
        if self.at_end {
            self.road.planview().get_total_length()
        } else {
            0.0
        }
    }

    pub fn lanesection_index(&self) -> usize {
        if self.at_end {
            self.road.lanes().lane_sections().len().saturating_sub(1)
        } else {
            0
        }
    }

    pub fn pose(&self) -> Pose {
        Pose::of(self.road, self.at_end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectionLayout {
    pub main_from_end: bool,
    pub neighbor_from_end: bool,
    pub direct_junction: bool,
}

impl ConnectionLayout {
    pub fn new(main_from_end: bool, neighbor_from_end: bool) -> Self {
        Self {
            main_from_end,
            neighbor_from_end,
            direct_junction: false,
        }
    }

    pub fn direct(main_from_end: bool, neighbor_from_end: bool) -> Self {
        Self {
            main_from_end,
            neighbor_from_end,
            direct_junction: true,
        }
    }

    pub fn head_on(&self) -> bool {
        self.main_from_end == self.neighbor_from_end
    }
}

impl Default for ConnectionLayout {
    fn default() -> Self {
        Self::new(false, false)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneBoundary {
    pub lane_id: i32,
    pub position: f64,
}

impl LaneBoundary {
    pub fn meets(&self, other: &Self) -> bool {
        (self.position - other.position).abs() < 1e-6
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContinuedLine {
    pub length: f64,
    pub space: f64,
    pub t_offset: f64,
    pub s_offset: f64,
    pub width: f64,
    pub rule: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    pub value: f64,
    pub slope: f64,
}

#[derive(Debug, Clone)]
pub struct RoadAdjuster {
    pub(crate) main_id: i32,
    pub(crate) neighbor_ids: Vec<i32>,
}

impl RoadAdjuster {
    pub fn new(main: &Road, predecessor: Option<&Road>, successor: Option<&Road>) -> Self {
        let mut neighbor_ids = Vec::new();
        if let Some(predecessor) = predecessor {
            neighbor_ids.push(predecessor.id());
        }
        if let Some(successor) = successor {
            neighbor_ids.push(successor.id());
        }
        Self {
            main_id: main.id(),
            neighbor_ids,
        }
    }

    pub fn main_id(&self) -> i32 {
        self.main_id
    }

    pub fn adjust_roads(&mut self, roads: &mut [Road]) -> usize {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return 0;
        };
        let mut network = OpenDrive::new("adjustment", "1", "9", None::<String>);
        let mut selected: Vec<usize> = vec![main_index];
        for neighbor_id in &self.neighbor_ids {
            if let Some(index) = roads.iter().position(|road| road.id() == *neighbor_id)
                && !selected.contains(&index)
                && !roads[index].is_adjustable_planview()
            {
                selected.push(index);
            }
        }
        for index in &selected {
            if network.add_road(roads[*index].clone()).is_err() {
                return 0;
            }
        }
        if !selected
            .iter()
            .any(|index| roads[*index].planview().adjusted)
        {
            return 0;
        }
        if network.adjust_startpoints().is_err() {
            return 0;
        }
        let mut adjusted = 0;
        for index in selected {
            if let Some(updated) = network.road(roads[index].id()) {
                if !roads[index].planview().adjusted && updated.planview().adjusted {
                    adjusted += 1;
                }
                *roads[index].planview_mut() = updated.planview().clone();
                *roads[index].lanes_mut() = updated.lanes().clone();
                if !updated.is_adjustable_planview() {
                    roads[index].adjustable_planview = None;
                }
            }
        }
        adjusted
    }

    pub fn check(&self, roads: &[Road]) -> Vec<String> {
        let main = roads.iter().find(|road| road.id() == self.main_id);
        let Some(main) = main else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        for neighbor_id in &self.neighbor_ids {
            let Some(neighbor) = roads.iter().find(|road| road.id() == *neighbor_id) else {
                continue;
            };
            if !main.planview().adjusted || !neighbor.planview().adjusted {
                continue;
            }
            if let Some(link) = main.successor()
                && link.element_type() == Some(ElementType::Road)
                && link.element_id() == neighbor.id().to_string()
            {
                let (main_x, main_y, main_h) = main.planview().end_pose();
                let (other_x, other_y, other_h) = match link.contact_point() {
                    Some(ContactPoint::Start) => neighbor.planview().start_pose(),
                    _ => neighbor.planview().end_pose(),
                };
                let distance = ((main_x - other_x).powi(2) + (main_y - other_y).powi(2)).sqrt();
                let mut heading_difference = (main_h - other_h).abs() % TAU;
                if heading_difference > std::f64::consts::PI {
                    heading_difference = TAU - heading_difference;
                }
                if distance > 1e-6 || heading_difference > 1e-6 {
                    problems.push(format!(
                        "Road {} (end) and road {} (start) are linked but do not meet: \
                         {} m apart, headings differ by {} rad.",
                        main.id(),
                        neighbor.id(),
                        float_string(distance),
                        float_string(heading_difference)
                    ));
                }
            }
            if let Some(link) = main.predecessor()
                && link.element_type() == Some(ElementType::Road)
                && link.element_id() == neighbor.id().to_string()
            {
                let (main_x, main_y, main_h) = main.planview().start_pose();
                let (other_x, other_y, mut other_h) = match link.contact_point() {
                    Some(ContactPoint::Start) => neighbor.planview().start_pose(),
                    _ => neighbor.planview().end_pose(),
                };
                if link.contact_point() == Some(ContactPoint::Start) {
                    other_h = wrap_2pi(other_h + std::f64::consts::PI);
                }
                let distance = ((main_x - other_x).powi(2) + (main_y - other_y).powi(2)).sqrt();
                let mut heading_difference = (main_h - other_h).abs() % TAU;
                if heading_difference > std::f64::consts::PI {
                    heading_difference = TAU - heading_difference;
                }
                if distance > 1e-6 || heading_difference > 1e-6 {
                    problems.push(format!(
                        "Road {} (start) and road {} are linked but do not meet: \
                         {} m apart, headings differ by {} rad.",
                        main.id(),
                        neighbor.id(),
                        float_string(distance),
                        float_string(heading_difference)
                    ));
                }
            }
        }
        problems
    }

    pub fn priority(&self) -> Option<i32> {
        Some(1)
    }

    pub fn domain(&self) -> &'static str {
        "planview"
    }
}

#[derive(Debug, Clone)]
pub struct RoadConnectionData {
    pub neighbor_id: Option<i32>,
    pub layout: Option<ConnectionLayout>,
}

#[derive(Debug, Clone)]
pub struct SimpleRoadAdjuster {
    road: RoadAdjuster,
    pub domain: String,
    pub predecessor_connection: RoadConnectionData,
    pub successor_connection: RoadConnectionData,
}

impl SimpleRoadAdjuster {
    pub fn new(
        domain: impl Into<String>,
        main: &Road,
        predecessor: Option<&Road>,
        successor: Option<&Road>,
        predecessor_layout: Option<ConnectionLayout>,
        successor_layout: Option<ConnectionLayout>,
    ) -> Self {
        let road = RoadAdjuster {
            main_id: main.id(),
            neighbor_ids: predecessor
                .into_iter()
                .chain(successor)
                .map(Road::id)
                .collect(),
        };
        Self {
            road,
            domain: domain.into(),
            predecessor_connection: RoadConnectionData {
                neighbor_id: predecessor.map(Road::id),
                layout: predecessor_layout,
            },
            successor_connection: RoadConnectionData {
                neighbor_id: successor.map(Road::id),
                layout: successor_layout,
            },
        }
    }

    pub fn adjust_roads(&mut self, roads: &mut [Road]) -> usize {
        self.road.adjust_roads(roads)
    }

    pub fn check(&self, roads: &[Road]) -> Vec<String> {
        self.road.check(roads)
    }

    pub fn priority(&self) -> Option<i32> {
        Some(1)
    }
}

#[derive(Debug, Clone)]
pub struct AdjustableRoadAdjuster {
    road: RoadAdjuster,
    predecessor_candidate_ids: Vec<i32>,
    successor_candidate_ids: Vec<i32>,
}

impl AdjustableRoadAdjuster {
    pub fn new(
        main: &Road,
        predecessor_candidates: &[Road],
        successor_candidates: &[Road],
    ) -> Self {
        let mut neighbor_ids: Vec<i32> = predecessor_candidates
            .iter()
            .chain(successor_candidates)
            .map(Road::id)
            .collect();
        neighbor_ids.sort_unstable();
        neighbor_ids.dedup();
        Self {
            road: RoadAdjuster {
                main_id: main.id(),
                neighbor_ids,
            },
            predecessor_candidate_ids: predecessor_candidates.iter().map(Road::id).collect(),
            successor_candidate_ids: successor_candidates.iter().map(Road::id).collect(),
        }
    }

    pub fn adjust_roads(&mut self, roads: &mut [Road]) -> usize {
        self.road.adjust_roads(roads)
    }

    pub fn check(&self, roads: &[Road]) -> Vec<String> {
        self.road.check(roads)
    }

    pub fn predecessor_candidate_ids(&self) -> &[i32] {
        &self.predecessor_candidate_ids
    }

    pub fn successor_candidate_ids(&self) -> &[i32] {
        &self.successor_candidate_ids
    }
}

#[derive(Debug, Clone)]
pub struct ElevationRoadAdjuster {
    main_id: i32,
    domain: String,
    neighbor_ids: Vec<i32>,
    warnings: Vec<String>,
}

impl ElevationRoadAdjuster {
    pub fn new(
        domain: impl Into<String>,
        main: &Road,
        neighbor_ids: Vec<i32>,
    ) -> Result<Self, crate::error::Error> {
        let domain = domain.into();
        validate_profile_domain(&domain)?;
        Ok(Self {
            main_id: main.id(),
            domain,
            neighbor_ids,
            warnings: Vec::new(),
        })
    }

    pub fn main_id(&self) -> i32 {
        self.main_id
    }

    pub fn domain(&self) -> &str {
        &self.domain
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    fn connections(&self, roads: &[Road], main_index: usize) -> Vec<RoadSideConnection> {
        road_side_connections(roads, main_index)
            .into_iter()
            .filter(|connection| {
                self.neighbor_ids.is_empty()
                    || self.neighbor_ids.contains(&connection.neighbor.id())
            })
            .collect()
    }

    pub fn adjust_roads(&mut self, roads: &mut [Road]) -> Result<usize, crate::error::Error> {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return Ok(0);
        };
        let connections = self.connections(roads, main_index);
        if profile_priority(&roads[main_index], &connections, &self.domain).is_none() {
            return Ok(0);
        }
        let mut main = roads[main_index].clone();
        let (adjusted, warnings) =
            adjust_profile_from_connections(&mut main, &connections, &self.domain)?;
        if adjusted {
            self.warnings.extend(warnings);
            roads[main_index] = main;
            Ok(1)
        } else {
            Ok(0)
        }
    }

    pub fn check(&self, roads: &[Road]) -> Result<Vec<String>, crate::error::Error> {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return Ok(Vec::new());
        };
        profile_warnings(
            &roads[main_index],
            &self.connections(roads, main_index),
            &self.domain,
            1e-6,
        )
    }

    pub fn priority(&self, roads: &[Road]) -> Option<i32> {
        let main_index = roads.iter().position(|road| road.id() == self.main_id)?;
        profile_priority(
            &roads[main_index],
            &self.connections(roads, main_index),
            &self.domain,
        )
    }
}

#[derive(Debug, Clone)]
pub struct RoadmarkRoadAdjuster {
    main_id: i32,
    neighbor_ids: Vec<i32>,
}

impl RoadmarkRoadAdjuster {
    pub fn new(main: &Road, neighbor_ids: Vec<i32>) -> Self {
        Self {
            main_id: main.id(),
            neighbor_ids,
        }
    }

    pub fn main_id(&self) -> i32 {
        self.main_id
    }

    pub fn neighbor_ids(&self) -> &[i32] {
        &self.neighbor_ids
    }

    pub fn adjust_lanes(lanes: &mut Lanes, road_length: f64, from_end: bool) {
        adjust_lanes_roadmarks(lanes, road_length, from_end, &[]);
    }

    fn connections(&self, roads: &[Road], main_index: usize) -> Vec<RoadSideConnection> {
        road_side_connections(roads, main_index)
            .into_iter()
            .filter(|connection| {
                self.neighbor_ids.is_empty()
                    || self.neighbor_ids.contains(&connection.neighbor.id())
            })
            .collect()
    }

    pub fn adjust_roads(&mut self, roads: &mut [Road]) -> usize {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return 0;
        };
        let connections = self.connections(roads, main_index);
        if !adjust_roadmarks_from_connections(&mut roads[main_index], &connections) {
            return 0;
        }
        1
    }

    pub fn check(&self, roads: &[Road]) -> Vec<String> {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return Vec::new();
        };
        roadmark_warnings(
            &roads[main_index],
            &self.connections(roads, main_index),
            1e-6,
        )
    }

    pub fn seed(&mut self, roads: &mut [Road]) -> usize {
        let Some(main_index) = roads.iter().position(|road| road.id() == self.main_id) else {
            return 0;
        };
        if roads[main_index].lanes().roadmarks_adjusted {
            return 0;
        }
        seed_roadmarks(&mut roads[main_index]);
        1
    }

    pub fn priority(&self, roads: &[Road]) -> Option<i32> {
        let main_index = roads.iter().position(|road| road.id() == self.main_id)?;
        roadmark_priority(&roads[main_index], &self.connections(roads, main_index))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum RoadmarkLaneSlot {
    Center,
    Left(usize),
    Right(usize),
}

#[derive(Debug, Clone, Copy)]
enum RoadmarkPosition {
    Lateral(f64),
    World(f64, f64),
}

impl RoadmarkPosition {
    fn meets(self, other: Self) -> bool {
        match (self, other) {
            (Self::Lateral(left), Self::Lateral(right)) => (left - right).abs() < 1e-3,
            (Self::World(left_x, left_y), Self::World(right_x, right_y)) => {
                ((left_x - right_x).powi(2) + (left_y - right_y).powi(2)).sqrt() < 1e-3
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
struct RoadmarkLinePattern {
    line_index: usize,
    length: f64,
    space: f64,
    toffset: f64,
    value: f64,
}

#[derive(Debug, Clone)]
struct RoadmarkBoundary {
    slot: RoadmarkLaneSlot,
    lane_id: i32,
    position: RoadmarkPosition,
    lines: Vec<RoadmarkLinePattern>,
}

#[derive(Debug, Clone, Copy)]
struct ContinuedRoadmarkLine {
    slot: RoadmarkLaneSlot,
    line_index: usize,
    value: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct RoadSideConnection {
    pub(crate) neighbor_index: usize,
    pub(crate) neighbor: Road,
    pub(crate) main_from_end: bool,
    pub(crate) neighbor_from_end: bool,
}

fn link_to_road(link: Option<&super::links::Link>, road_id: i32) -> bool {
    link.is_some_and(|link| {
        link.element_type() == Some(ElementType::Road) && link.element_id() == road_id.to_string()
    })
}

fn junction_link(link: Option<&super::links::Link>, junction_id: &str) -> bool {
    link.is_some_and(|link| {
        link.element_type() == Some(ElementType::Junction) && link.element_id() == junction_id
    })
}

pub(crate) fn road_side_connections(roads: &[Road], main_index: usize) -> Vec<RoadSideConnection> {
    let Some(road) = roads.get(main_index) else {
        return Vec::new();
    };
    let mut connections = Vec::new();
    for (main_from_end, link) in [(false, road.predecessor()), (true, road.successor())] {
        let Some(link) = link else {
            continue;
        };
        match link.element_type() {
            Some(ElementType::Road) => {
                let Ok(neighbor_id) = link.element_id().parse::<i32>() else {
                    continue;
                };
                if let Some(neighbor_index) = roads
                    .iter()
                    .position(|candidate| candidate.id() == neighbor_id)
                {
                    connections.push(RoadSideConnection {
                        neighbor_index,
                        neighbor: roads[neighbor_index].clone(),
                        main_from_end,
                        neighbor_from_end: link.contact_point() == Some(ContactPoint::End),
                    });
                }
            }
            Some(ElementType::Junction) => {
                let junction_id = link.element_id();
                let direct = if main_from_end {
                    road.succ_direct_junctions()
                } else {
                    road.pred_direct_junctions()
                };
                for (neighbor_index, neighbor) in roads.iter().enumerate() {
                    if direct.contains_key(&neighbor.id()) {
                        let neighbor_from_end =
                            if neighbor.succ_direct_junctions().contains_key(&road.id()) {
                                true
                            } else if neighbor.pred_direct_junctions().contains_key(&road.id()) {
                                false
                            } else {
                                junction_link(neighbor.successor(), junction_id)
                            };
                        connections.push(RoadSideConnection {
                            neighbor_index,
                            neighbor: neighbor.clone(),
                            main_from_end,
                            neighbor_from_end,
                        });
                    }
                }
                for (neighbor_index, neighbor) in roads.iter().enumerate() {
                    if neighbor.id() == road.id() || neighbor.road_type().to_string() != junction_id
                    {
                        continue;
                    }
                    let neighbor_from_end = if link_to_road(neighbor.predecessor(), road.id()) {
                        Some(false)
                    } else if link_to_road(neighbor.successor(), road.id()) {
                        Some(true)
                    } else {
                        None
                    };
                    if let Some(neighbor_from_end) = neighbor_from_end {
                        connections.push(RoadSideConnection {
                            neighbor_index,
                            neighbor: neighbor.clone(),
                            main_from_end,
                            neighbor_from_end,
                        });
                    }
                }
            }
            None => {}
        }
    }
    connections.retain(|connection| connection.neighbor_index != main_index);
    let mut seen = Vec::new();
    connections.retain(|connection| {
        let key = (connection.neighbor_index, connection.neighbor_from_end);
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    connections
}

fn roadmark_section_index(road: &Road, at_end: bool) -> Option<usize> {
    let sections = road.lanes().lane_sections();
    if at_end {
        sections.len().checked_sub(1)
    } else {
        (!sections.is_empty()).then_some(0)
    }
}

fn roadmark_line_patterns(lane: &Lane, from_end: bool) -> Vec<RoadmarkLinePattern> {
    let roadmarks = lane.roadmarks();
    if roadmarks.len() != 1 || !roadmarks[0].is_broken_type() {
        return Vec::new();
    }
    roadmarks[0]
        .lines()
        .iter()
        .enumerate()
        .filter(|(_, line)| line.length() > 0.0 && line.space() > 0.0)
        .map(|(line_index, line)| RoadmarkLinePattern {
            line_index,
            length: line.length(),
            space: line.space(),
            toffset: line.toffset(),
            value: if from_end {
                line.remainder()
            } else {
                line.soffset()
            },
        })
        .collect()
}

fn section_boundaries(
    lanes: &Lanes,
    section_index: usize,
    s: f64,
    from_end: bool,
) -> Vec<RoadmarkBoundary> {
    let Some(section) = lanes.lane_sections().get(section_index) else {
        return Vec::new();
    };
    let center = lanes.eval_laneoffset_at_s(s);
    let local_s = s - section.s();
    let mut boundaries = vec![RoadmarkBoundary {
        slot: RoadmarkLaneSlot::Center,
        lane_id: 0,
        position: RoadmarkPosition::Lateral(center),
        lines: roadmark_line_patterns(section.center_lane(), from_end),
    }];
    for (left, lanes_on_side, sign) in [
        (true, section.left_lanes(), 1.0),
        (false, section.right_lanes(), -1.0),
    ] {
        let mut ordered: Vec<_> = lanes_on_side.iter().enumerate().collect();
        ordered.sort_by_key(|(_, lane)| lane.lane_id().map(i32::unsigned_abs).unwrap_or(u32::MAX));
        let mut t = center;
        for (index, lane) in ordered {
            t += sign * lane.get_width(local_s);
            boundaries.push(RoadmarkBoundary {
                slot: if left {
                    RoadmarkLaneSlot::Left(index)
                } else {
                    RoadmarkLaneSlot::Right(index)
                },
                lane_id: lane.lane_id().unwrap_or(0),
                position: RoadmarkPosition::Lateral(t),
                lines: roadmark_line_patterns(lane, from_end),
            });
        }
    }
    boundaries
}

fn road_end_boundaries(road: &Road, at_end: bool) -> Vec<RoadmarkBoundary> {
    let Some(section_index) = roadmark_section_index(road, at_end) else {
        return Vec::new();
    };
    let s = if at_end {
        road.planview().get_total_length()
    } else {
        0.0
    };
    let pose = Pose::of(road, at_end);
    section_boundaries(road.lanes(), section_index, s, at_end)
        .into_iter()
        .map(|mut boundary| {
            if let RoadmarkPosition::Lateral(t) = boundary.position {
                let shifted = pose.shifted(t);
                boundary.position = RoadmarkPosition::World(shifted.x, shifted.y);
            }
            boundary
        })
        .collect()
}

fn lane_slot_line(
    section: &LaneSection,
    slot: RoadmarkLaneSlot,
    line_index: usize,
) -> Option<&RoadLine> {
    let lane = match slot {
        RoadmarkLaneSlot::Center => section.center_lane(),
        RoadmarkLaneSlot::Left(index) => section.left_lanes().get(index)?,
        RoadmarkLaneSlot::Right(index) => section.right_lanes().get(index)?,
    };
    lane.roadmarks()
        .first()
        .and_then(|roadmark| roadmark.lines().get(line_index))
}

fn lane_slot_mut(lane_section: &mut LaneSection, slot: RoadmarkLaneSlot) -> Option<&mut Lane> {
    match slot {
        RoadmarkLaneSlot::Center => Some(lane_section.center_lane_mut()),
        RoadmarkLaneSlot::Left(index) => lane_section.left_lanes_mut().get_mut(index),
        RoadmarkLaneSlot::Right(index) => lane_section.right_lanes_mut().get_mut(index),
    }
}

fn continued_lines(
    target: &[RoadmarkBoundary],
    target_from_end: bool,
    source: &[RoadmarkBoundary],
    source_from_end: bool,
    preferred: &HashMap<i32, i32>,
) -> Vec<ContinuedRoadmarkLine> {
    let flipped = target_from_end == source_from_end;
    let mut found = Vec::new();
    for boundary in target {
        if boundary.lines.is_empty() {
            continue;
        }
        let preferred_lane = preferred
            .get(&boundary.lane_id)
            .copied()
            .unwrap_or(boundary.lane_id);
        let mut candidates: Vec<_> = source
            .iter()
            .filter(|other| boundary.position.meets(other.position))
            .collect();
        candidates.sort_by_key(|other| other.lane_id != preferred_lane);
        for line in &boundary.lines {
            let mut matched = None;
            for candidate in &candidates {
                if let Some(other) = candidate.lines.iter().find(|other| {
                    let toffset = if flipped {
                        -other.toffset
                    } else {
                        other.toffset
                    };
                    (toffset - line.toffset).abs() < 1e-3
                        && (other.length - line.length).abs() < 1e-9
                        && (other.space - line.space).abs() < 1e-9
                }) {
                    matched = Some(other.value);
                    break;
                }
            }
            if let Some(value) = matched {
                found.push(ContinuedRoadmarkLine {
                    slot: boundary.slot,
                    line_index: line.line_index,
                    value,
                });
            }
        }
    }
    found
}

fn between_lane_sections(
    lanes: &Lanes,
    target_index: usize,
    source_index: usize,
    s: f64,
) -> Vec<ContinuedRoadmarkLine> {
    let from_end = source_index > target_index;
    let target = section_boundaries(lanes, target_index, s, from_end);
    let source = section_boundaries(lanes, source_index, s, !from_end);
    let mut preferred = HashMap::new();
    if let Some(section) = lanes.lane_sections().get(target_index) {
        for lane in section
            .left_lanes()
            .iter()
            .chain(section.right_lanes().iter())
        {
            if let (Some(lane_id), Some(linked)) = (
                lane.lane_id(),
                lane.get_linked_lane_id(if from_end { "successor" } else { "predecessor" }),
            ) {
                preferred.insert(lane_id, linked);
            }
        }
    }
    continued_lines(&target, from_end, &source, !from_end, &preferred)
}

fn continued_offset(line: &RoadLine, value: f64) -> f64 {
    let period = line.space() + line.length();
    let mut offset = (line.space() - value).rem_euclid(period);
    if offset > line.space() + 1e-9 {
        offset -= period;
    }
    offset
}

fn pattern_shift(line: &RoadLine, own_value: f64, other_value: f64) -> f64 {
    let period = line.space() + line.length();
    let difference = (own_value + other_value - line.space()).rem_euclid(period);
    difference.min(period - difference)
}

fn add_partial_roadmark_lines(lane: &mut Lane) {
    let Some(roadmark) = lane.roadmarks_mut().first_mut() else {
        return;
    };
    let mut explicit = Vec::new();
    for line in roadmark.lines_mut() {
        if line.soffset() < 0.0 {
            explicit.push(ExplicitRoadLine::new(
                line.width(),
                line.length() + line.soffset(),
                line.toffset(),
                0.0,
                line.rule(),
            ));
            line.shift_soffset();
        } else if line.soffset() > line.space() {
            explicit.push(ExplicitRoadLine::new(
                line.width(),
                line.soffset() - line.space(),
                line.toffset(),
                0.0,
                line.rule(),
            ));
        }
    }
    for line in explicit {
        roadmark.add_explicit_road_line(line);
    }
}

fn adjust_roadmark_lane(
    lane: &mut Lane,
    slot: RoadmarkLaneSlot,
    section_length: f64,
    from_end: bool,
    values: &HashMap<(RoadmarkLaneSlot, usize), f64>,
) {
    let roadmarks = lane.roadmarks();
    if roadmarks.len() != 1 || !roadmarks[0].is_broken_type() {
        return;
    }
    let broken: Vec<_> = roadmarks[0]
        .lines()
        .iter()
        .enumerate()
        .filter(|(_, line)| line.length() > 0.0 && line.space() > 0.0)
        .map(|(index, _)| index)
        .collect();
    if broken.is_empty() {
        return;
    }
    for line_index in broken {
        let line = &mut lane.roadmarks_mut()[0].lines_mut()[line_index];
        let offset = values
            .get(&(slot, line_index))
            .map(|value| continued_offset(line, *value))
            .unwrap_or(0.0);
        if from_end {
            // INFALLIBLE: exactly one adjustment argument is supplied.
            line.adjust_soffset(section_length, Some(offset), None)
                .expect("single roadmark adjustment mode is valid");
        } else {
            // INFALLIBLE: exactly one adjustment argument is supplied.
            line.adjust_remainder(section_length, Some(offset), None)
                .expect("single roadmark adjustment mode is valid");
        }
    }
    add_partial_roadmark_lines(lane);
}

fn adjust_lanes_roadmarks(
    lanes: &mut Lanes,
    road_length: f64,
    from_end: bool,
    continued: &[ContinuedRoadmarkLine],
) {
    lanes.roadmarks_adjusted = true;
    let mut indices: Vec<usize> = (0..lanes.lane_sections().len()).collect();
    if from_end {
        indices.reverse();
    }
    let mut previous = None;
    let mut continued = continued.to_vec();
    for index in indices {
        let section_start = lanes.lane_sections()[index].s();
        let section_end = lanes
            .lane_sections()
            .get(index + 1)
            .map(LaneSection::s)
            .unwrap_or(road_length);
        let section_length = (section_end - section_start).max(0.0);
        if let Some(previous_index) = previous {
            let s = section_start + if from_end { section_length } else { 0.0 };
            continued = between_lane_sections(lanes, index, previous_index, s);
        }
        let mut values = HashMap::new();
        for line in continued.iter().rev() {
            values.insert((line.slot, line.line_index), line.value);
        }
        let section = &mut lanes.lane_sections_mut()[index];
        let slots: Vec<_> = std::iter::once(RoadmarkLaneSlot::Center)
            .chain((0..section.left_lanes().len()).map(RoadmarkLaneSlot::Left))
            .chain((0..section.right_lanes().len()).map(RoadmarkLaneSlot::Right))
            .collect();
        for slot in slots {
            if let Some(lane) = lane_slot_mut(section, slot) {
                adjust_roadmark_lane(lane, slot, section_length, from_end, &values);
            }
        }
        previous = Some(index);
    }
}

fn adjusted_roadmark_connections(connections: &[RoadSideConnection]) -> Vec<&RoadSideConnection> {
    connections
        .iter()
        .filter(|connection| connection.neighbor.lanes().roadmarks_adjusted)
        .collect()
}

pub(crate) fn roadmark_priority(main: &Road, connections: &[RoadSideConnection]) -> Option<i32> {
    if main.lanes().roadmarks_adjusted {
        return None;
    }
    let adjusted = adjusted_roadmark_connections(connections);
    if adjusted.is_empty() {
        return None;
    }
    if main.road_type() != -1 {
        return Some(2);
    }
    if adjusted
        .iter()
        .any(|connection| connection.neighbor.road_type() == -1)
    {
        Some(1)
    } else {
        Some(3)
    }
}

fn roadmarks_from_connection(
    main: &Road,
    connection: &RoadSideConnection,
) -> Vec<ContinuedRoadmarkLine> {
    let target = road_end_boundaries(main, connection.main_from_end);
    let source = road_end_boundaries(&connection.neighbor, connection.neighbor_from_end);
    continued_lines(
        &target,
        connection.main_from_end,
        &source,
        connection.neighbor_from_end,
        &HashMap::new(),
    )
}

pub(crate) fn adjust_roadmarks_from_connections(
    main: &mut Road,
    connections: &[RoadSideConnection],
) -> bool {
    if main.lanes().roadmarks_adjusted {
        return false;
    }
    let adjusted = adjusted_roadmark_connections(connections);
    if adjusted.is_empty() {
        return false;
    }
    let at_end = adjusted
        .iter()
        .find(|connection| connection.neighbor.road_type() == -1)
        .unwrap_or(&adjusted[0])
        .main_from_end;
    let mut at_that_end: Vec<_> = adjusted
        .into_iter()
        .filter(|connection| connection.main_from_end == at_end)
        .collect();
    at_that_end.sort_by_key(|connection| connection.neighbor.road_type() != -1);
    let mut continued = Vec::new();
    for connection in at_that_end {
        continued.extend(roadmarks_from_connection(main, connection));
    }
    let length = main.planview().get_total_length();
    adjust_lanes_roadmarks(main.lanes_mut(), length, at_end, &continued);
    true
}

pub(crate) fn seed_roadmarks(main: &mut Road) {
    if main.lanes().roadmarks_adjusted {
        return;
    }
    let length = main.planview().get_total_length();
    adjust_lanes_roadmarks(main.lanes_mut(), length, false, &[]);
}

pub(crate) fn significant_string(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let exponent = value.abs().log10().floor() as i32;
    if exponent < -4 || exponent >= precision as i32 {
        let rendered = format!("{value:.precision$e}", precision = precision - 1);
        let (mantissa, exponent) = rendered.split_once('e').unwrap_or((rendered.as_str(), "0"));
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        let exponent: i32 = exponent.parse().unwrap_or(0);
        format!("{mantissa}e{exponent:+03}")
    } else {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        let rendered = format!("{value:.decimals$}");
        rendered
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub(crate) fn roadmark_warnings(
    main: &Road,
    connections: &[RoadSideConnection],
    tolerance: f64,
) -> Vec<String> {
    if !main.lanes().roadmarks_adjusted {
        return Vec::new();
    }
    let mut problems = Vec::new();
    for connection in adjusted_roadmark_connections(connections) {
        let continued = roadmarks_from_connection(main, connection);
        let section_index = roadmark_section_index(main, connection.main_from_end);
        let Some(section) = section_index.and_then(|index| main.lanes().lane_sections().get(index))
        else {
            continue;
        };
        let mut worst: f64 = 0.0;
        for line in continued {
            let Some(own) = lane_slot_line(section, line.slot, line.line_index) else {
                continue;
            };
            let own_value = if connection.main_from_end {
                own.remainder()
            } else {
                own.soffset()
            };
            worst = worst.max(pattern_shift(own, own_value, line.value));
        }
        if worst > tolerance {
            problems.push(format!(
                "The broken roadmarks of road {} do not continue those of road {} at its {} \
                 (shifted up to {} m): the roads form a loop, and roadmarks can only be \
                 continued from one end of a road.",
                main.id(),
                connection.neighbor.id(),
                if connection.main_from_end {
                    "end"
                } else {
                    "start"
                },
                significant_string(worst, 3)
            ));
        }
    }
    problems
}

fn validate_profile_domain(domain: &str) -> Result<(), crate::error::Error> {
    if matches!(domain, "superelevation" | "elevation") {
        Ok(())
    } else {
        Err(crate::error::Error::validation(format!(
            "domain must be one of ('superelevation', 'elevation'), not {domain}."
        )))
    }
}

fn profile_adjusted(road: &Road, domain: &str) -> bool {
    road.is_adjusted(domain).unwrap_or(false)
}

fn placed_profile_connection<'a>(
    connections: &'a [RoadSideConnection],
    at_end: bool,
    domain: &str,
) -> Option<&'a RoadSideConnection> {
    connections.iter().find(|connection| {
        connection.main_from_end == at_end && profile_adjusted(&connection.neighbor, domain)
    })
}

pub(crate) fn profile_priority(
    main: &Road,
    connections: &[RoadSideConnection],
    domain: &str,
) -> Option<i32> {
    if profile_adjusted(main, domain) {
        return None;
    }
    let predecessor = placed_profile_connection(connections, false, domain);
    let successor = placed_profile_connection(connections, true, domain);
    if predecessor.is_none() && successor.is_none() {
        return None;
    }
    let both = predecessor.is_some() && successor.is_some();
    if main.road_type() == -1 {
        Some(if both { 1 } else { 2 })
    } else {
        Some(if both { 3 } else { 4 })
    }
}

fn profile_from_connection(
    main: &Road,
    connection: &RoadSideConnection,
    domain: &str,
) -> Result<Profile, crate::error::Error> {
    let source = &connection.neighbor;
    let s = if connection.neighbor_from_end {
        source.planview().get_total_length()
    } else {
        0.0
    };
    let sigma = if connection.main_from_end != connection.neighbor_from_end {
        1.0
    } else {
        -1.0
    };
    let sup = source.lateral_profile().eval_superelevation_at_s(s)?;
    let dsup = source
        .lateral_profile()
        .eval_superelevation_derivative_at_s(s)?;
    match domain {
        "superelevation" => Ok(Profile {
            value: sigma * sup,
            slope: dsup,
        }),
        "elevation" => {
            let main_pose = Pose::of(main, connection.main_from_end);
            let source_pose = Pose::of(source, connection.neighbor_from_end);
            let lateral = source_pose.lateral(main_pose);
            let elevation = source.elevation_profile().eval_at_s(s)?;
            let grade = source.elevation_profile().eval_derivative_at_s(s)?;
            Ok(Profile {
                value: elevation + lateral * sup.tan(),
                slope: sigma * (grade + lateral * dsup / sup.cos().powi(2)),
            })
        }
        _ => Err(crate::error::Error::validation(format!(
            "No profile for domain {domain}."
        ))),
    }
}

pub(crate) fn adjust_profile_from_connections(
    main: &mut Road,
    connections: &[RoadSideConnection],
    domain: &str,
) -> Result<(bool, Vec<String>), crate::error::Error> {
    validate_profile_domain(domain)?;
    if profile_priority(main, connections, domain).is_none() {
        return Ok((false, Vec::new()));
    }
    let predecessor = placed_profile_connection(connections, false, domain);
    let successor = placed_profile_connection(connections, true, domain);
    let length = main.planview().get_total_length();
    let mut warnings = Vec::new();
    let (a, b, c, d) = if let (Some(predecessor), Some(successor)) = (predecessor, successor) {
        let start = profile_from_connection(main, predecessor, domain)?;
        let end = profile_from_connection(main, successor, domain)?;
        let c = 3.0 * (end.value - start.value) / length.powi(2)
            - (2.0 * start.slope + end.slope) / length;
        let d = 2.0 * (start.value - end.value) / length.powi(3)
            + (start.slope + end.slope) / length.powi(2);
        (start.value, start.slope, c, d)
    } else {
        if main.road_type() != -1 {
            warnings.push(format!(
                "The {domain} of connecting road {} is only based on one of its neighbors; \
                 consider setting the elevation of the junction roads.",
                main.id()
            ));
        }
        if let Some(successor) = successor {
            let profile = profile_from_connection(main, successor, domain)?;
            if domain == "superelevation" {
                (profile.value, 0.0, 0.0, 0.0)
            } else {
                (
                    profile.value - profile.slope * length,
                    profile.slope,
                    0.0,
                    0.0,
                )
            }
        } else if let Some(predecessor) = predecessor {
            let profile = profile_from_connection(main, predecessor, domain)?;
            if domain == "superelevation" {
                (profile.value, 0.0, 0.0, 0.0)
            } else {
                (profile.value, profile.slope, 0.0, 0.0)
            }
        } else {
            return Ok((false, Vec::new()));
        }
    };
    if domain == "superelevation" {
        main.add_superelevation(0.0, a, b, c, d)?;
    } else {
        main.add_elevation(0.0, a, b, c, d);
    }
    Ok((true, warnings))
}

fn own_profile(main: &Road, at_end: bool, domain: &str) -> Result<Profile, crate::error::Error> {
    let s = if at_end {
        main.planview().get_total_length()
    } else {
        0.0
    };
    if domain == "superelevation" {
        Ok(Profile {
            value: main.lateral_profile().eval_superelevation_at_s(s)?,
            slope: main
                .lateral_profile()
                .eval_superelevation_derivative_at_s(s)?,
        })
    } else {
        Ok(Profile {
            value: main.elevation_profile().eval_at_s(s)?,
            slope: main.elevation_profile().eval_derivative_at_s(s)?,
        })
    }
}

pub(crate) fn profile_warnings(
    main: &Road,
    connections: &[RoadSideConnection],
    domain: &str,
    tolerance: f64,
) -> Result<Vec<String>, crate::error::Error> {
    validate_profile_domain(domain)?;
    if !profile_adjusted(main, domain) {
        return Ok(Vec::new());
    }
    let mut problems = Vec::new();
    for at_end in [false, true] {
        let own = own_profile(main, at_end, domain)?;
        for connection in connections
            .iter()
            .filter(|connection| connection.main_from_end == at_end)
        {
            if !profile_adjusted(&connection.neighbor, domain) {
                continue;
            }
            let other = profile_from_connection(main, connection, domain)?;
            let mut differences = vec![("value", own.value - other.value)];
            if domain == "elevation" {
                differences.push(("slope", own.slope - other.slope));
            }
            for (name, difference) in differences {
                if difference.abs() > tolerance {
                    problems.push(format!(
                        "The {domain} of road {} does not match road {} at its {} \
                         ({name} differs by {}).",
                        main.id(),
                        connection.neighbor.id(),
                        if at_end { "end" } else { "start" },
                        significant_string(difference, 4)
                    ));
                }
            }
        }
    }
    Ok(problems)
}

pub(crate) fn has_lateral_profile_offset(roads: &[Road]) -> bool {
    for index in 0..roads.len() {
        for connection in road_side_connections(roads, index) {
            let main_pose = Pose::of(&roads[index], connection.main_from_end);
            let neighbor_pose = Pose::of(&connection.neighbor, connection.neighbor_from_end);
            if neighbor_pose.lateral(main_pose).abs() > 1e-6 {
                return true;
            }
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct BaseAdjusterFactory {
    main_id: Option<i32>,
    predecessor_id: Option<i32>,
    successor_id: Option<i32>,
    direct_predecessor_ids: Vec<i32>,
    direct_successor_ids: Vec<i32>,
}

impl BaseAdjusterFactory {
    pub fn new(main: &Road, predecessor: Option<&Road>, successor: Option<&Road>) -> Self {
        Self {
            main_id: Some(main.id()),
            predecessor_id: predecessor.map(Road::id),
            successor_id: successor.map(Road::id),
            direct_predecessor_ids: Vec::new(),
            direct_successor_ids: Vec::new(),
        }
    }

    pub fn from_ids(
        main_id: i32,
        predecessor_id: Option<i32>,
        successor_id: Option<i32>,
        direct_predecessor_ids: Vec<i32>,
        direct_successor_ids: Vec<i32>,
    ) -> Self {
        Self {
            main_id: Some(main_id),
            predecessor_id,
            successor_id,
            direct_predecessor_ids,
            direct_successor_ids,
        }
    }

    pub fn main_id(&self) -> Option<i32> {
        self.main_id
    }

    fn neighbor_ids(&self) -> Vec<i32> {
        let mut ids = Vec::new();
        ids.extend(self.predecessor_id);
        ids.extend(self.successor_id);
        ids.extend(self.direct_predecessor_ids.iter().copied());
        ids.extend(self.direct_successor_ids.iter().copied());
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn create_road_adjusters(&self) -> Vec<RoadAdjuster> {
        self.main_id
            .map(|main_id| RoadAdjuster {
                main_id,
                neighbor_ids: self.neighbor_ids(),
            })
            .into_iter()
            .collect()
    }

    pub fn create_elevation_adjusters(&self) -> Vec<ElevationRoadAdjuster> {
        self.main_id
            .map(|main_id| ElevationRoadAdjuster {
                main_id,
                domain: "elevation".to_owned(),
                neighbor_ids: self.neighbor_ids(),
                warnings: Vec::new(),
            })
            .into_iter()
            .collect()
    }

    pub fn create_superelevation_adjusters(&self) -> Vec<ElevationRoadAdjuster> {
        self.main_id
            .map(|main_id| ElevationRoadAdjuster {
                main_id,
                domain: "superelevation".to_owned(),
                neighbor_ids: self.neighbor_ids(),
                warnings: Vec::new(),
            })
            .into_iter()
            .collect()
    }

    pub fn create_roadmark_adjusters(&self) -> Vec<RoadmarkRoadAdjuster> {
        self.main_id
            .map(|main_id| RoadmarkRoadAdjuster {
                main_id,
                neighbor_ids: self.neighbor_ids(),
            })
            .into_iter()
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct RoadBuilder {
    factories: Vec<BaseAdjusterFactory>,
    roads: Vec<Road>,
}

impl RoadBuilder {
    pub fn new(roads: &[Road]) -> Self {
        let factories = roads
            .iter()
            .enumerate()
            .map(|(index, road)| {
                let predecessor = road
                    .predecessor()
                    .filter(|link| link.element_type() == Some(ElementType::Road))
                    .and_then(|link| link.element_id().parse::<i32>().ok())
                    .and_then(|id| roads.iter().find(|candidate| candidate.id() == id));
                let successor = road
                    .successor()
                    .filter(|link| link.element_type() == Some(ElementType::Road))
                    .and_then(|link| link.element_id().parse::<i32>().ok())
                    .and_then(|id| roads.iter().find(|candidate| candidate.id() == id));
                let connections = road_side_connections(roads, index);
                let mut direct_predecessor_ids: Vec<i32> = connections
                    .iter()
                    .filter(|connection| {
                        !connection.main_from_end
                            && predecessor
                                .is_none_or(|linked| linked.id() != connection.neighbor.id())
                    })
                    .map(|connection| connection.neighbor.id())
                    .collect();
                let mut direct_successor_ids: Vec<i32> = connections
                    .iter()
                    .filter(|connection| {
                        connection.main_from_end
                            && successor
                                .is_none_or(|linked| linked.id() != connection.neighbor.id())
                    })
                    .map(|connection| connection.neighbor.id())
                    .collect();
                direct_predecessor_ids.sort_unstable();
                direct_predecessor_ids.dedup();
                direct_successor_ids.sort_unstable();
                direct_successor_ids.dedup();
                BaseAdjusterFactory::from_ids(
                    road.id(),
                    predecessor.map(Road::id),
                    successor.map(Road::id),
                    direct_predecessor_ids,
                    direct_successor_ids,
                )
            })
            .collect();
        Self {
            factories,
            roads: roads.to_vec(),
        }
    }

    pub fn create_factories(&self) -> Vec<BaseAdjusterFactory> {
        self.factories.clone()
    }

    pub fn roads(&self) -> &[Road] {
        &self.roads
    }

    pub fn roads_mut(&mut self) -> &mut Vec<Road> {
        &mut self.roads
    }
}

pub fn adjust_by_priority(roads: &mut [Road], adjusters: &mut [RoadAdjuster]) -> usize {
    adjusters
        .iter_mut()
        .map(|adjuster| adjuster.adjust_roads(roads))
        .sum()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustableLinkData {
    pub main_road_id: i32,
    pub neighbor_road_id: i32,
    pub layout: ConnectionLayout,
}

impl AdjustableLinkData {
    pub fn new(main_road: &Road, neighbor_road: &Road, layout: ConnectionLayout) -> Self {
        Self {
            main_road_id: main_road.id(),
            neighbor_road_id: neighbor_road.id(),
            layout,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustableJunctionData {
    pub main_road_id: i32,
    pub neighbor_road_id: i32,
    pub at_end: bool,
    pub layer: Option<LaneLayer>,
}

impl AdjustableJunctionData {
    pub fn new(main_road: &Road, neighbor_road: &Road, at_end: bool) -> Self {
        Self {
            main_road_id: main_road.id(),
            neighbor_road_id: neighbor_road.id(),
            at_end,
            layer: None,
        }
    }
}
