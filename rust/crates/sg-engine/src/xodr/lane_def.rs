use crate::error::Error;

use super::enumerations::RoadMarkType;
use super::lane::{Lane, LaneSection, Lanes, RoadLine, RoadMark};
use super::utils::coeffs_for_poly3;

type LaneLinkPair = (i32, i32);
type SectionLinks = (Vec<LaneLinkPair>, Vec<LaneLinkPair>);

pub fn std_roadmark_solid() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::Solid);
    mark.set_width(Some(0.2));
    mark
}

pub fn std_roadmark_broken() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::Broken);
    mark.set_width(Some(0.2));
    mark.add_specific_road_line(RoadLine::new(0.15, 3.0, 9.0, 0.0, 0.0, None, None));
    mark
}

pub fn std_roadmark_broken_long_line() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::Broken);
    mark.set_width(Some(0.2));
    mark.add_specific_road_line(RoadLine::new(0.15, 9.0, 3.0, 0.0, 0.0, None, None));
    mark
}

pub fn std_roadmark_broken_tight() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::Broken);
    mark.set_width(Some(0.2));
    mark.add_specific_road_line(RoadLine::new(0.15, 3.0, 3.0, 0.0, 0.0, None, None));
    mark
}

pub fn std_roadmark_broken_broken() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::BrokenBroken);
    mark.add_specific_road_line(RoadLine::new(0.2, 3.0, 3.0, 0.2, 0.0, None, None));
    mark.add_specific_road_line(RoadLine::new(0.2, 3.0, 3.0, -0.2, 0.0, None, None));
    mark
}

pub fn std_roadmark_solid_solid() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::SolidSolid);
    mark.add_specific_road_line(RoadLine::new(0.2, 0.0, 0.0, 0.2, 0.0, None, None));
    mark.add_specific_road_line(RoadLine::new(0.2, 0.0, 0.0, -0.2, 0.0, None, None));
    mark
}

pub fn std_roadmark_solid_broken() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::SolidBroken);
    mark.add_specific_road_line(RoadLine::new(0.2, 0.0, 0.0, 0.2, 0.0, None, None));
    mark.add_specific_road_line(RoadLine::new(0.2, 3.0, 3.0, -0.2, 0.0, None, None));
    mark
}

pub fn std_roadmark_broken_solid() -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::BrokenSolid);
    mark.add_specific_road_line(RoadLine::new(0.2, 3.0, 3.0, 0.2, 0.0, None, None));
    mark.add_specific_road_line(RoadLine::new(0.2, 0.0, 0.0, -0.2, 0.0, None, None));
    mark
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneDef {
    s_start: f64,
    s_end: f64,
    n_lanes_start: i32,
    n_lanes_end: i32,
    sub_lane: Option<i32>,
    lane_start_widths: Vec<f64>,
    lane_end_widths: Vec<f64>,
}

impl LaneDef {
    pub fn new(
        s_start: f64,
        s_end: f64,
        n_lanes_start: i32,
        n_lanes_end: i32,
        sub_lane: Option<i32>,
        lane_start_widths: Vec<f64>,
        lane_end_widths: Vec<f64>,
    ) -> Self {
        let lane_end_widths = if lane_end_widths.is_empty() {
            lane_start_widths.clone()
        } else {
            lane_end_widths
        };
        Self {
            s_start,
            s_end,
            n_lanes_start,
            n_lanes_end,
            sub_lane,
            lane_start_widths,
            lane_end_widths,
        }
    }

    pub fn s_start(&self) -> f64 {
        self.s_start
    }

    pub fn s_end(&self) -> f64 {
        self.s_end
    }

    pub fn n_lanes_start(&self) -> i32 {
        self.n_lanes_start
    }

    pub fn n_lanes_end(&self) -> i32 {
        self.n_lanes_end
    }

    pub fn sub_lane(&self) -> Option<i32> {
        self.sub_lane
    }

    pub fn lane_start_widths(&self) -> &[f64] {
        &self.lane_start_widths
    }

    pub fn lane_end_widths(&self) -> &[f64] {
        &self.lane_end_widths
    }

    fn filled(mut self, default_width: f64) -> Self {
        if self.lane_start_widths.is_empty() {
            self.lane_start_widths = vec![default_width; self.n_lanes_start.max(0) as usize];
        }
        if self.lane_end_widths.is_empty() {
            self.lane_end_widths = vec![default_width; self.n_lanes_end.max(0) as usize];
        }
        self
    }

    fn adjust_lane_widths(&mut self) {
        if let Some(sub_lane) = self.sub_lane
            && sub_lane != 0
        {
            if !self.lane_end_widths.is_empty()
                && self.lane_end_widths.len() < self.n_lanes_start.max(0) as usize
            {
                self.lane_end_widths
                    .insert(sub_lane.unsigned_abs() as usize - 1, 0.0);
            } else if !self.lane_start_widths.is_empty()
                && self.lane_start_widths.len() < self.n_lanes_end.max(0) as usize
            {
                self.lane_start_widths
                    .insert(sub_lane.unsigned_abs() as usize - 1, 0.0);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaneSide {
    Absent,
    Constant(i32),
    Definitions(Vec<LaneDef>),
}

impl From<i32> for LaneSide {
    fn from(value: i32) -> Self {
        Self::Constant(value)
    }
}

impl From<Vec<LaneDef>> for LaneSide {
    fn from(value: Vec<LaneDef>) -> Self {
        Self::Definitions(value)
    }
}

impl From<LaneDef> for LaneSide {
    fn from(value: LaneDef) -> Self {
        Self::Definitions(vec![value])
    }
}

pub fn create_lane_lists(
    right: impl Into<LaneSide>,
    left: impl Into<LaneSide>,
    total_length: f64,
    default_lane_width: f64,
) -> (Vec<LaneDef>, Vec<LaneDef>) {
    let right = right.into();
    let left = left.into();
    let (right_constant, mut right_definitions) = match right {
        LaneSide::Absent => (Some(0), Vec::new()),
        LaneSide::Constant(count) => (Some(count), Vec::new()),
        LaneSide::Definitions(definitions) => (None, definitions),
    };
    let (left_constant, mut left_definitions) = match left {
        LaneSide::Absent => (Some(0), Vec::new()),
        LaneSide::Constant(count) => (Some(count), Vec::new()),
        LaneSide::Definitions(definitions) => (None, definitions),
    };
    let mut output_right = Vec::new();
    let mut output_left = Vec::new();
    let mut present = 0.0;
    let mut right_index = 0usize;
    let mut left_index = 0usize;
    while present < total_length {
        let right_event = right_definitions
            .get(right_index)
            .filter(|definition| (definition.s_start - present).abs() < 1e-9)
            .cloned()
            .map(|definition| definition.filled(default_lane_width));
        let left_event = left_definitions
            .get(left_index)
            .filter(|definition| (definition.s_start - present).abs() < 1e-9)
            .cloned()
            .map(|definition| definition.filled(default_lane_width));
        let carry =
            |constant: Option<i32>, definitions: &[LaneDef], index: usize| -> (i32, Vec<f64>) {
                if let Some(count) = constant {
                    return (count, vec![default_lane_width; count.max(0) as usize]);
                }
                if let Some(definition) = definitions.get(index) {
                    let count = definition.n_lanes_start;
                    let widths = if definition.lane_start_widths.is_empty() {
                        vec![default_lane_width; count.max(0) as usize]
                    } else {
                        definition.lane_start_widths.clone()
                    };
                    return (count, widths);
                }
                if let Some(definition) = definitions.last() {
                    let count = definition.n_lanes_end;
                    let widths = if definition.lane_end_widths.is_empty() {
                        vec![default_lane_width; count.max(0) as usize]
                    } else {
                        definition.lane_end_widths.clone()
                    };
                    return (count, widths);
                }
                (0, Vec::new())
            };
        if let (Some(right), Some(left)) = (right_event.as_ref(), left_event.as_ref()) {
            let end = left.s_end;
            output_right.push(right.clone());
            output_left.push(left.clone());
            right_definitions[right_index] = right.clone();
            left_definitions[left_index] = left.clone();
            present = end;
            right_index += 1;
            left_index += 1;
            continue;
        }
        if let Some(right) = right_event {
            let end = right.s_end;
            let (count, widths) = carry(left_constant, &left_definitions, left_index);
            output_right.push(right.clone());
            right_definitions[right_index] = right;
            output_left.push(LaneDef::new(
                present,
                end,
                count,
                count,
                None,
                widths.clone(),
                widths,
            ));
            present = end;
            right_index += 1;
            continue;
        }
        if let Some(left) = left_event {
            let end = left.s_end;
            let (count, widths) = carry(right_constant, &right_definitions, right_index);
            output_left.push(left.clone());
            left_definitions[left_index] = left;
            output_right.push(LaneDef::new(
                present,
                end,
                count,
                count,
                None,
                widths.clone(),
                widths,
            ));
            present = end;
            left_index += 1;
            continue;
        }
        let (right_count, right_widths) = carry(right_constant, &right_definitions, right_index);
        let (left_count, left_widths) = carry(left_constant, &left_definitions, left_index);
        let next_right = right_definitions
            .get(right_index)
            .map(LaneDef::s_start)
            .unwrap_or(total_length);
        let next_left = left_definitions
            .get(left_index)
            .map(LaneDef::s_start)
            .unwrap_or(total_length);
        let end = next_right.min(next_left).min(total_length);
        if end <= present {
            break;
        }
        output_right.push(LaneDef::new(
            present,
            end,
            right_count,
            right_count,
            None,
            right_widths.clone(),
            right_widths,
        ));
        output_left.push(LaneDef::new(
            present,
            end,
            left_count,
            left_count,
            None,
            left_widths.clone(),
            left_widths,
        ));
        present = end;
    }
    for definition in output_right.iter_mut().chain(output_left.iter_mut()) {
        definition.adjust_lane_widths();
    }
    (output_right, output_left)
}

fn linked_lanes(previous: &LaneSection, next: &LaneSection, right: bool) -> Vec<(i32, i32)> {
    let previous_lanes = if right {
        previous.right_lanes()
    } else {
        previous.left_lanes()
    };
    let next_lanes = if right {
        next.right_lanes()
    } else {
        next.left_lanes()
    };
    let mut links = Vec::new();
    for previous_lane in previous_lanes {
        let Some(previous_id) = previous_lane.lane_id() else {
            continue;
        };
        if let Some(next_lane) = next_lanes
            .iter()
            .find(|lane| lane.lane_id() == Some(previous_id))
            && let Some(next_id) = next_lane.lane_id()
        {
            links.push((previous_id, next_id));
        }
    }
    // A merge or split changes the count by one; connect the nearest lane when
    // the exact ID does not continue.
    if links.len() != previous_lanes.len().min(next_lanes.len()) {
        links.clear();
        for (index, previous_lane) in previous_lanes.iter().enumerate() {
            let target_index = index.min(next_lanes.len().saturating_sub(1));
            if let (Some(previous_id), Some(next_lane)) =
                (previous_lane.lane_id(), next_lanes.get(target_index))
                && let Some(next_id) = next_lane.lane_id()
            {
                links.push((previous_id, next_id));
            }
        }
    }
    links
}

pub fn create_lanes_merge_split(
    right_lane_def: impl Into<LaneSide>,
    left_lane_def: impl Into<LaneSide>,
    road_length: f64,
    center_road_mark: Option<RoadMark>,
    lane_width: f64,
    lane_width_end: Option<f64>,
) -> Result<Lanes, Error> {
    let (right, left) = create_lane_lists(right_lane_def, left_lane_def, road_length, lane_width);
    if right.is_empty() && left.is_empty() {
        return Ok(Lanes::new(None));
    }
    let mut sections = Vec::new();
    let section_count = left.len().max(right.len());
    for index in 0..section_count {
        let left_definition = left.get(index).cloned().unwrap_or_else(|| {
            let reference = &right[index];
            LaneDef::new(
                reference.s_start,
                reference.s_end,
                0,
                0,
                None,
                Vec::new(),
                Vec::new(),
            )
        });
        let right_definition = right.get(index).cloned().unwrap_or_else(|| {
            LaneDef::new(
                left_definition.s_start,
                left_definition.s_end,
                0,
                0,
                None,
                Vec::new(),
                Vec::new(),
            )
        });
        let mut center = Lane::new(super::enumerations::LaneType::None);
        if let Some(mark) = &center_road_mark {
            center.add_roadmark(mark.clone());
        }
        let mut section = LaneSection::new(left_definition.s_start, center)?;
        let segment_length = left_definition.s_end - left_definition.s_start;
        for (right, side) in [(right_definition, true), (left_definition.clone(), false)] {
            let lane_count = right.n_lanes_start.max(right.n_lanes_end).max(0) as usize;
            for index in 0..lane_count {
                let is_outer = index + 1 == lane_count;
                let mark = if is_outer {
                    std_roadmark_solid()
                } else {
                    std_roadmark_broken()
                };
                let start_width = *right.lane_start_widths.get(index).unwrap_or(&lane_width);
                let end_width = *right.lane_end_widths.get(index).unwrap_or(&start_width);
                let changes_count = right.n_lanes_start != right.n_lanes_end
                    && right
                        .sub_lane
                        .is_some_and(|sub| sub.unsigned_abs() as usize == index + 1);
                let (a, b, c, d) = if changes_count {
                    let split = right.n_lanes_start < right.n_lanes_end;
                    coeffs_for_poly3(segment_length, start_width, split, Some(end_width))
                } else if let Some(end_width) = lane_width_end
                    && (lane_width - end_width).abs() > f64::EPSILON
                {
                    coeffs_for_poly3(segment_length, start_width, false, Some(end_width))
                } else if (start_width - end_width).abs() > f64::EPSILON {
                    coeffs_for_poly3(segment_length, start_width, false, Some(end_width))
                } else {
                    (start_width, 0.0, 0.0, 0.0)
                };
                let mut lane =
                    Lane::with_width(super::enumerations::LaneType::Driving, a, b, c, d, 0.0);
                lane.add_roadmark(mark);
                if side {
                    section.add_right_lane(lane);
                } else {
                    section.add_left_lane(lane);
                }
            }
        }
        sections.push(section);
    }
    let links: Vec<SectionLinks> = sections
        .windows(2)
        .map(|pair| {
            (
                linked_lanes(&pair[0], &pair[1], true),
                linked_lanes(&pair[0], &pair[1], false),
            )
        })
        .collect();
    for (index, (right_links, left_links)) in links.into_iter().enumerate() {
        let (left, right_part) = sections.split_at_mut(index + 1);
        let previous = &mut left[index];
        let next = &mut right_part[0];
        for (previous_id, next_id) in right_links {
            if let Some(lane) = previous
                .right_lanes
                .iter_mut()
                .find(|lane| lane.lane_id() == Some(previous_id))
            {
                lane.add_link("successor", next_id, None);
            }
            if let Some(lane) = next
                .right_lanes
                .iter_mut()
                .find(|lane| lane.lane_id() == Some(next_id))
            {
                lane.add_link("predecessor", previous_id, None);
            }
        }
        for (previous_id, next_id) in left_links {
            if let Some(lane) = previous
                .left_lanes
                .iter_mut()
                .find(|lane| lane.lane_id() == Some(previous_id))
            {
                lane.add_link("successor", next_id, None);
            }
            if let Some(lane) = next
                .left_lanes
                .iter_mut()
                .find(|lane| lane.lane_id() == Some(next_id))
            {
                lane.add_link("predecessor", previous_id, None);
            }
        }
    }
    let mut lanes = Lanes::new(None);
    for section in sections {
        lanes.add_lanesection(section);
    }
    Ok(lanes)
}
