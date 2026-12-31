use crate::error::Error;

use super::enumerations::{
    AccessRestrictionType, LaneAccessRule, LaneAdvisory, LaneChange, LaneDirection, LaneLayer,
    LaneType, MarkRule, RoadMarkColor, RoadMarkType, RoadMarkWeight,
};
use super::links::{Link, Links};
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

#[derive(Debug, Clone, PartialEq)]
pub struct Lanes {
    layer: Option<LaneLayer>,
    pub(crate) lane_sections: Vec<LaneSection>,
    lane_offsets: Vec<LaneOffset>,
    pub roadmarks_adjusted: bool,
    base: XodrBase,
}

impl Default for Lanes {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Lanes {
    pub fn new(layer: Option<LaneLayer>) -> Self {
        Self {
            layer,
            lane_sections: Vec::new(),
            lane_offsets: Vec::new(),
            roadmarks_adjusted: false,
            base: XodrBase::new(),
        }
    }

    pub fn add_lanesection(&mut self, lane_section: LaneSection) -> &mut Self {
        self.lane_sections.push(lane_section);
        self
    }

    pub fn add_laneoffset(&mut self, lane_offset: LaneOffset) -> &mut Self {
        self.lane_offsets.push(lane_offset);
        self
    }

    pub fn lane_sections(&self) -> &[LaneSection] {
        &self.lane_sections
    }

    pub fn lane_sections_mut(&mut self) -> &mut [LaneSection] {
        &mut self.lane_sections
    }

    pub fn lane_offsets(&self) -> &[LaneOffset] {
        &self.lane_offsets
    }

    pub fn layer(&self) -> Option<LaneLayer> {
        self.layer
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn eval_laneoffset_at_s(&self, s: f64) -> f64 {
        let active = self
            .lane_offsets
            .iter()
            .rev()
            .find(|offset| offset.s <= s + 1e-9);
        match active {
            Some(offset) => offset.eval_at_s(s),
            None => 0.0,
        }
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("lanes");
        if let Some(layer) = self.layer {
            element.add_attr("layer", layer.as_str());
        }
        self.base.append_to(&mut element);
        for offset in &self.lane_offsets {
            element.add_child(offset.to_element());
        }
        for lane_section in &self.lane_sections {
            element.add_child(lane_section.to_element()?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneOffset {
    s: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    base: XodrBase,
}

impl Default for LaneOffset {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0, 0.0)
    }
}

impl LaneOffset {
    pub fn new(s: f64, a: f64, b: f64, c: f64, d: f64) -> Self {
        Self {
            s,
            a,
            b,
            c,
            d,
            base: XodrBase::new(),
        }
    }

    pub fn s(&self) -> f64 {
        self.s
    }

    pub fn eval_at_s(&self, s: f64) -> f64 {
        let ds = s - self.s;
        self.a + self.b * ds + self.c * ds * ds + self.d * ds * ds * ds
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("s".to_owned(), float_string(self.s)),
            ("a".to_owned(), float_string(self.a)),
            ("b".to_owned(), float_string(self.b)),
            ("c".to_owned(), float_string(self.c)),
            ("d".to_owned(), float_string(self.d)),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("laneOffset");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Poly3Struct {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    soffset: f64,
}

impl Default for Poly3Struct {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0, 0.0)
    }
}

impl Poly3Struct {
    pub fn new(a: f64, b: f64, c: f64, d: f64, soffset: f64) -> Self {
        Self {
            a,
            b,
            c,
            d,
            soffset,
        }
    }

    pub fn soffset(&self) -> f64 {
        self.soffset
    }

    pub fn a(&self) -> f64 {
        self.a
    }

    pub fn b(&self) -> f64 {
        self.b
    }

    pub fn c(&self) -> f64 {
        self.c
    }

    pub fn d(&self) -> f64 {
        self.d
    }

    pub fn get_width(&self, s: f64) -> f64 {
        let ds = s - self.soffset;
        self.a + self.b * ds + self.c * ds * ds + self.d * ds * ds * ds
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("a".to_owned(), float_string(self.a)),
            ("b".to_owned(), float_string(self.b)),
            ("c".to_owned(), float_string(self.c)),
            ("d".to_owned(), float_string(self.d)),
            ("sOffset".to_owned(), float_string(self.soffset)),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("width");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
struct LaneHeight {
    inner: f64,
    outer: f64,
    soffset: f64,
}

impl LaneHeight {
    fn to_element(&self) -> XmlElement {
        XmlElement::new("height")
            .attr("inner", float_string(self.inner))
            .attr("outer", float_string(self.outer))
            .attr("sOffset", float_string(self.soffset))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct LaneMaterial {
    friction: f64,
    roughness: Option<f64>,
    soffset: f64,
    surface: Option<String>,
}

impl LaneMaterial {
    fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("material").attr("friction", float_string(self.friction));
        if let Some(roughness) = self.roughness {
            element.add_attr("roughness", float_string(roughness));
        }
        element.add_attr("sOffset", float_string(self.soffset));
        if let Some(surface) = &self.surface {
            element.add_attr("surface", surface.clone());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    lane_id: Option<i32>,
    lane_type: LaneType,
    widths: Vec<Poly3Struct>,
    links: Links,
    roadmarks: Vec<RoadMark>,
    heights: Vec<LaneHeight>,
    materials: Vec<LaneMaterial>,
    accesses: Vec<LaneAccess>,
    advisory: Option<LaneAdvisory>,
    direction: Option<LaneDirection>,
    dynamic_lane_direction: Option<bool>,
    dynamic_lane_type: Option<bool>,
    road_works: Option<bool>,
    base: XodrBase,
}

impl Default for Lane {
    fn default() -> Self {
        Self::new(LaneType::Driving)
    }
}

impl Lane {
    pub fn new(lane_type: LaneType) -> Self {
        Self::with_width(lane_type, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    pub fn with_width(lane_type: LaneType, a: f64, b: f64, c: f64, d: f64, soffset: f64) -> Self {
        Self {
            lane_id: None,
            lane_type,
            widths: vec![Poly3Struct::new(a, b, c, d, soffset)],
            links: Links::new(),
            roadmarks: Vec::new(),
            heights: Vec::new(),
            materials: Vec::new(),
            accesses: Vec::new(),
            advisory: None,
            direction: None,
            dynamic_lane_direction: None,
            dynamic_lane_type: None,
            road_works: None,
            base: XodrBase::new(),
        }
    }

    pub fn set_lane_id(&mut self, lane_id: i32) {
        self.lane_id = Some(lane_id);
        if lane_id == 0 {
            self.lane_type = LaneType::None;
        }
    }

    pub fn with_advisory(mut self, advisory: Option<LaneAdvisory>) -> Self {
        self.advisory = advisory;
        self
    }

    pub fn with_direction(mut self, direction: Option<LaneDirection>) -> Self {
        self.direction = direction;
        self
    }

    pub fn with_dynamic_lane_direction(mut self, value: Option<bool>) -> Self {
        self.dynamic_lane_direction = value;
        self
    }

    pub fn with_dynamic_lane_type(mut self, value: Option<bool>) -> Self {
        self.dynamic_lane_type = value;
        self
    }

    pub fn with_road_works(mut self, value: Option<bool>) -> Self {
        self.road_works = value;
        self
    }

    pub fn lane_id(&self) -> Option<i32> {
        self.lane_id
    }

    pub fn lane_type(&self) -> LaneType {
        self.lane_type
    }

    pub fn set_lane_type(&mut self, lane_type: LaneType) {
        self.lane_type = lane_type;
    }

    pub fn widths(&self) -> &[Poly3Struct] {
        &self.widths
    }

    pub fn links(&self) -> &Links {
        &self.links
    }

    pub fn links_mut(&mut self) -> &mut Links {
        &mut self.links
    }

    pub fn roadmarks(&self) -> &[RoadMark] {
        &self.roadmarks
    }

    pub fn roadmarks_mut(&mut self) -> &mut Vec<RoadMark> {
        &mut self.roadmarks
    }

    pub fn accesses(&self) -> &[LaneAccess] {
        &self.accesses
    }

    pub fn advisory(&self) -> Option<LaneAdvisory> {
        self.advisory
    }

    pub fn direction(&self) -> Option<LaneDirection> {
        self.direction
    }

    pub fn dynamic_lane_direction(&self) -> Option<bool> {
        self.dynamic_lane_direction
    }

    pub fn dynamic_lane_type(&self) -> Option<bool> {
        self.dynamic_lane_type
    }

    pub fn road_works(&self) -> Option<bool> {
        self.road_works
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn add_lane_width(&mut self, a: f64, b: f64, c: f64, d: f64, soffset: f64) -> &mut Self {
        self.widths.push(Poly3Struct::new(a, b, c, d, soffset));
        self
    }

    pub fn get_width(&self, s: f64) -> f64 {
        let mut index = 0;
        for (candidate, width) in self.widths.iter().enumerate() {
            if s >= width.soffset() {
                index = candidate;
            } else {
                break;
            }
        }
        self.widths[index].get_width(s)
    }

    pub fn add_link(
        &mut self,
        link_type: impl Into<String>,
        id: impl ToString,
        layer: Option<LaneLayer>,
    ) -> &mut Self {
        let mut link = Link::new(link_type, id.to_string());
        if let Some(layer) = layer {
            link = link.with_layer(layer);
        }
        self.links.add_link(link);
        self
    }

    pub fn get_linked_lane_id(&self, link_type: &str) -> Option<i32> {
        self.links
            .links()
            .iter()
            .find(|link| link.link_type() == link_type)
            .and_then(|link| link.element_id().parse().ok())
    }

    pub fn add_roadmark(&mut self, roadmark: RoadMark) -> &mut Self {
        self.roadmarks.push(roadmark);
        self
    }

    pub fn add_height(&mut self, inner: f64, outer: Option<f64>, soffset: f64) -> &mut Self {
        self.heights.push(LaneHeight {
            inner,
            outer: outer.unwrap_or(inner),
            soffset,
        });
        self
    }

    pub fn add_lane_material(
        &mut self,
        friction: f64,
        roughness: Option<f64>,
        soffset: f64,
        surface: Option<String>,
    ) -> &mut Self {
        self.materials.push(LaneMaterial {
            friction,
            roughness,
            soffset,
            surface,
        });
        self
    }

    pub fn add_access(&mut self, access: LaneAccess) -> &mut Self {
        self.accesses.push(access);
        self
    }

    pub fn attributes(&self) -> Result<Vec<(String, String)>, Error> {
        let Some(lane_id) = self.lane_id else {
            return Err(Error::validation("lane id is not set correctly."));
        };
        let mut attributes = vec![
            ("id".to_owned(), lane_id.to_string()),
            ("type".to_owned(), self.lane_type.as_str().to_owned()),
            ("level".to_owned(), "false".to_owned()),
        ];
        if let Some(advisory) = self.advisory {
            attributes.push(("advisory".to_owned(), advisory.as_str().to_owned()));
        }
        if let Some(direction) = self.direction {
            attributes.push(("direction".to_owned(), direction.as_str().to_owned()));
        }
        if let Some(value) = self.dynamic_lane_direction {
            attributes.push((
                "dynamicLaneDirection".to_owned(),
                if value { "true" } else { "false" }.to_owned(),
            ));
        }
        if let Some(value) = self.dynamic_lane_type {
            attributes.push((
                "dynamicLaneType".to_owned(),
                if value { "true" } else { "false" }.to_owned(),
            ));
        }
        if let Some(value) = self.road_works {
            attributes.push((
                "roadWorks".to_owned(),
                if value { "true" } else { "false" }.to_owned(),
            ));
        }
        Ok(attributes)
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("lane");
        for (name, value) in self.attributes()? {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if self.lane_id != Some(0) {
            element.add_child(self.links.to_element());
            let mut widths = self.widths.clone();
            widths.sort_by(|left, right| left.soffset.total_cmp(&right.soffset));
            for width in widths {
                let mut child = XmlElement::new("width");
                for (name, value) in width.attributes() {
                    child.add_attr(name, value);
                }
                element.add_child(child);
            }
        }
        let mut roadmarks = self.roadmarks.clone();
        roadmarks.sort_by(|left, right| left.soffset.total_cmp(&right.soffset));
        for roadmark in roadmarks {
            element.add_child(roadmark.to_element());
        }
        let mut materials = self.materials.clone();
        materials.sort_by(|left, right| left.soffset.total_cmp(&right.soffset));
        for material in materials {
            element.add_child(material.to_element());
        }
        let mut accesses = self.accesses.clone();
        accesses.sort_by(|left, right| left.soffset.total_cmp(&right.soffset));
        for access in accesses {
            element.add_child(access.to_element());
        }
        for height in &self.heights {
            element.add_child(height.to_element());
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneSection {
    s: f64,
    length: Option<f64>,
    length_text: Option<String>,
    pub(crate) center_lane: Lane,
    pub(crate) left_lanes: Vec<Lane>,
    pub(crate) right_lanes: Vec<Lane>,
    base: XodrBase,
}

impl LaneSection {
    pub fn new(s: f64, center_lane: Lane) -> Result<Self, Error> {
        Self::with_length(s, center_lane, None)
    }

    pub fn with_length(s: f64, mut center_lane: Lane, length: Option<f64>) -> Result<Self, Error> {
        if length.is_some_and(|length| length < 0.0) {
            return Err(Error::validation(
                "Lane section length must be non-negative",
            ));
        }
        center_lane.set_lane_id(0);
        Ok(Self {
            s,
            length,
            length_text: None,
            center_lane,
            left_lanes: Vec::new(),
            right_lanes: Vec::new(),
            base: XodrBase::new(),
        })
    }

    pub fn s(&self) -> f64 {
        self.s
    }

    pub fn length(&self) -> Option<f64> {
        self.length
    }

    pub fn with_length_text(mut self, length_text: Option<String>) -> Self {
        if self.length.is_some() {
            self.length_text = length_text;
        }
        self
    }

    pub fn center_lane(&self) -> &Lane {
        &self.center_lane
    }

    pub fn center_lane_mut(&mut self) -> &mut Lane {
        &mut self.center_lane
    }

    pub fn left_lanes(&self) -> &[Lane] {
        &self.left_lanes
    }

    pub fn left_lanes_mut(&mut self) -> &mut [Lane] {
        &mut self.left_lanes
    }

    pub fn right_lanes(&self) -> &[Lane] {
        &self.right_lanes
    }

    pub fn right_lanes_mut(&mut self) -> &mut [Lane] {
        &mut self.right_lanes
    }

    pub fn add_left_lane(&mut self, mut lane: Lane) -> &mut Self {
        lane.set_lane_id(self.left_lanes.len() as i32 + 1);
        self.left_lanes.push(lane);
        self
    }

    pub fn add_right_lane(&mut self, mut lane: Lane) -> &mut Self {
        lane.set_lane_id(-(self.right_lanes.len() as i32) - 1);
        self.right_lanes.push(lane);
        self
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("s".to_owned(), float_string(self.s))];
        if let Some(length) = self.length {
            attributes.push((
                "length".to_owned(),
                self.length_text
                    .clone()
                    .unwrap_or_else(|| float_string(length)),
            ));
        }
        attributes
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("laneSection");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if !self.left_lanes.is_empty() {
            let mut left = XmlElement::new("left");
            for lane in self.left_lanes.iter().rev() {
                left.add_child(lane.to_element()?);
            }
            element.add_child(left);
        }
        let mut center = XmlElement::new("center");
        center.add_child(self.center_lane.to_element()?);
        element.add_child(center);
        if !self.right_lanes.is_empty() {
            let mut right = XmlElement::new("right");
            for lane in &self.right_lanes {
                right.add_child(lane.to_element()?);
            }
            element.add_child(right);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneAccessRestriction {
    restriction_type: Option<AccessRestrictionType>,
    base: XodrBase,
}

impl LaneAccessRestriction {
    pub fn new(restriction_type: Option<AccessRestrictionType>) -> Self {
        Self {
            restriction_type,
            base: XodrBase::new(),
        }
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        self.restriction_type
            .map(|value| vec![("type".to_owned(), value.as_str().to_owned())])
            .unwrap_or_default()
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("restriction");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone)]
pub struct LaneAccess {
    soffset: f64,
    soffset_text: Option<String>,
    restriction: Option<AccessRestrictionType>,
    rule: Option<LaneAccessRule>,
    restrictions: Vec<LaneAccessRestriction>,
    base: XodrBase,
}

impl PartialEq for LaneAccess {
    fn eq(&self, other: &Self) -> bool {
        self.soffset == other.soffset
            && self.restriction == other.restriction
            && self.rule == other.rule
            && self.restrictions == other.restrictions
            && self.base == other.base
    }
}

impl LaneAccess {
    pub fn new(
        soffset: f64,
        restriction: Option<AccessRestrictionType>,
        rule: Option<LaneAccessRule>,
    ) -> Self {
        Self::new_with_soffset_text(soffset, restriction, rule, Option::<String>::None)
    }

    pub fn new_with_soffset_text(
        soffset: f64,
        restriction: Option<AccessRestrictionType>,
        rule: Option<LaneAccessRule>,
        soffset_text: Option<String>,
    ) -> Self {
        Self {
            soffset,
            soffset_text,
            restriction,
            rule,
            restrictions: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn soffset(&self) -> f64 {
        self.soffset
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn add_restriction(&mut self, restriction: LaneAccessRestriction) -> &mut Self {
        self.restrictions.push(restriction);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![(
            "sOffset".to_owned(),
            self.soffset_text
                .clone()
                .unwrap_or_else(|| float_string(self.soffset)),
        )];
        if let Some(restriction) = self.restriction {
            attributes.push(("restriction".to_owned(), restriction.as_str().to_owned()));
        }
        if let Some(rule) = self.rule {
            attributes.push(("rule".to_owned(), rule.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("access");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for restriction in &self.restrictions {
            element.add_child(restriction.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadLine {
    width: f64,
    length: f64,
    space: f64,
    toffset: f64,
    soffset: f64,
    rule: Option<MarkRule>,
    color: Option<RoadMarkColor>,
    remainder: f64,
    base: XodrBase,
}

impl Default for RoadLine {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0, 0.0, None, None)
    }
}

impl RoadLine {
    pub fn new(
        width: f64,
        length: f64,
        space: f64,
        toffset: f64,
        soffset: f64,
        rule: Option<MarkRule>,
        color: Option<RoadMarkColor>,
    ) -> Self {
        Self {
            width,
            length,
            space,
            toffset,
            soffset,
            rule,
            color,
            remainder: 0.0,
            base: XodrBase::new(),
        }
    }

    pub fn remainder(&self) -> f64 {
        self.remainder
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn set_remainder(&mut self, remainder: f64) {
        self.remainder = remainder;
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn space(&self) -> f64 {
        self.space
    }

    pub fn toffset(&self) -> f64 {
        self.toffset
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn rule(&self) -> Option<MarkRule> {
        self.rule
    }

    pub fn color(&self) -> Option<RoadMarkColor> {
        self.color
    }

    pub fn soffset(&self) -> f64 {
        self.soffset
    }

    pub fn set_soffset(&mut self, soffset: f64) {
        self.soffset = soffset;
    }

    fn calculate_remainder(&self, soffset: f64, total_length: f64) -> f64 {
        let period = self.space + self.length;
        let n = (total_length - soffset + self.space) / period;
        total_length - soffset - n.floor() * period + self.space
    }

    pub fn adjust_remainder(
        &mut self,
        total_length: f64,
        soffset: Option<f64>,
        previous_remainder: Option<f64>,
    ) -> Result<(), Error> {
        if soffset.is_some() && previous_remainder.is_some() {
            return Err(Error::named_exception(
                "ToManyOptionalArguments",
                "for adjusting line lengths, use only soffset or previous_remainder.",
            ));
        }
        if let Some(soffset) = soffset {
            self.soffset = soffset;
        }
        if let Some(previous_remainder) = previous_remainder {
            self.soffset = self.space - previous_remainder;
        }
        self.remainder = self.calculate_remainder(self.soffset, total_length);
        Ok(())
    }

    pub fn shift_soffset(&mut self) {
        self.soffset += self.space + self.length;
    }

    pub fn adjust_soffset(
        &mut self,
        total_length: f64,
        remainder: Option<f64>,
        previous_offset: Option<f64>,
    ) -> Result<(), Error> {
        if remainder.is_some() && previous_offset.is_some() {
            return Err(Error::named_exception(
                "ToManyOptionalArguments",
                "for adjusting line lengths, use only remainder or previous_offset.",
            ));
        }
        if let Some(remainder) = remainder {
            self.remainder = remainder;
        }
        if let Some(previous_offset) = previous_offset {
            self.remainder = self.space - previous_offset;
        }
        self.soffset = self.calculate_remainder(self.remainder, total_length);
        Ok(())
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("length".to_owned(), float_string(self.length)),
            ("space".to_owned(), float_string(self.space)),
            ("tOffset".to_owned(), float_string(self.toffset)),
            ("width".to_owned(), float_string(self.width)),
            ("sOffset".to_owned(), float_string(self.soffset)),
        ];
        if let Some(rule) = self.rule {
            attributes.push(("rule".to_owned(), rule.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("line");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplicitRoadLine {
    width: f64,
    length: f64,
    toffset: f64,
    soffset: f64,
    rule: Option<MarkRule>,
    remainder: f64,
    base: XodrBase,
}

impl Default for ExplicitRoadLine {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0, None)
    }
}

impl ExplicitRoadLine {
    pub fn new(
        width: f64,
        length: f64,
        toffset: f64,
        soffset: f64,
        rule: Option<MarkRule>,
    ) -> Self {
        Self {
            width,
            length,
            toffset,
            soffset,
            rule,
            remainder: 0.0,
            base: XodrBase::new(),
        }
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("length".to_owned(), float_string(self.length)),
            ("tOffset".to_owned(), float_string(self.toffset)),
            ("width".to_owned(), float_string(self.width)),
            ("sOffset".to_owned(), float_string(self.soffset)),
        ];
        if let Some(rule) = self.rule {
            attributes.push(("rule".to_owned(), rule.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("line");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadMark {
    marking_type: RoadMarkType,
    width: Option<f64>,
    length: Option<f64>,
    space: Option<f64>,
    toffset: Option<f64>,
    soffset: f64,
    rule: Option<MarkRule>,
    color: RoadMarkColor,
    marking_weight: RoadMarkWeight,
    height: Option<f64>,
    lane_change: Option<LaneChange>,
    lines: Vec<RoadLine>,
    explicit_lines: Vec<ExplicitRoadLine>,
    base: XodrBase,
}

impl RoadMark {
    pub fn new(marking_type: RoadMarkType) -> Self {
        Self {
            marking_type,
            width: None,
            length: None,
            space: None,
            toffset: None,
            soffset: 0.0,
            rule: None,
            color: RoadMarkColor::Standard,
            marking_weight: RoadMarkWeight::Standard,
            height: None,
            lane_change: None,
            lines: Vec::new(),
            explicit_lines: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    #[expect(clippy::too_many_arguments)]
    pub fn with_options(
        marking_type: RoadMarkType,
        width: Option<f64>,
        length: Option<f64>,
        space: Option<f64>,
        toffset: Option<f64>,
        soffset: f64,
        rule: Option<MarkRule>,
        color: RoadMarkColor,
        marking_weight: RoadMarkWeight,
        height: Option<f64>,
        lane_change: Option<LaneChange>,
    ) -> Self {
        let mut roadmark = Self::new(marking_type);
        roadmark.width = width;
        roadmark.length = length;
        roadmark.space = space;
        roadmark.toffset = toffset;
        roadmark.soffset = soffset;
        roadmark.rule = rule;
        roadmark.color = color;
        roadmark.marking_weight = marking_weight;
        roadmark.height = height;
        roadmark.lane_change = lane_change;
        if length.is_some_and(|value| value != 0.0)
            || space.is_some_and(|value| value != 0.0)
            || toffset.is_some_and(|value| value != 0.0)
            || rule.is_some()
        {
            match marking_type {
                RoadMarkType::Broken => {
                    roadmark.length = Some(length.filter(|value| *value != 0.0).unwrap_or(3.0));
                    roadmark.space = Some(space.filter(|value| *value != 0.0).unwrap_or(3.0));
                }
                RoadMarkType::Solid => {
                    roadmark.length = Some(length.filter(|value| *value != 0.0).unwrap_or(3.0));
                    roadmark.space = Some(space.unwrap_or(0.0));
                }
                _ => {
                    roadmark.length = Some(length.unwrap_or(0.0));
                    roadmark.space = Some(length.unwrap_or(0.0));
                }
            }
            let width = width.filter(|value| *value != 0.0).unwrap_or(0.2);
            let toffset = toffset.unwrap_or(0.0);
            let rule = rule.unwrap_or(MarkRule::None);
            roadmark.lines.push(RoadLine::new(
                width,
                roadmark.length.unwrap_or(0.0),
                roadmark.space.unwrap_or(0.0),
                toffset,
                0.0,
                Some(rule),
                Some(color),
            ));
            roadmark.width = Some(width);
            roadmark.toffset = Some(toffset);
            roadmark.rule = Some(rule);
        }
        roadmark
    }

    pub fn soffset(&self) -> f64 {
        self.soffset
    }

    pub fn width(&self) -> Option<f64> {
        self.width
    }

    pub fn length(&self) -> Option<f64> {
        self.length
    }

    pub fn space(&self) -> Option<f64> {
        self.space
    }

    pub fn toffset(&self) -> Option<f64> {
        self.toffset
    }

    pub fn rule(&self) -> Option<MarkRule> {
        self.rule
    }

    pub fn color(&self) -> RoadMarkColor {
        self.color
    }

    pub fn marking_weight(&self) -> RoadMarkWeight {
        self.marking_weight
    }

    pub fn height(&self) -> Option<f64> {
        self.height
    }

    pub fn lane_change(&self) -> Option<LaneChange> {
        self.lane_change
    }

    pub fn marking_type(&self) -> RoadMarkType {
        self.marking_type
    }

    pub fn lines(&self) -> &[RoadLine] {
        &self.lines
    }

    pub fn lines_mut(&mut self) -> &mut Vec<RoadLine> {
        &mut self.lines
    }

    pub fn explicit_lines(&self) -> &[ExplicitRoadLine] {
        &self.explicit_lines
    }

    pub fn explicit_lines_mut(&mut self) -> &mut Vec<ExplicitRoadLine> {
        &mut self.explicit_lines
    }

    pub fn is_broken_type(&self) -> bool {
        matches!(
            self.marking_type,
            RoadMarkType::Broken
                | RoadMarkType::BrokenBroken
                | RoadMarkType::SolidBroken
                | RoadMarkType::BrokenSolid
        )
    }

    pub fn set_width(&mut self, width: Option<f64>) {
        self.width = width;
    }

    pub fn add_specific_road_line(&mut self, line: RoadLine) -> &mut Self {
        self.lines.push(line);
        self
    }

    pub fn add_explicit_road_line(&mut self, line: ExplicitRoadLine) -> &mut Self {
        self.explicit_lines.push(line);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("sOffset".to_owned(), float_string(self.soffset)),
            ("type".to_owned(), self.marking_type.as_str().to_owned()),
            ("weight".to_owned(), self.marking_weight.as_str().to_owned()),
            ("color".to_owned(), self.color.as_str().to_owned()),
        ];
        if let Some(height) = self.height {
            attributes.push(("height".to_owned(), float_string(height)));
        }
        if let Some(width) = self.width {
            attributes.push(("width".to_owned(), float_string(width)));
        }
        if let Some(lane_change) = self.lane_change {
            attributes.push(("laneChange".to_owned(), lane_change.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("roadMark");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if !self.lines.is_empty() {
            let width = self.width.unwrap_or_else(|| {
                let max_offset = self
                    .lines
                    .iter()
                    .map(|line| line.toffset)
                    .fold(f64::NEG_INFINITY, f64::max);
                let min_offset = self
                    .lines
                    .iter()
                    .map(|line| line.toffset)
                    .fold(f64::INFINITY, f64::min);
                let edge_widths: f64 = self
                    .lines
                    .iter()
                    .filter(|line| line.toffset == max_offset || line.toffset == min_offset)
                    .map(|line| line.width)
                    .sum();
                max_offset - min_offset + edge_widths
            });
            let mut type_element = XmlElement::new("type")
                .attr("name", self.marking_type.as_str())
                .attr("width", float_string(width));
            for line in &self.lines {
                type_element.add_child(line.to_element());
            }
            element.add_child(type_element);
        }
        if !self.explicit_lines.is_empty() {
            let mut explicit = XmlElement::new("explicit");
            for line in &self.explicit_lines {
                explicit.add_child(line.to_element());
            }
            element.add_child(explicit);
        }
        element
    }
}
