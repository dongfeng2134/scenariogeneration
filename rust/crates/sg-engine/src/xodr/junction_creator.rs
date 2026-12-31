use crate::error::Error;

use super::enumerations::{ContactPoint, JunctionType};
use super::links::{Connection, Junction};
use super::opendrive::{OpenDrive, Road};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoadConnection {
    Predecessor,
    Successor,
}

impl RoadConnection {
    pub fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "predecessor" => Ok(Self::Predecessor),
            "successor" => Ok(Self::Successor),
            _ => Err(Error::validation(format!(
                "road_connection can only be of the values 'successor', or 'predecessor'. Not {value}"
            ))),
        }
    }

    pub(crate) const fn contact_point_for_road(self) -> ContactPoint {
        match self {
            Self::Predecessor => ContactPoint::Start,
            Self::Successor => ContactPoint::End,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaneSelection {
    All,
    Ids(Vec<i32>),
}

impl From<i32> for LaneSelection {
    fn from(value: i32) -> Self {
        Self::Ids(vec![value])
    }
}

impl From<Vec<i32>> for LaneSelection {
    fn from(value: Vec<i32>) -> Self {
        Self::Ids(value)
    }
}

#[derive(Debug, Clone)]
pub struct DirectJunctionCreator {
    id: i32,
    junction: Junction,
    edges: Vec<DirectJunctionEdge>,
}

#[derive(Debug, Clone, Copy)]
struct DirectJunctionEdge {
    first_road_id: i32,
    second_road_id: i32,
    first_offset: i32,
    second_offset: i32,
}

impl DirectJunctionCreator {
    pub fn new(id: i32, name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            id,
            junction: Junction::new(name, id, JunctionType::Direct, None, None, None, None)
                .unwrap_or_else(|_| Junction::default_junction("direct junction", id)),
            edges: Vec::new(),
        }
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn junction(&self) -> &Junction {
        &self.junction
    }

    pub fn add_connection(
        &mut self,
        incoming_road: &mut Road,
        linked_road: &mut Road,
        incoming_lane_ids: Option<LaneSelection>,
        linked_lane_ids: Option<LaneSelection>,
    ) -> Result<(), Error> {
        if incoming_lane_ids.is_some() != linked_lane_ids.is_some() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "if lane input is used, both has to be provided",
            ));
        }
        let incoming_contact = contact_point_for_junction(incoming_road, self.id)?;
        let linked_contact = contact_point_for_junction(linked_road, self.id)?;
        for road in [&*incoming_road, &*linked_road] {
            if road.is_adjustable_planview() && road.lanes().lane_sections().is_empty() {
                return Err(Error::named_exception(
                    "GeneralIssueInputArguments",
                    format!(
                        "road {} has an AdjustablePlanview without lanes; lanes cannot be taken from the neighbors through junction {}, define the lanes of the road.",
                        road.id(),
                        self.id
                    ),
                ));
            }
        }
        let explicit = incoming_lane_ids.is_some();
        let (incoming_ids, linked_ids) = if explicit {
            let (Some(LaneSelection::Ids(incoming_ids)), Some(LaneSelection::Ids(linked_ids))) =
                (incoming_lane_ids, linked_lane_ids)
            else {
                return Err(Error::named_exception(
                    "NotEnoughInputArguments",
                    "if lane input is used, both has to be provided",
                ));
            };
            (incoming_ids, linked_ids)
        } else {
            direct_minimum_lane_ids(incoming_road, incoming_contact, linked_road, linked_contact)
        };
        if incoming_ids.len() != linked_ids.len() {
            return Err(Error::named_exception(
                "NotSameAmountOfLanesError",
                "the incoming_lane_ids and linked_lane_ids are not the same length",
            ));
        }
        let mut incoming_offset = 0;
        let mut linked_offset = 0;
        if explicit
            && !incoming_ids.is_empty()
            && incoming_ids[0].unsigned_abs() != linked_ids[0].unsigned_abs()
        {
            let lane_offset =
                incoming_ids[0].unsigned_abs() as i32 - linked_ids[0].unsigned_abs() as i32;
            let lane_offset = lane_offset.abs();
            let linked_is_main = linked_ids.iter().any(|id| id.unsigned_abs() == 1);
            if linked_is_main {
                linked_offset = linked_ids[0].signum() * lane_offset;
                incoming_offset = -(incoming_ids[0] * linked_ids[0]).signum() * linked_offset;
            } else {
                incoming_offset = incoming_ids[0].signum() * lane_offset;
                linked_offset = -(incoming_ids[0] * linked_ids[0]).signum() * incoming_offset;
            }
        }
        let mut connection = Connection::new(incoming_road.id(), linked_road.id(), linked_contact);
        for (incoming_lane, linked_lane) in incoming_ids.iter().zip(linked_ids.iter()) {
            let same_end = incoming_contact == linked_contact;
            let same_sign = incoming_lane.signum() == linked_lane.signum();
            if (same_end && same_sign) || (!same_end && !same_sign) {
                // Same-end connections need opposite lane signs.
                return Err(Error::named_exception(
                    "MixingDrivingDirection",
                    format!(
                        "driving direction not consistent when trying to make connection between roads:{} and {}",
                        incoming_road.id(),
                        linked_road.id()
                    ),
                ));
            }
            connection.add_lanelink(*incoming_lane, *linked_lane);
        }
        self.junction.add_connection(connection);
        record_direct_junction(incoming_road, linked_road.id(), self.id, incoming_offset)?;
        record_direct_junction(linked_road, incoming_road.id(), self.id, linked_offset)?;
        self.edges.push(DirectJunctionEdge {
            first_road_id: incoming_road.id(),
            second_road_id: linked_road.id(),
            first_offset: incoming_offset,
            second_offset: linked_offset,
        });
        Ok(())
    }
}

fn contact_point_for_junction(road: &Road, junction_id: i32) -> Result<ContactPoint, Error> {
    if road
        .successor()
        .is_some_and(|link| link.element_id() == junction_id.to_string())
    {
        Ok(ContactPoint::End)
    } else if road
        .predecessor()
        .is_some_and(|link| link.element_id() == junction_id.to_string())
    {
        Ok(ContactPoint::Start)
    } else {
        Err(Error::named_exception(
            "UndefinedRoadNetwork",
            format!(
                "road : {} is not connected to junction: {}",
                road.id(),
                junction_id
            ),
        ))
    }
}

fn direct_minimum_lane_ids(
    incoming: &Road,
    incoming_contact: ContactPoint,
    linked: &Road,
    linked_contact: ContactPoint,
) -> (Vec<i32>, Vec<i32>) {
    let section_index = |road: &Road, contact: ContactPoint| {
        if contact == ContactPoint::End {
            road.lanes().lane_sections().len().saturating_sub(1)
        } else {
            0
        }
    };
    let incoming_section = incoming
        .lanes()
        .lane_sections()
        .get(section_index(incoming, incoming_contact));
    let linked_section = linked
        .lanes()
        .lane_sections()
        .get(section_index(linked, linked_contact));
    let (Some(incoming_section), Some(linked_section)) = (incoming_section, linked_section) else {
        return (Vec::new(), Vec::new());
    };
    let incoming_left = incoming_section.left_lanes().len() as i32;
    let incoming_right = incoming_section.right_lanes().len() as i32;
    let linked_left = linked_section.left_lanes().len() as i32;
    let linked_right = linked_section.right_lanes().len() as i32;
    let sign = if incoming_contact == linked_contact {
        -1
    } else {
        1
    };
    let mut incoming_ids = Vec::new();
    let mut linked_ids = Vec::new();
    if sign > 0 {
        for index in (1..=incoming_right.min(linked_right)).rev() {
            incoming_ids.push(-index);
            linked_ids.push(-index);
        }
        for index in 1..=incoming_left.min(linked_left) {
            incoming_ids.push(index);
            linked_ids.push(index);
        }
    } else {
        for index in (1..=incoming_left.min(linked_right)).rev() {
            incoming_ids.push(index);
            linked_ids.push(-index);
        }
        for index in 1..=incoming_right.min(linked_left) {
            incoming_ids.push(-index);
            linked_ids.push(index);
        }
    }
    (incoming_ids, linked_ids)
}

fn record_direct_junction(
    road: &mut Road,
    other_road: i32,
    junction_id: i32,
    offset: i32,
) -> Result<(), Error> {
    if road
        .successor()
        .is_some_and(|link| link.element_id() == junction_id.to_string())
    {
        road.set_succ_direct_junction_offset(other_road, offset);
    } else if road
        .predecessor()
        .is_some_and(|link| link.element_id() == junction_id.to_string())
    {
        road.set_pred_direct_junction_offset(other_road, offset);
    }
    Ok(())
}

pub trait JunctionCreator {
    fn junction(&self) -> &Junction;
    fn connecting_roads(&self) -> &[Road];
    fn apply_to(&mut self, open_drive: &mut OpenDrive) -> Result<(), Error>;
}

impl JunctionCreator for DirectJunctionCreator {
    fn junction(&self) -> &Junction {
        &self.junction
    }

    fn connecting_roads(&self) -> &[Road] {
        &[]
    }

    fn apply_to(&mut self, open_drive: &mut OpenDrive) -> Result<(), Error> {
        for edge in &self.edges {
            if let Some(road) = open_drive.road_mut(edge.first_road_id) {
                if road
                    .predecessor()
                    .is_some_and(|link| link.element_id() == self.id.to_string())
                {
                    road.set_pred_direct_junction_offset(edge.second_road_id, edge.first_offset);
                } else {
                    road.set_succ_direct_junction_offset(edge.second_road_id, edge.first_offset);
                }
            }
            if let Some(road) = open_drive.road_mut(edge.second_road_id) {
                if road
                    .predecessor()
                    .is_some_and(|link| link.element_id() == self.id.to_string())
                {
                    road.set_pred_direct_junction_offset(edge.first_road_id, edge.second_offset);
                } else {
                    road.set_succ_direct_junction_offset(edge.first_road_id, edge.second_offset);
                }
            }
        }
        open_drive.add_junction(self.junction.clone())?;
        Ok(())
    }
}
