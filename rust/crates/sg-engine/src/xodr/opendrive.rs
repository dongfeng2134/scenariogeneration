use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::error::Error;

use super::clothoid::solve_g2_clothoids;
use super::elevation::{ElevationProfile, LateralProfile, Poly3Profile};
use super::enumerations::{
    ContactPoint, CrgMode, CrgPurpose, Direction, ElementType, LaneLayer, RoadSide, RoadType,
    TrafficRule,
};
use super::geometry::{GeometryType, Line, ParamPoly3, PlanView, Spiral, wrap_pi};
use super::lane::{LaneSection, Lanes};
use super::lane_def::{LaneSide, create_lanes_merge_split};
use super::links::{Junction, Link};
use super::signals_objects::{
    ObjectReference, ObjectRepeat, RoadObject, Signal, SignalReference, Tunnel,
};
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

/// Base marker for OpenDRIVE regulation elements.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Regulation {
    base: XodrBase,
}

impl Regulation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct License {
    name: Option<String>,
    resource: Option<String>,
    spdxid: Option<String>,
    text: Option<String>,
    base: XodrBase,
}

impl Default for License {
    fn default() -> Self {
        Self {
            name: None,
            resource: None,
            spdxid: None,
            text: None,
            base: XodrBase::new(),
        }
    }
}

impl License {
    pub fn new(
        name: Option<impl Into<String>>,
        resource: Option<impl Into<String>>,
        spdxid: Option<impl Into<String>>,
        text: Option<impl Into<String>>,
    ) -> Self {
        Self {
            name: name.map(Into::into),
            resource: resource.map(Into::into),
            spdxid: spdxid.map(Into::into),
            text: text.map(Into::into),
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        for (name, value) in [
            ("name", &self.name),
            ("resource", &self.resource),
            ("spdxid", &self.spdxid),
            ("text", &self.text),
        ] {
            if let Some(value) = value {
                attributes.push((name.to_owned(), value.clone()));
            }
        }
        attributes
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn resource(&self) -> Option<&str> {
        self.resource.as_deref()
    }

    pub fn spdxid(&self) -> Option<&str> {
        self.spdxid.as_deref()
    }

    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("license");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadRegulation {
    road_type: Option<RoadType>,
    base: XodrBase,
}

impl RoadRegulation {
    pub fn new(road_type: Option<RoadType>) -> Self {
        Self {
            road_type,
            base: XodrBase::new(),
        }
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("roadRegulations");
        if let Some(road_type) = self.road_type {
            element.add_attr("type", road_type.as_str());
        }
        self.base.append_to(&mut element);
        element
    }

    pub fn road_type(&self) -> Option<RoadType> {
        self.road_type
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalRegulation {
    signal_type: Option<String>,
    subtype: Option<String>,
    base: XodrBase,
}

impl SignalRegulation {
    pub fn new(signal_type: Option<impl Into<String>>, subtype: Option<impl Into<String>>) -> Self {
        Self {
            signal_type: signal_type.map(Into::into),
            subtype: subtype.map(Into::into),
            base: XodrBase::new(),
        }
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("signalRegulations");
        if let Some(signal_type) = &self.signal_type {
            element.add_attr("type", signal_type.clone());
        }
        if let Some(subtype) = &self.subtype {
            element.add_attr("subtype", subtype.clone());
        }
        self.base.append_to(&mut element);
        element
    }

    pub fn signal_type(&self) -> Option<&str> {
        self.signal_type.as_deref()
    }

    pub fn subtype(&self) -> Option<&str> {
        self.subtype.as_deref()
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DefaultRegulations {
    road_regulations: Vec<RoadRegulation>,
    signal_regulations: Vec<SignalRegulation>,
    base: XodrBase,
}

impl DefaultRegulations {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_road_regulation(&mut self, regulation: RoadRegulation) -> &mut Self {
        self.road_regulations.push(regulation);
        self
    }

    pub fn add_signal_regulation(&mut self, regulation: SignalRegulation) -> &mut Self {
        self.signal_regulations.push(regulation);
        self
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("defaultRegulations");
        self.base.append_to(&mut element);
        for regulation in &self.road_regulations {
            element.add_child(regulation.to_element());
        }
        for regulation in &self.signal_regulations {
            element.add_child(regulation.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    name: String,
    rev_major: String,
    rev_minor: String,
    geo_reference: Option<String>,
    license: Option<License>,
    default_regulations: Option<DefaultRegulations>,
}

impl Header {
    pub fn new(
        name: impl Into<String>,
        rev_major: impl Into<String>,
        rev_minor: impl Into<String>,
        geo_reference: Option<impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            rev_major: rev_major.into(),
            rev_minor: rev_minor.into(),
            geo_reference: geo_reference.map(Into::into),
            license: None,
            default_regulations: None,
        }
    }

    pub fn with_license(mut self, license: License) -> Self {
        self.license = Some(license);
        self
    }

    pub fn with_default_regulations(mut self, regulations: DefaultRegulations) -> Self {
        self.default_regulations = Some(regulations);
        self
    }

    pub fn geo_reference(&self) -> Option<&str> {
        self.geo_reference.as_deref()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn rev_major(&self) -> &str {
        &self.rev_major
    }

    pub fn rev_minor(&self) -> &str {
        &self.rev_minor
    }

    pub fn set_geo_reference(&mut self, geo_reference: Option<impl Into<String>>) {
        self.geo_reference = geo_reference.map(Into::into);
    }

    pub fn set_license(&mut self, license: Option<License>) {
        self.license = license;
    }

    pub fn set_default_regulations(&mut self, regulations: Option<DefaultRegulations>) {
        self.default_regulations = regulations;
    }

    pub fn license(&self) -> Option<&License> {
        self.license.as_ref()
    }

    pub fn default_regulations(&self) -> Option<&DefaultRegulations> {
        self.default_regulations.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let date = chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S%.6f")
            .to_string();
        vec![
            ("name".to_owned(), self.name.clone()),
            ("revMajor".to_owned(), self.rev_major.clone()),
            ("revMinor".to_owned(), self.rev_minor.clone()),
            ("date".to_owned(), date),
            ("north".to_owned(), "0.0".to_owned()),
            ("south".to_owned(), "0.0".to_owned()),
            ("east".to_owned(), "0.0".to_owned()),
            ("west".to_owned(), "0.0".to_owned()),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("header");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        if let Some(geo_reference) = &self.geo_reference {
            element.add_child(XmlElement::new("geoReference").text(geo_reference.clone()));
        }
        if let Some(license) = &self.license {
            element.add_child(license.to_element());
        }
        if let Some(regulations) = &self.default_regulations {
            element.add_child(regulations.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Crg {
    file: String,
    s_start: f64,
    s_end: f64,
    orientation: Direction,
    mode: CrgMode,
    purpose: Option<CrgPurpose>,
    s_offset: Option<f64>,
    t_offset: Option<f64>,
    x_offset: Option<f64>,
    y_offset: Option<f64>,
    z_offset: Option<f64>,
    z_scale: Option<f64>,
    h_offset: Option<f64>,
    attribute_texts: Vec<(String, String)>,
    base: XodrBase,
}

impl Crg {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        file: impl Into<String>,
        s_start: f64,
        s_end: f64,
        orientation: Direction,
        mode: CrgMode,
        purpose: Option<CrgPurpose>,
        s_offset: Option<f64>,
        t_offset: Option<f64>,
        x_offset: Option<f64>,
        y_offset: Option<f64>,
        z_offset: Option<f64>,
        z_scale: Option<f64>,
        h_offset: Option<f64>,
    ) -> Result<Self, Error> {
        if !(0.0 <= s_start && s_start <= s_end) {
            return Err(Error::validation("CRG requires 0 <= s_start <= s_end"));
        }
        if mode != CrgMode::Global && (x_offset.is_some() || y_offset.is_some()) {
            return Err(Error::validation(
                "CRG x_offset and y_offset require global mode",
            ));
        }
        Ok(Self {
            file: file.into(),
            s_start,
            s_end,
            orientation,
            mode,
            purpose,
            s_offset,
            t_offset,
            x_offset,
            y_offset,
            z_offset,
            z_scale,
            h_offset,
            attribute_texts: Vec::new(),
            base: XodrBase::new(),
        })
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let text = |name: &str, value: f64| {
            self.attribute_texts
                .iter()
                .find(|(candidate, _)| candidate == name)
                .map(|(_, text)| text.clone())
                .unwrap_or_else(|| float_string(value))
        };
        let mut attributes = vec![
            ("file".to_owned(), self.file.clone()),
            ("sStart".to_owned(), text("sStart", self.s_start)),
            ("sEnd".to_owned(), text("sEnd", self.s_end)),
            (
                "orientation".to_owned(),
                self.orientation.as_str().to_owned(),
            ),
            ("mode".to_owned(), self.mode.as_str().to_owned()),
        ];
        if let Some(purpose) = self.purpose {
            attributes.push(("purpose".to_owned(), purpose.as_str().to_owned()));
        }
        for (name, value) in [
            ("sOffset", self.s_offset),
            ("tOffset", self.t_offset),
            ("xOffset", self.x_offset),
            ("yOffset", self.y_offset),
            ("zOffset", self.z_offset),
            ("zScale", self.z_scale),
            ("hOffset", self.h_offset),
        ] {
            if let Some(value) = value {
                attributes.push((name.to_owned(), text(name, value)));
            }
        }
        attributes
    }

    pub fn with_attribute_text(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.attribute_texts.push((name.into(), value.into()));
        self
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("CRG");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[expect(
    clippy::large_enum_variant,
    reason = "schema variants stay inline to preserve the public model API"
)]
#[derive(Debug, Clone, PartialEq)]
pub enum RoadObjectKind {
    Object(RoadObject),
    Reference(ObjectReference),
    Tunnel(Tunnel),
}

impl RoadObjectKind {
    pub fn to_element(&self) -> Result<XmlElement, Error> {
        match self {
            Self::Object(object) => object.to_element(),
            Self::Reference(reference) => Ok(reference.to_element()),
            Self::Tunnel(tunnel) => Ok(tunnel.to_element()),
        }
    }

    pub fn ensure_id(&mut self, used: &mut HashSet<String>) {
        let id = match self {
            Self::Object(object) => object.id_mut(),
            Self::Reference(_) | Self::Tunnel(_) => return,
        };
        if id.as_ref().is_none_or(|value| used.contains(value)) {
            let mut next = 0;
            while used.contains(&next.to_string()) {
                next += 1;
            }
            *id = Some(next.to_string());
        }
        if let Some(value) = id.as_ref() {
            used.insert(value.clone());
        }
    }
}

#[expect(
    clippy::large_enum_variant,
    reason = "schema variants stay inline to preserve the public model API"
)]
#[derive(Debug, Clone, PartialEq)]
pub enum RoadSignalKind {
    Signal(Signal),
    Reference(SignalReference),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadsideObjectOptions {
    pub repeat_distance: f64,
    pub s_offset: f64,
    pub t_offset: f64,
    pub side: RoadSide,
    pub width_start: Option<f64>,
    pub width_end: Option<f64>,
    pub length_start: Option<f64>,
    pub length_end: Option<f64>,
    pub radius_start: Option<f64>,
    pub radius_end: Option<f64>,
}

impl RoadsideObjectOptions {
    pub fn new(repeat_distance: f64) -> Self {
        Self {
            repeat_distance,
            s_offset: 0.0,
            t_offset: 0.0,
            side: RoadSide::Both,
            width_start: None,
            width_end: None,
            length_start: None,
            length_end: None,
            radius_start: None,
            radius_end: None,
        }
    }
}

impl RoadSignalKind {
    pub fn to_element(&self) -> Result<XmlElement, Error> {
        match self {
            Self::Signal(signal) => signal.to_element(),
            Self::Reference(reference) => Ok(reference.to_element()),
        }
    }

    pub fn ensure_id(&mut self, used: &mut HashSet<String>) {
        let id = match self {
            Self::Signal(signal) => signal.id_mut(),
            Self::Reference(reference) => reference.id_mut(),
        };
        if id.as_ref().is_none_or(|value| used.contains(value)) {
            let mut next = 0;
            while used.contains(&next.to_string()) {
                next += 1;
            }
            *id = Some(next.to_string());
        }
        if let Some(value) = id.as_ref() {
            used.insert(value.clone());
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadTypeEntry {
    road_type: RoadType,
    s: f64,
    country: Option<String>,
    speed: Option<String>,
    speed_unit: String,
    base: XodrBase,
}

impl RoadTypeEntry {
    pub fn new(road_type: RoadType, s: f64, country: Option<String>) -> Self {
        Self {
            road_type,
            s,
            country,
            speed: None,
            speed_unit: "m/s".to_owned(),
            base: XodrBase::new(),
        }
    }

    pub fn with_speed(mut self, speed: f64, speed_unit: impl Into<String>) -> Result<Self, Error> {
        self.speed = Some(float_string(speed));
        self.set_speed_unit(speed_unit)?;
        Ok(self)
    }

    pub fn with_speed_text(
        mut self,
        speed: impl Into<String>,
        speed_unit: impl Into<String>,
    ) -> Result<Self, Error> {
        let speed = speed.into();
        if !matches!(speed.as_str(), "no limit" | "undefined") {
            return Err(Error::validation(format!(
                "speed can only be numerical or \"no limit\" and \"undefined\", not: {speed}"
            )));
        }
        self.speed = Some(speed);
        self.set_speed_unit(speed_unit)?;
        Ok(self)
    }

    fn set_speed_unit(&mut self, unit: impl Into<String>) -> Result<(), Error> {
        let unit = unit.into();
        let unit = if unit == "kph" {
            "km/h".to_owned()
        } else {
            unit
        };
        if !matches!(unit.as_str(), "m/s" | "mph" | "km/h") {
            return Err(Error::validation(format!(
                "speed_unit can only be m/s, mph, or km/h, not: {unit}"
            )));
        }
        self.speed_unit = unit;
        Ok(())
    }

    pub fn road_type(&self) -> RoadType {
        self.road_type
    }

    pub fn s(&self) -> f64 {
        self.s
    }

    pub fn country(&self) -> Option<&str> {
        self.country.as_deref()
    }

    pub fn speed(&self) -> Option<&str> {
        self.speed.as_deref()
    }

    pub fn speed_unit(&self) -> &str {
        &self.speed_unit
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("s".to_owned(), float_string(self.s)),
            ("type".to_owned(), self.road_type.as_str().to_owned()),
        ];
        if let Some(country) = &self.country {
            attributes.push(("country".to_owned(), country.clone()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("type");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if let Some(speed) = &self.speed {
            element.add_child(
                XmlElement::new("speed")
                    .attr("max", speed.clone())
                    .attr("unit", self.speed_unit.clone()),
            );
        }
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    id: i32,
    planview: PlanView,
    lanes: Lanes,
    pub(crate) adjustable_planview: Option<super::geometry::AdjustablePlanview>,
    temporary_lanes: Option<Lanes>,
    crg_surfaces: Vec<Crg>,
    road_type: i32,
    name: Option<String>,
    rule: TrafficRule,
    length_text: Option<String>,
    links: super::links::Links,
    successor: Option<Link>,
    predecessor: Option<Link>,
    neighbor_count: usize,
    lane_offset_suc: HashMap<String, i32>,
    lane_offset_pred: HashMap<String, i32>,
    succ_direct_junction: HashMap<i32, i32>,
    pred_direct_junction: HashMap<i32, i32>,
    objects: Vec<RoadObjectKind>,
    signals: Vec<RoadSignalKind>,
    types: Vec<RoadTypeEntry>,
    elevation_profile: ElevationProfile,
    lateral_profile: LateralProfile,
    elevation_adjusted: bool,
    superelevation_adjusted: bool,
    shape_adjusted: bool,
    base: XodrBase,
}

impl Road {
    pub fn new(
        road_id: i32,
        planview: PlanView,
        lanes: Lanes,
        road_type: i32,
        name: Option<String>,
        rule: TrafficRule,
    ) -> Self {
        Self {
            id: road_id,
            planview,
            lanes,
            adjustable_planview: None,
            temporary_lanes: None,
            crg_surfaces: Vec::new(),
            road_type,
            name,
            rule,
            length_text: None,
            links: super::links::Links::new(),
            successor: None,
            predecessor: None,
            neighbor_count: 0,
            lane_offset_suc: HashMap::new(),
            lane_offset_pred: HashMap::new(),
            succ_direct_junction: HashMap::new(),
            pred_direct_junction: HashMap::new(),
            objects: Vec::new(),
            signals: Vec::new(),
            types: Vec::new(),
            elevation_profile: ElevationProfile::new(),
            lateral_profile: LateralProfile::new(),
            elevation_adjusted: false,
            superelevation_adjusted: false,
            shape_adjusted: false,
            base: XodrBase::new(),
        }
    }

    pub fn with_adjustable_planview(
        road_id: i32,
        adjustable: super::geometry::AdjustablePlanview,
        lanes: Lanes,
        road_type: i32,
        name: Option<String>,
        rule: TrafficRule,
    ) -> Self {
        let mut road = Self::new(road_id, PlanView::new(), lanes, road_type, name, rule);
        road.adjustable_planview = Some(adjustable);
        road
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn rule(&self) -> TrafficRule {
        self.rule
    }

    pub fn set_name(&mut self, name: Option<impl Into<String>>) {
        self.name = name.map(Into::into);
    }

    pub fn set_rule(&mut self, rule: TrafficRule) {
        self.rule = rule;
    }

    pub fn set_length_text(&mut self, length_text: Option<String>) {
        self.length_text = length_text;
    }

    pub fn road_type(&self) -> i32 {
        self.road_type
    }

    pub fn planview(&self) -> &PlanView {
        &self.planview
    }

    pub fn planview_mut(&mut self) -> &mut PlanView {
        &mut self.planview
    }

    pub fn is_adjustable_planview(&self) -> bool {
        self.adjustable_planview.is_some()
    }

    pub fn adjustable_planview(&self) -> Option<&super::geometry::AdjustablePlanview> {
        self.adjustable_planview.as_ref()
    }

    pub fn lanes(&self) -> &Lanes {
        &self.lanes
    }

    pub fn lanes_mut(&mut self) -> &mut Lanes {
        &mut self.lanes
    }

    pub fn temporary_lanes(&self) -> Option<&Lanes> {
        self.temporary_lanes.as_ref()
    }

    pub fn elevation_profile(&self) -> &ElevationProfile {
        &self.elevation_profile
    }

    pub fn elevation_profile_mut(&mut self) -> &mut ElevationProfile {
        &mut self.elevation_profile
    }

    pub fn lateral_profile(&self) -> &LateralProfile {
        &self.lateral_profile
    }

    pub fn lateral_profile_mut(&mut self) -> &mut LateralProfile {
        &mut self.lateral_profile
    }

    pub fn successor(&self) -> Option<&Link> {
        self.successor.as_ref()
    }

    pub fn predecessor(&self) -> Option<&Link> {
        self.predecessor.as_ref()
    }

    pub fn links(&self) -> &super::links::Links {
        &self.links
    }

    pub fn links_mut(&mut self) -> &mut super::links::Links {
        &mut self.links
    }

    pub fn objects(&self) -> &[RoadObjectKind] {
        &self.objects
    }

    pub fn objects_mut(&mut self) -> &mut Vec<RoadObjectKind> {
        &mut self.objects
    }

    pub fn signals(&self) -> &[RoadSignalKind] {
        &self.signals
    }

    pub fn signals_mut(&mut self) -> &mut Vec<RoadSignalKind> {
        &mut self.signals
    }

    pub fn types(&self) -> &[RoadTypeEntry] {
        &self.types
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn add_crg(&mut self, crg: Crg) -> &mut Self {
        self.crg_surfaces.push(crg);
        self
    }

    pub fn add_temporary_lanes(&mut self, lanes: Lanes) -> Result<&mut Self, Error> {
        if self.lanes.layer() == Some(LaneLayer::Temporary) {
            return Err(Error::validation(
                "The primary lane layer cannot be temporary",
            ));
        }
        if lanes.layer() != Some(LaneLayer::Temporary) {
            return Err(Error::validation(
                "The additional lane layer must be temporary",
            ));
        }
        if self.temporary_lanes.is_some() {
            return Err(Error::validation(
                "Only one temporary lane layer is allowed",
            ));
        }
        self.temporary_lanes = Some(lanes);
        Ok(self)
    }

    pub fn is_adjusted(&self, domain: &str) -> Result<bool, Error> {
        match domain {
            "planview" => Ok(self.planview.adjusted),
            "elevation" => Ok(self.elevation_adjusted),
            "superelevation" => Ok(self.superelevation_adjusted),
            "shape" => Ok(self.shape_adjusted),
            "roadmarks" => Ok(self.lanes.roadmarks_adjusted),
            _ => Err(Error::validation(format!(
                "domain can only be: geometry, elevation, superelevation, or shape , not {domain}"
            ))),
        }
    }

    pub fn add_successor(
        &mut self,
        element_type: ElementType,
        element_id: impl ToString,
        contact_point: Option<ContactPoint>,
        lane_offset: i32,
    ) -> Result<&mut Self, Error> {
        if self.successor.is_some() {
            return Err(Error::validation("only one successor is allowed"));
        }
        let element_id = element_id.to_string();
        let mut link = Link::new("successor", element_id.clone()).with_element_type(element_type);
        if let Some(contact_point) = contact_point {
            link = link.with_contact_point(contact_point);
        }
        self.successor = Some(link.clone());
        self.links.add_link(link);
        self.lane_offset_suc.insert(element_id, lane_offset);
        Ok(self)
    }

    pub fn add_predecessor(
        &mut self,
        element_type: ElementType,
        element_id: impl ToString,
        contact_point: Option<ContactPoint>,
        lane_offset: i32,
    ) -> Result<&mut Self, Error> {
        if self.predecessor.is_some() {
            return Err(Error::validation("only one predecessor is allowed"));
        }
        let element_id = element_id.to_string();
        let mut link = Link::new("predecessor", element_id.clone()).with_element_type(element_type);
        if let Some(contact_point) = contact_point {
            link = link.with_contact_point(contact_point);
        }
        self.predecessor = Some(link.clone());
        self.links.add_link(link);
        self.lane_offset_pred.insert(element_id, lane_offset);
        Ok(self)
    }

    pub fn add_neighbor(
        &mut self,
        element_type: ElementType,
        element_id: impl ToString,
        direction: Direction,
    ) -> Result<&mut Self, Error> {
        if self.neighbor_count > 1 {
            return Err(Error::validation("only two neighbors are allowed"));
        }
        let link = Link::new("neighbor", element_id.to_string())
            .with_element_type(element_type)
            .with_direction(direction);
        self.links.add_link(link);
        self.neighbor_count += 1;
        Ok(self)
    }

    pub fn add_elevation(&mut self, s: f64, a: f64, b: f64, c: f64, d: f64) -> &mut Self {
        self.elevation_profile
            .add_elevation(Poly3Profile::elevation(s, a, b, c, d));
        self.elevation_adjusted = true;
        self
    }

    pub fn add_superelevation(
        &mut self,
        s: f64,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
    ) -> Result<&mut Self, Error> {
        self.lateral_profile
            .add_superelevation(Poly3Profile::superelevation(s, a, b, c, d))?;
        self.superelevation_adjusted = true;
        Ok(self)
    }

    pub fn add_shape(
        &mut self,
        s: f64,
        t: f64,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
    ) -> Result<&mut Self, Error> {
        self.lateral_profile
            .add_shape(Poly3Profile::shape(s, t, a, b, c, d))?;
        self.shape_adjusted = true;
        Ok(self)
    }

    pub fn add_object(&mut self, object: RoadObjectKind) -> &mut Self {
        let mut used: HashSet<String> = self
            .objects
            .iter()
            .filter_map(|item| match item {
                RoadObjectKind::Object(object) => object.id().map(str::to_owned),
                _ => None,
            })
            .collect();
        let mut object = object;
        object.ensure_id(&mut used);
        self.objects.push(object);
        self
    }

    pub fn add_tunnel(&mut self, tunnel: Tunnel) -> &mut Self {
        self.objects.push(RoadObjectKind::Tunnel(tunnel));
        self
    }

    pub fn add_object_roadside(
        &mut self,
        prototype: RoadObject,
        repeat_distance: f64,
        s_offset: f64,
        t_offset: f64,
        side: RoadSide,
    ) -> Result<&mut Self, Error> {
        let mut options = RoadsideObjectOptions::new(repeat_distance);
        options.s_offset = s_offset;
        options.t_offset = t_offset;
        options.side = side;
        self.add_object_roadside_with_options(prototype, options)
    }

    pub fn add_object_roadside_with_options(
        &mut self,
        prototype: RoadObject,
        options: RoadsideObjectOptions,
    ) -> Result<&mut Self, Error> {
        if !self.planview.adjusted {
            return Err(Error::named_exception(
                "RoadsAndLanesNotAdjusted",
                "Could not add roadside object because roads and lanes need to be adjusted first. \
                 Consider calling 'adjust_roads_and_lanes()'.",
            ));
        }
        let sections = self.lanes.lane_sections();
        if sections.is_empty() {
            return Err(Error::named_exception(
                "IndexError",
                "list index out of range",
            ));
        }
        let section_count = sections.len();
        let total_length = self.planview.get_total_length();
        let section_lengths: Vec<f64> = sections
            .iter()
            .enumerate()
            .map(|(index, section)| {
                let end = sections
                    .get(index + 1)
                    .map(LaneSection::s)
                    .unwrap_or(total_length);
                end - section.s()
            })
            .collect();
        let section_s: Vec<f64> = sections.iter().map(LaneSection::s).collect();
        let side_widths = |left: bool| -> Vec<f64> {
            sections
                .iter()
                .map(|section| {
                    let lanes = if left {
                        section.left_lanes()
                    } else {
                        section.right_lanes()
                    };
                    lanes
                        .iter()
                        .filter_map(|lane| lane.widths().first())
                        .map(|width| width.get_width(width.soffset()))
                        .sum()
                })
                .collect()
        };
        let left_widths = side_widths(true);
        let right_widths = side_widths(false);
        let mut sides = Vec::new();
        if options.side != RoadSide::Right {
            sides.push((RoadSide::Left, 1.0));
        }
        if options.side != RoadSide::Left {
            sides.push((RoadSide::Right, -1.0));
        }
        for (road_side, heading_factor) in sides {
            let widths = if road_side == RoadSide::Left {
                &left_widths
            } else {
                &right_widths
            };
            let t = (widths[0] + options.t_offset) * heading_factor;
            let heading = std::f64::consts::PI * (1.0 + heading_factor) / 2.0;
            let mut object = prototype.clone();
            object.set_pose(options.s_offset, t, heading);

            let mut repeat_lengths = vec![section_lengths[0] - options.s_offset];
            let mut repeat_s = vec![options.s_offset];
            let mut repeat_t = vec![(widths[0] + options.t_offset) * heading_factor];
            for index in 1..section_count {
                if widths[index] != widths[index - 1] {
                    repeat_lengths.push(section_lengths[index]);
                    repeat_s.push(section_s[index]);
                    repeat_t.push((widths[index] + options.t_offset) * heading_factor);
                } else {
                    // INFALLIBLE: the first repeat record is created before this loop.
                    *repeat_lengths
                        .last_mut()
                        .expect("the first repeat record always exists") += section_lengths[index];
                }
            }
            for ((repeat_length, repeat_s), repeat_t) in
                repeat_lengths.into_iter().zip(repeat_s).zip(repeat_t)
            {
                if repeat_length < 0.0 {
                    return Err(Error::validation(format!(
                        "Calculated negative value for s-coordinate of roadside object with \
                         name '{}'. Ensure using sOffset < length of road.",
                        prototype.name().unwrap_or("None")
                    )));
                }
                let repeat = ObjectRepeat::new(
                    repeat_length,
                    options.repeat_distance,
                    repeat_s,
                    repeat_t,
                    prototype.height(),
                    prototype.z_offset(),
                )
                .with_widths(options.width_start, options.width_end)
                .with_lengths(options.length_start, options.length_end)
                .with_radii(options.radius_start, options.radius_end);
                object.add_repeat(repeat);
            }
            self.add_object(RoadObjectKind::Object(object));
        }
        Ok(self)
    }

    pub fn add_signal(&mut self, signal: RoadSignalKind) -> &mut Self {
        let mut used_signals = HashSet::new();
        let mut used_references = HashSet::new();
        for item in &self.signals {
            match item {
                RoadSignalKind::Signal(signal) => {
                    if let Some(id) = signal.id() {
                        used_signals.insert(id.to_owned());
                    }
                }
                RoadSignalKind::Reference(reference) => {
                    if let Some(id) = reference.id() {
                        used_references.insert(id.to_owned());
                    }
                }
            }
        }
        let mut signal = signal;
        if matches!(&signal, RoadSignalKind::Signal(_)) {
            signal.ensure_id(&mut used_signals);
        } else {
            signal.ensure_id(&mut used_references);
        }
        self.signals.push(signal);
        self
    }

    pub fn add_signal_reference(&mut self, reference: SignalReference) -> &mut Self {
        self.add_signal(RoadSignalKind::Reference(reference))
    }

    pub fn add_object_reference(&mut self, reference: ObjectReference) -> &mut Self {
        self.add_object(RoadObjectKind::Reference(reference))
    }

    pub fn add_type(&mut self, road_type: RoadTypeEntry) -> &mut Self {
        self.types.push(road_type);
        self
    }

    pub fn add_type_simple(
        &mut self,
        road_type: RoadType,
        s: f64,
        country: Option<impl Into<String>>,
    ) -> &mut Self {
        self.types
            .push(RoadTypeEntry::new(road_type, s, country.map(Into::into)));
        self
    }

    pub fn set_succ_direct_junction_offset(&mut self, road_id: i32, offset: i32) {
        self.succ_direct_junction.insert(road_id, offset);
    }

    pub fn set_pred_direct_junction_offset(&mut self, road_id: i32, offset: i32) {
        self.pred_direct_junction.insert(road_id, offset);
    }

    pub fn set_lane_offset_successor(&mut self, road_id: i32, offset: i32) {
        self.lane_offset_suc.insert(road_id.to_string(), offset);
    }

    pub fn set_lane_offset_predecessor(&mut self, road_id: i32, offset: i32) {
        self.lane_offset_pred.insert(road_id.to_string(), offset);
    }

    pub fn succ_direct_junction_offset(&self, road_id: i32) -> Option<i32> {
        self.succ_direct_junction.get(&road_id).copied()
    }

    pub fn pred_direct_junction_offset(&self, road_id: i32) -> Option<i32> {
        self.pred_direct_junction.get(&road_id).copied()
    }

    pub fn lane_offset_successor(&self, road_id: i32) -> Option<i32> {
        self.lane_offset_suc.get(&road_id.to_string()).copied()
    }

    pub fn lane_offset_predecessor(&self, road_id: i32) -> Option<i32> {
        self.lane_offset_pred.get(&road_id.to_string()).copied()
    }

    pub fn lane_offsets_successor(&self) -> &HashMap<String, i32> {
        &self.lane_offset_suc
    }

    pub fn lane_offsets_predecessor(&self) -> &HashMap<String, i32> {
        &self.lane_offset_pred
    }

    pub fn remove_lane_offset_successor(&mut self, road_id: &str) {
        self.lane_offset_suc.remove(road_id);
    }

    pub fn remove_lane_offset_predecessor(&mut self, road_id: &str) {
        self.lane_offset_pred.remove(road_id);
    }

    pub fn remove_succ_direct_junction(&mut self, road_id: i32) {
        self.succ_direct_junction.remove(&road_id);
    }

    pub fn remove_pred_direct_junction(&mut self, road_id: i32) {
        self.pred_direct_junction.remove(&road_id);
    }

    pub fn succ_direct_junctions(&self) -> &HashMap<i32, i32> {
        &self.succ_direct_junction
    }

    pub fn pred_direct_junctions(&self) -> &HashMap<i32, i32> {
        &self.pred_direct_junction
    }

    pub fn get_end_point(&self) -> (f64, f64, f64) {
        self.planview.end_pose()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(name) = &self.name
            && !name.is_empty()
        {
            attributes.push(("name".to_owned(), name.clone()));
        }
        attributes.push(("rule".to_owned(), self.rule.as_str().to_owned()));
        attributes.push(("id".to_owned(), self.id.to_string()));
        attributes.push(("junction".to_owned(), self.road_type.to_string()));
        attributes.push((
            "length".to_owned(),
            self.length_text
                .clone()
                .unwrap_or_else(|| float_string(self.planview.get_total_length())),
        ));
        attributes
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("road");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element.add_child(self.links.to_element());
        for road_type in &self.types {
            element.add_child(road_type.to_element());
        }
        element.add_child(self.planview.to_element());
        element.add_child(self.elevation_profile.to_element()?);
        element.add_child(self.lateral_profile.to_element()?);
        element.add_child(self.lanes.to_element()?);
        if let Some(temporary_lanes) = &self.temporary_lanes {
            element.add_child(temporary_lanes.to_element()?);
        }
        if !self.objects.is_empty() {
            let mut objects = XmlElement::new("objects");
            for object in &self.objects {
                objects.add_child(object.to_element()?);
            }
            element.add_child(objects);
        }
        if !self.signals.is_empty() {
            let mut signals = XmlElement::new("signals");
            for signal in &self.signals {
                signals.add_child(signal.to_element()?);
            }
            element.add_child(signals);
        }
        if !self.crg_surfaces.is_empty() {
            let mut surface = XmlElement::new("surface");
            for crg in &self.crg_surfaces {
                surface.add_child(crg.to_element());
            }
            element.add_child(surface);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone)]
pub struct OpenDrive {
    name: String,
    header: Header,
    roads: Vec<Road>,
    junctions: Vec<Junction>,
    warnings: Vec<String>,
    base: XodrBase,
}

#[derive(Debug)]
struct RoadLookup {
    by_id: HashMap<i32, usize>,
    by_type: HashMap<i32, Vec<usize>>,
    id_strings: Vec<String>,
    adjacency: Vec<Vec<usize>>,
}

impl RoadLookup {
    fn new(roads: &[Road]) -> Self {
        let mut by_id = HashMap::with_capacity(roads.len());
        let mut by_type: HashMap<i32, Vec<usize>> = HashMap::new();
        let mut id_strings = Vec::with_capacity(roads.len());
        for (index, road) in roads.iter().enumerate() {
            by_id.entry(road.id).or_insert(index);
            by_type.entry(road.road_type).or_default().push(index);
            id_strings.push(road.id.to_string());
        }

        let mut adjacency = vec![Vec::new(); roads.len()];
        for (index, road) in roads.iter().enumerate() {
            for link in [road.predecessor(), road.successor()].into_iter().flatten() {
                match link.element_type() {
                    Some(ElementType::Road) => {
                        if let Ok(road_id) = link.element_id().parse::<i32>()
                            && let Some(&neighbor) = by_id.get(&road_id)
                        {
                            Self::connect(&mut adjacency, index, neighbor);
                        }
                    }
                    Some(ElementType::Junction) => {
                        if let Ok(junction_id) = link.element_id().parse::<i32>()
                            && let Some(neighbors) = by_type.get(&junction_id)
                        {
                            for &neighbor in neighbors {
                                Self::connect(&mut adjacency, index, neighbor);
                            }
                        }
                    }
                    _ => {}
                }
            }
            for neighbor_id in road
                .succ_direct_junction
                .keys()
                .chain(road.pred_direct_junction.keys())
            {
                if let Some(&neighbor) = by_id.get(neighbor_id) {
                    Self::connect(&mut adjacency, index, neighbor);
                }
            }
        }
        for neighbors in &mut adjacency {
            neighbors.sort_unstable();
            neighbors.dedup();
        }

        Self {
            by_id,
            by_type,
            id_strings,
            adjacency,
        }
    }

    fn connect(adjacency: &mut [Vec<usize>], left: usize, right: usize) {
        if left == right {
            return;
        }
        adjacency[left].push(right);
        adjacency[right].push(left);
    }

    fn index(&self, id: i32) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    fn targets_road(&self, link: &Link, road_index: usize) -> bool {
        link.element_type() == Some(ElementType::Road)
            && link.element_id() == self.id_strings[road_index]
    }
}

impl PartialEq for OpenDrive {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.header == other.header
            && self.roads == other.roads
            && self.junctions == other.junctions
            && self.base == other.base
    }
}

impl OpenDrive {
    pub fn new(
        name: impl Into<String>,
        rev_major: impl Into<String>,
        rev_minor: impl Into<String>,
        geo_reference: Option<impl Into<String>>,
    ) -> Self {
        let name = name.into();
        let rev_major = rev_major.into();
        let rev_minor = rev_minor.into();
        Self {
            header: Header::new(name.clone(), rev_major, rev_minor, geo_reference),
            name,
            roads: Vec::new(),
            junctions: Vec::new(),
            warnings: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn header_mut(&mut self) -> &mut Header {
        &mut self.header
    }

    pub fn roads(&self) -> &[Road] {
        &self.roads
    }

    pub fn roads_mut(&mut self) -> &mut [Road] {
        &mut self.roads
    }

    pub fn road(&self, id: i32) -> Option<&Road> {
        self.roads.iter().find(|road| road.id == id)
    }

    pub fn road_mut(&mut self, id: i32) -> Option<&mut Road> {
        self.roads.iter_mut().find(|road| road.id == id)
    }

    pub fn junctions(&self) -> &[Junction] {
        &self.junctions
    }

    pub fn junctions_mut(&mut self) -> &mut [Junction] {
        &mut self.junctions
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn add_road(&mut self, mut road: Road) -> Result<&mut Self, Error> {
        if self.roads.iter().any(|existing| existing.id == road.id) {
            return Err(Error::named_exception(
                "IdAlreadyExists",
                format!("Road id {} has already been added. ", road.id),
            ));
        }
        if !road.objects.is_empty() {
            let mut object_ids: HashSet<String> = self
                .roads
                .iter()
                .flat_map(|road| road.objects.iter())
                .filter_map(|object| match object {
                    RoadObjectKind::Object(object) => object.id().map(str::to_owned),
                    _ => None,
                })
                .collect();
            for object in &mut road.objects {
                object.ensure_id(&mut object_ids);
            }
        }
        if !road.signals.is_empty() {
            let mut signal_ids = HashSet::new();
            let mut reference_ids = HashSet::new();
            for signal in self.roads.iter().flat_map(|road| road.signals.iter()) {
                match signal {
                    RoadSignalKind::Signal(signal) => {
                        if let Some(id) = signal.id() {
                            signal_ids.insert(id.to_owned());
                        }
                    }
                    RoadSignalKind::Reference(reference) => {
                        if let Some(id) = reference.id() {
                            reference_ids.insert(id.to_owned());
                        }
                    }
                }
            }
            for signal in &mut road.signals {
                if matches!(&*signal, RoadSignalKind::Signal(_)) {
                    signal.ensure_id(&mut signal_ids);
                } else {
                    signal.ensure_id(&mut reference_ids);
                }
            }
        }
        self.roads.push(road);
        Ok(self)
    }

    pub fn add_junction(&mut self, junction: Junction) -> Result<&mut Self, Error> {
        if self
            .junctions
            .iter()
            .any(|existing| existing.id() == junction.id())
        {
            return Err(Error::named_exception(
                "IdAlreadyExists",
                format!(
                    "Junction with id {} has already been added. ",
                    junction.id()
                ),
            ));
        }
        self.junctions.push(junction);
        Ok(self)
    }

    pub fn add_junction_creator<C: super::junction_creator::JunctionCreator>(
        &mut self,
        creator: &mut C,
    ) -> Result<&mut Self, Error> {
        creator.apply_to(self)?;
        Ok(self)
    }

    fn place_road_from_neighbor(
        &mut self,
        road_index: usize,
        neighbor_index: usize,
        lookup: &RoadLookup,
    ) -> bool {
        let mut common_junction_pose = None;
        let (from_end, neighbor_from_end, direct) = {
            let road = &self.roads[road_index];
            let neighbor = &self.roads[neighbor_index];
            let road_from_end_direct = road.succ_direct_junction.contains_key(&neighbor.id);
            let road_from_start_direct = road.pred_direct_junction.contains_key(&neighbor.id);
            let neighbor_from_end_direct = neighbor.succ_direct_junction.contains_key(&road.id);
            let neighbor_from_start_direct = neighbor.pred_direct_junction.contains_key(&road.id);
            if (road_from_start_direct || road_from_end_direct)
                && (neighbor_from_start_direct || neighbor_from_end_direct)
            {
                (road_from_end_direct, neighbor_from_end_direct, true)
            } else if let Some(link) = road
                .predecessor
                .as_ref()
                .filter(|link| lookup.targets_road(link, neighbor_index))
            {
                let Some(contact) = link.contact_point() else {
                    return false;
                };
                (false, contact == ContactPoint::End, false)
            } else if let Some(link) = road
                .successor
                .as_ref()
                .filter(|link| lookup.targets_road(link, neighbor_index))
            {
                let Some(contact) = link.contact_point() else {
                    return false;
                };
                (true, contact == ContactPoint::End, false)
            } else if let Some((from_end, _)) = [
                (false, road.predecessor.as_ref()),
                (true, road.successor.as_ref()),
            ]
            .into_iter()
            .find_map(|(from_end, link)| {
                let link = link?;
                if link.element_type() != Some(ElementType::Junction) {
                    return None;
                }
                let junction_id = link.element_id().parse::<i32>().ok()?;
                if neighbor.road_type != junction_id {
                    return None;
                }
                Some((from_end, junction_id))
            }) {
                let neighbor_from_end = neighbor
                    .successor
                    .as_ref()
                    .is_some_and(|link| lookup.targets_road(link, road_index));
                let neighbor_from_start = neighbor
                    .predecessor
                    .as_ref()
                    .is_some_and(|link| lookup.targets_road(link, road_index));
                if !neighbor_from_end && !neighbor_from_start {
                    return false;
                }
                if let Some((x, y, heading)) = self.neighbor_pose_from_main(
                    neighbor.id,
                    road.id,
                    neighbor_from_end,
                    from_end,
                    false,
                    lookup,
                ) {
                    common_junction_pose = Some((x, y, heading, from_end));
                }
                (from_end, neighbor_from_end, false)
            } else {
                return false;
            }
        };

        if let Some((x, y, heading, from_end)) = common_junction_pose {
            self.roads[road_index]
                .planview
                .set_start_point(x, y, heading);
            self.roads[road_index].planview.adjust_geometries(from_end);
            return true;
        }

        let (x, y, heading) = {
            let road = &self.roads[road_index];
            let neighbor = &self.roads[neighbor_index];
            let (source_x, source_y, source_h) = if neighbor_from_end {
                neighbor.planview.end_pose()
            } else {
                neighbor.planview.start_pose()
            };
            let present_h = if neighbor_from_end {
                wrap_pi(source_h)
            } else {
                wrap_pi(source_h + std::f64::consts::PI)
            };
            let lateral =
                connection_lateral_offset(road, neighbor, from_end, neighbor_from_end, direct);
            let offset_sign = if direct || from_end { -1.0 } else { 1.0 };
            let shift = offset_sign * lateral;
            (
                source_x - shift * present_h.sin(),
                source_y + shift * present_h.cos(),
                present_h,
            )
        };
        self.roads[road_index]
            .planview
            .set_start_point(x, y, heading);
        self.roads[road_index].planview.adjust_geometries(from_end);
        true
    }

    fn fit_adjustable_planview(&mut self, road_index: usize, lookup: &RoadLookup) -> bool {
        let adjustable_settings = self.roads[road_index].adjustable_planview.clone();
        let Some(adjustable_settings) = adjustable_settings else {
            return false;
        };

        let fitted = {
            let road = &self.roads[road_index];
            let side_candidates = |from_end: bool| {
                let mut candidates = Vec::new();
                let link = if from_end {
                    road.successor.as_ref()
                } else {
                    road.predecessor.as_ref()
                };
                if let Some(link) = link
                    && link.element_type() == Some(ElementType::Road)
                    && let Ok(id) = link.element_id().parse::<i32>()
                {
                    candidates.push((id, link.contact_point(), false, false));
                }
                let direct = if from_end {
                    &road.succ_direct_junction
                } else {
                    &road.pred_direct_junction
                };
                for id in direct.keys() {
                    let neighbor_from_end = lookup.index(*id).is_some_and(|neighbor_index| {
                        self.roads[neighbor_index]
                            .succ_direct_junction
                            .contains_key(&road.id)
                    });
                    candidates.push((
                        *id,
                        if neighbor_from_end {
                            Some(ContactPoint::End)
                        } else {
                            Some(ContactPoint::Start)
                        },
                        true,
                        false,
                    ));
                }
                if let Some(link) = link
                    && link.element_type() == Some(ElementType::Junction)
                    && let Ok(junction_id) = link.element_id().parse::<i32>()
                    && let Some((neighbor_id, neighbor_from_end)) =
                        lookup.by_type.get(&junction_id).and_then(|candidates| {
                            candidates.iter().find_map(|&candidate_index| {
                                let candidate = &self.roads[candidate_index];
                                if candidate.id == road.id
                                    || candidate.road_type != junction_id
                                    || !candidate.planview.adjusted
                                {
                                    return None;
                                }
                                let from_end =
                                    candidate.successor.as_ref().is_some_and(|candidate_link| {
                                        lookup.targets_road(candidate_link, road_index)
                                    });
                                let from_start =
                                    candidate
                                        .predecessor
                                        .as_ref()
                                        .is_some_and(|candidate_link| {
                                            lookup.targets_road(candidate_link, road_index)
                                        });
                                (from_end || from_start).then_some((candidate.id, from_end))
                            })
                        })
                {
                    candidates.push((
                        neighbor_id,
                        Some(if neighbor_from_end {
                            ContactPoint::End
                        } else {
                            ContactPoint::Start
                        }),
                        false,
                        true,
                    ));
                }
                candidates
            };
            let source_pose = |from_end: bool,
                               neighbor_id: i32,
                               neighbor_contact: Option<ContactPoint>,
                               direct: bool,
                               common_junction: bool| {
                if common_junction {
                    let main_from_end = neighbor_contact == Some(ContactPoint::End);
                    let (x, y, h) = self.neighbor_pose_from_main(
                        neighbor_id,
                        road.id,
                        main_from_end,
                        from_end,
                        false,
                        lookup,
                    )?;
                    Some((
                        x,
                        y,
                        if from_end {
                            wrap_pi(h + std::f64::consts::PI)
                        } else {
                            h
                        },
                    ))
                } else if direct {
                    let (x, y, h) = self.connection_pose_for(
                        road,
                        neighbor_id,
                        from_end,
                        neighbor_contact != Some(ContactPoint::Start),
                        true,
                        lookup,
                    )?;
                    Some((
                        x,
                        y,
                        if from_end {
                            wrap_pi(h + std::f64::consts::PI)
                        } else {
                            h
                        },
                    ))
                } else {
                    let neighbor_from_end = neighbor_contact != Some(ContactPoint::Start);
                    let neighbor = lookup
                        .index(neighbor_id)
                        .and_then(|index| self.roads.get(index))?;
                    if !neighbor.planview.adjusted {
                        return None;
                    }
                    let (x, y, h) = if neighbor_from_end {
                        neighbor.planview.end_pose()
                    } else {
                        neighbor.planview.start_pose()
                    };
                    Some((
                        x,
                        y,
                        if from_end == neighbor_from_end {
                            wrap_pi(h - std::f64::consts::PI)
                        } else {
                            h
                        },
                    ))
                }
            };
            let start_pose =
                side_candidates(false)
                    .into_iter()
                    .find_map(|(id, contact, direct, common)| {
                        source_pose(false, id, contact, direct, common)
                    });
            let end_pose =
                side_candidates(true)
                    .into_iter()
                    .find_map(|(id, contact, direct, common)| {
                        source_pose(true, id, contact, direct, common)
                    });
            let (Some(start), Some(end)) = (start_pose, end_pose) else {
                return false;
            };
            let mut planview = PlanView::with_start_point(start.0, start.1, start.2);
            let geometries = fit_clothoid_geometries_between(start, end).unwrap_or_else(|| {
                let length = ((end.0 - start.0).powi(2) + (end.1 - start.1).powi(2)).sqrt();
                vec![GeometryType::Line(Line::new(length))]
            });
            for geometry in geometries {
                let _ = planview.add_geometry(geometry, None);
            }
            planview.adjust_geometries(false);
            let total_length = planview.get_total_length();
            let has_definitions = adjustable_settings.left_lane_defs.is_some()
                || adjustable_settings.right_lane_defs.is_some();
            let inherited_lanes = if !has_definitions {
                self.inherited_adjustable_lanes(road, total_length, &adjustable_settings, lookup)
            } else {
                None
            };
            let generated_lanes = if has_definitions {
                create_lanes_merge_split(
                    adjustable_settings
                        .right_lane_defs
                        .clone()
                        .unwrap_or(LaneSide::Absent),
                    adjustable_settings
                        .left_lane_defs
                        .clone()
                        .unwrap_or(LaneSide::Absent),
                    total_length,
                    adjustable_settings.center_road_mark.clone(),
                    adjustable_settings.lane_width.unwrap_or(3.0),
                    adjustable_settings.lane_width_end,
                )
                .ok()
                .filter(|lanes| !lanes.lane_sections().is_empty())
            } else {
                None
            };
            (planview, generated_lanes, inherited_lanes)
        };

        let (planview, generated_lanes, inherited_lanes) = fitted;
        self.roads[road_index].planview = planview;
        self.roads[road_index].adjustable_planview = None;
        if let Some(lanes) = generated_lanes {
            self.roads[road_index].lanes = lanes;
        } else if let Some(lanes) = inherited_lanes {
            self.roads[road_index].lanes = lanes;
        }
        true
    }

    fn inherited_adjustable_lanes(
        &self,
        road: &Road,
        total_length: f64,
        settings: &super::geometry::AdjustablePlanview,
        lookup: &RoadLookup,
    ) -> Option<Lanes> {
        let predecessor_link = road.predecessor.as_ref()?;
        let successor_link = road.successor.as_ref()?;
        if predecessor_link.element_type() != Some(ElementType::Road)
            || successor_link.element_type() != Some(ElementType::Road)
        {
            return None;
        }
        let predecessor_id = predecessor_link.element_id().parse::<i32>().ok()?;
        let successor_id = successor_link.element_id().parse::<i32>().ok()?;
        let predecessor = lookup
            .index(predecessor_id)
            .and_then(|index| self.roads.get(index))?;
        let successor = lookup
            .index(successor_id)
            .and_then(|index| self.roads.get(index))?;
        let predecessor_from_end = predecessor_link.contact_point() == Some(ContactPoint::End);
        let successor_from_end = successor_link.contact_point() == Some(ContactPoint::End);

        let contact_widths = |neighbor: &Road, at_end: bool| {
            let section = if at_end {
                neighbor.lanes().lane_sections().last()?
            } else {
                neighbor.lanes().lane_sections().first()?
            };
            let local_s = if at_end {
                (neighbor.planview().get_total_length() - section.s()).max(0.0)
            } else {
                0.0
            };
            let left: Vec<f64> = section
                .left_lanes()
                .iter()
                .map(|lane| lane.get_width(local_s))
                .collect();
            let right: Vec<f64> = section
                .right_lanes()
                .iter()
                .map(|lane| lane.get_width(local_s))
                .collect();
            Some((section.clone(), left, right))
        };
        let (predecessor_section, mut start_left, mut start_right) =
            contact_widths(predecessor, predecessor_from_end)?;
        let (_, mut end_left, mut end_right) = contact_widths(successor, successor_from_end)?;
        if !predecessor_from_end {
            std::mem::swap(&mut start_left, &mut start_right);
        }
        if successor_from_end {
            std::mem::swap(&mut end_left, &mut end_right);
        }
        let center_mark = settings.center_road_mark.clone().or_else(|| {
            predecessor_section
                .center_lane()
                .roadmarks()
                .first()
                .cloned()
        });
        let right = super::lane_def::LaneDef::new(
            0.0,
            total_length,
            start_right.len() as i32,
            end_right.len() as i32,
            None,
            start_right,
            end_right,
        );
        let left = super::lane_def::LaneDef::new(
            0.0,
            total_length,
            start_left.len() as i32,
            end_left.len() as i32,
            None,
            start_left,
            end_left,
        );
        create_lanes_merge_split(
            right,
            left,
            total_length,
            center_mark,
            settings.lane_width.unwrap_or(3.0),
            settings.lane_width_end,
        )
        .ok()
        .filter(|lanes| !lanes.lane_sections().is_empty())
    }

    fn connection_pose_for(
        &self,
        road: &Road,
        neighbor_id: i32,
        from_end: bool,
        neighbor_from_end: bool,
        direct: bool,
        lookup: &RoadLookup,
    ) -> Option<(f64, f64, f64)> {
        let neighbor = lookup
            .index(neighbor_id)
            .and_then(|index| self.roads.get(index))?;
        if !neighbor.planview.adjusted {
            return None;
        }
        let (x, y, h) = if neighbor_from_end {
            neighbor.planview.end_pose()
        } else {
            neighbor.planview.start_pose()
        };
        let present_h = if neighbor_from_end {
            wrap_pi(h)
        } else {
            wrap_pi(h + std::f64::consts::PI)
        };
        let lateral =
            connection_lateral_offset(road, neighbor, from_end, neighbor_from_end, direct);
        let offset_sign = if direct || from_end { -1.0 } else { 1.0 };
        let shift = offset_sign * lateral;
        let x = x - shift * present_h.sin();
        let y = y + shift * present_h.cos();
        Some((x, y, present_h))
    }

    fn neighbor_pose_from_main(
        &self,
        main_id: i32,
        neighbor_id: i32,
        main_from_end: bool,
        neighbor_from_end: bool,
        direct: bool,
        lookup: &RoadLookup,
    ) -> Option<(f64, f64, f64)> {
        let main = lookup
            .index(main_id)
            .and_then(|index| self.roads.get(index))?;
        if !main.planview.adjusted {
            return None;
        }
        let neighbor = lookup
            .index(neighbor_id)
            .and_then(|index| self.roads.get(index))?;
        let (x, y, h) = if main_from_end {
            main.planview.end_pose()
        } else {
            main.planview.start_pose()
        };
        let present_h = if main_from_end {
            wrap_pi(h)
        } else {
            wrap_pi(h + std::f64::consts::PI)
        };
        let lateral =
            connection_lateral_offset(main, neighbor, main_from_end, neighbor_from_end, direct);
        let offset_sign = if direct || main_from_end { -1.0 } else { 1.0 };
        let shift = offset_sign * lateral;
        let x = x - shift * present_h.sin();
        let y = y + shift * present_h.cos();
        Some((x, y, present_h))
    }

    fn fit_connecting_road(&mut self, road_index: usize, lookup: &RoadLookup) -> bool {
        let fitted = {
            let road = &self.roads[road_index];
            if road.road_type == -1 || road.planview.adjusted {
                return false;
            }
            let predecessor = road.predecessor.as_ref().and_then(|link| {
                if link.element_type() != Some(ElementType::Road) {
                    return None;
                }
                let id = link.element_id().parse::<i32>().ok()?;
                let neighbor_from_end = link.contact_point() == Some(ContactPoint::End);
                self.connection_pose_for(road, id, false, neighbor_from_end, false, lookup)
            });
            let successor = road.successor.as_ref().and_then(|link| {
                if link.element_type() != Some(ElementType::Road) {
                    return None;
                }
                let id = link.element_id().parse::<i32>().ok()?;
                let neighbor_from_end = link.contact_point() == Some(ContactPoint::End);
                self.connection_pose_for(road, id, true, neighbor_from_end, false, lookup)
            });
            let (main_from_end, mut planview) = if let Some(start) = predecessor {
                (false, PlanView::with_start_point(start.0, start.1, start.2))
            } else if successor.is_some() {
                (true, PlanView::default())
            } else {
                return false;
            };
            for geometry in road.planview.raw_geometries().iter().cloned() {
                let _ = planview.add_geometry(geometry, None);
            }
            if main_from_end {
                let Some(end) = successor else {
                    return false;
                };
                planview.set_start_point(end.0, end.1, end.2);
            }
            planview.adjust_geometries(main_from_end);
            planview
        };
        self.roads[road_index].planview = fitted;
        true
    }

    pub fn adjust_startpoints(&mut self) -> Result<(), Error> {
        self.warnings.clear();
        let lookup = RoadLookup::new(&self.roads);
        self.validate_link_consistency(&lookup)?;
        for road in &mut self.roads {
            if road.planview.fixed && !road.planview.adjusted {
                road.planview.adjust_geometries(false);
            }
        }
        if !self.roads.iter().any(|road| road.planview.adjusted)
            && let Some(index) = self
                .roads
                .iter()
                .position(|road| road.road_type == -1 && road.adjustable_planview.is_none())
        {
            self.roads[index].planview.adjust_geometries(false);
        }
        loop {
            let mut progress = 0;
            for index in 0..self.roads.len() {
                if self.roads[index].planview.adjusted {
                    continue;
                }
                if self.roads[index].is_adjustable_planview() {
                    if self.fit_adjustable_planview(index, &lookup) {
                        progress += 1;
                    }
                    continue;
                }
                if self.fit_connecting_road(index, &lookup) {
                    progress += 1;
                    continue;
                }
                let neighbors: Vec<usize> = lookup.adjacency[index]
                    .iter()
                    .copied()
                    .filter(|neighbor| {
                        *neighbor != index && self.roads[*neighbor].planview.adjusted
                    })
                    .collect();
                for neighbor in neighbors {
                    if self.place_road_from_neighbor(index, neighbor, &lookup) {
                        progress += 1;
                        break;
                    }
                }
            }
            if progress == 0 {
                break;
            }
        }
        if self.roads.iter().any(|road| !road.planview.adjusted) {
            return Err(Error::named_exception(
                "UndefinedRoadNetwork",
                "Roads are either missing successor, or predecessor to connect to the roads, \n \
                 if the roads are disconnected, please add a start position for one of the planviews.",
            ));
        }
        let mut linked_pairs = Vec::new();
        for (first, neighbors) in lookup.adjacency.iter().enumerate() {
            for &second in neighbors {
                if first < second {
                    linked_pairs.push((first, second));
                }
            }
        }
        linked_pairs.sort_unstable();
        linked_pairs.dedup();
        for (first, second) in linked_pairs {
            self.collect_pose_warnings(first, second, &lookup);
        }
        Ok(())
    }

    fn validate_link_consistency(&self, lookup: &RoadLookup) -> Result<(), Error> {
        for (main_index, main) in self.roads.iter().enumerate() {
            for (at_end, link) in [(false, main.predecessor()), (true, main.successor())] {
                let Some(link) = link else {
                    continue;
                };
                if link.element_type() != Some(ElementType::Road) {
                    continue;
                }
                let Ok(neighbor_id) = link.element_id().parse::<i32>() else {
                    continue;
                };
                let Some(neighbor_index) = lookup.index(neighbor_id) else {
                    continue;
                };
                let neighbor = &self.roads[neighbor_index];
                let back = match link.contact_point() {
                    Some(ContactPoint::Start) => neighbor.predecessor(),
                    Some(ContactPoint::End) => neighbor.successor(),
                    None => None,
                };
                let (back_type, back_id) = if main.road_type == -1 {
                    (ElementType::Road, lookup.id_strings[main_index].clone())
                } else {
                    (ElementType::Junction, main.road_type.to_string())
                };
                let links_back = |candidate: Option<&Link>| {
                    candidate.is_some_and(|candidate| {
                        candidate.element_type() == Some(back_type)
                            && candidate.element_id() == back_id.as_str()
                    })
                };
                if !links_back(neighbor.predecessor()) && !links_back(neighbor.successor()) {
                    return Err(Error::named_exception(
                        "UndefinedRoadNetwork",
                        format!(
                            "Road {} does not link back to road {}.",
                            neighbor.id, main.id
                        ),
                    ));
                }
                let main_end = if at_end {
                    ContactPoint::End
                } else {
                    ContactPoint::Start
                };
                let consistent = links_back(back)
                    && (main.road_type != -1
                        || back.and_then(Link::contact_point) == Some(main_end));
                if !consistent {
                    return Err(Error::named_exception(
                        "MixingDrivingDirection",
                        format!(
                            "road {} and road {} have a mismatch in connections, please check \
                             predecessors/successors and contact points.",
                            main.id, neighbor.id
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    fn collect_pose_warnings(&mut self, first: usize, second: usize, lookup: &RoadLookup) {
        for (main, neighbor) in [(first, second), (second, first)] {
            let main_road = &self.roads[main];
            let neighbor_road = &self.roads[neighbor];
            let successor = main_road.successor.as_ref().filter(|link| {
                link.element_type() == Some(ElementType::Road)
                    && link.element_id() == lookup.id_strings[neighbor].as_str()
            });
            let predecessor = main_road.predecessor.as_ref().filter(|link| {
                link.element_type() == Some(ElementType::Road)
                    && link.element_id() == lookup.id_strings[neighbor].as_str()
            });
            if successor.is_some() && predecessor.is_some() {
                continue;
            }
            let (link, main_from_end) = match (successor, predecessor) {
                (Some(link), _) => (link, true),
                (None, Some(link)) => (link, false),
                _ => continue,
            };
            let neighbor_from_end = link.contact_point() == Some(ContactPoint::End);
            let (main_x, main_y, main_h) = if main_from_end {
                main_road.planview.end_pose()
            } else {
                main_road.planview.start_pose()
            };
            let (other_x, other_y, other_h) = if neighbor_from_end {
                neighbor_road.planview.end_pose()
            } else {
                neighbor_road.planview.start_pose()
            };
            let direct = if main_from_end {
                main_road
                    .succ_direct_junction
                    .contains_key(&neighbor_road.id)
            } else {
                main_road
                    .pred_direct_junction
                    .contains_key(&neighbor_road.id)
            };
            let present_h = if neighbor_from_end {
                wrap_pi(other_h)
            } else {
                wrap_pi(other_h + std::f64::consts::PI)
            };
            let lateral = connection_lateral_offset(
                main_road,
                neighbor_road,
                main_from_end,
                neighbor_from_end,
                direct,
            );
            let offset_sign = if direct || main_from_end { -1.0 } else { 1.0 };
            let shift = offset_sign * lateral;
            let expected_x = other_x - shift * present_h.sin();
            let expected_y = other_y + shift * present_h.cos();
            let expected_h = wrap_pi(
                present_h
                    + if main_from_end {
                        std::f64::consts::PI
                    } else {
                        0.0
                    },
            );
            let distance = ((main_x - expected_x).powi(2) + (main_y - expected_y).powi(2)).sqrt();
            let mut heading_difference = (main_h - expected_h).abs() % (2.0 * std::f64::consts::PI);
            if heading_difference > std::f64::consts::PI {
                heading_difference = 2.0 * std::f64::consts::PI - heading_difference;
            }
            if distance > 1e-6 || heading_difference > 1e-6 {
                self.warnings.push(format!(
                    "Road {} ({}) and road {} ({}) are linked but do not meet: \
                     {} m apart, headings differ by {} rad.",
                    main_road.id,
                    if main_from_end { "end" } else { "start" },
                    neighbor_road.id,
                    if neighbor_from_end { "end" } else { "start" },
                    super::road_linkers::significant_string(distance, 4),
                    super::road_linkers::significant_string(heading_difference, 4)
                ));
                break;
            }
        }
    }

    pub fn adjust_roads_and_lanes(&mut self) -> Result<(), Error> {
        self.adjust_startpoints()?;
        for first in 0..self.roads.len() {
            for second in (first + 1)..self.roads.len() {
                let (left, right) = self.roads.split_at_mut(second);
                create_lane_links(&mut left[first], &mut right[0])?;
            }
        }
        Ok(())
    }

    pub fn adjust_elevations(&mut self) -> Result<(), Error> {
        if self.roads.iter().any(|road| !road.planview.adjusted) {
            return Err(Error::named_exception(
                "RoadsAndLanesNotAdjusted",
                "Cannot adjust elevations if geometries are not adjusted properly first. \
                 Consider calling 'adjust_roads_and_lanes()' first.",
            ));
        }
        self.adjust_profile_domain(true)?;
        self.adjust_profile_domain(false)?;
        Ok(())
    }

    fn adjust_profile_domain(&mut self, superelevation: bool) -> Result<(), Error> {
        let domain = if superelevation {
            "superelevation"
        } else {
            "elevation"
        };
        let any_adjusted = self
            .roads
            .iter()
            .any(|road| road.is_adjusted(domain).unwrap_or(false));
        if !any_adjusted {
            if superelevation || !self.roads.iter().any(|road| road.superelevation_adjusted) {
                return Ok(());
            }
            if !super::road_linkers::has_lateral_profile_offset(&self.roads) {
                return Ok(());
            }
            if let Some(index) = self.roads.iter().position(|road| road.road_type == -1) {
                self.roads[index].add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
            }
        }
        loop {
            let mut best: Option<(usize, i32)> = None;
            for index in 0..self.roads.len() {
                if superelevation
                    && self.roads[index]
                        .lateral_profile
                        .cross_section_surface()
                        .is_some()
                {
                    continue;
                }
                let connections = super::road_linkers::road_side_connections(&self.roads, index);
                let Some(priority) =
                    super::road_linkers::profile_priority(&self.roads[index], &connections, domain)
                else {
                    continue;
                };
                if best.is_none_or(|(_, best_priority)| priority < best_priority) {
                    best = Some((index, priority));
                    if priority == 1 {
                        break;
                    }
                }
            }
            let Some((index, _)) = best else {
                break;
            };
            let connections = super::road_linkers::road_side_connections(&self.roads, index);
            let mut road = self.roads[index].clone();
            let (adjusted, warnings) = super::road_linkers::adjust_profile_from_connections(
                &mut road,
                &connections,
                domain,
            )?;
            if !adjusted {
                break;
            }
            self.roads[index] = road;
            self.warnings.extend(warnings);
            self.warnings.extend(super::road_linkers::profile_warnings(
                &self.roads[index],
                &connections,
                domain,
                1e-6,
            )?);
        }
        let missing: Vec<i32> = self
            .roads
            .iter()
            .filter(|road| {
                !road.is_adjusted(domain).unwrap_or(false)
                    && !(superelevation && road.lateral_profile.cross_section_surface().is_some())
            })
            .map(Road::id)
            .collect();
        if !missing.is_empty() {
            self.warnings.push(format!(
                "Could not adjust the {domain} of roads {missing:?}: they are not connected to \
                 a road with a {domain}."
            ));
        }
        Ok(())
    }

    pub fn adjust_roadmarks(&mut self) -> Result<(), Error> {
        for road in &mut self.roads {
            if !road.planview.adjusted {
                return Err(Error::named_exception(
                    "RoadsAndLanesNotAdjusted",
                    "Cannot adjust roadmarks if geometries are not adjusted properly first. \
                     Consider calling 'adjust_roads_and_lanes()' first.",
                ));
            }
        }
        loop {
            let mut best: Option<(usize, i32)> = None;
            for index in 0..self.roads.len() {
                let connections = super::road_linkers::road_side_connections(&self.roads, index);
                let Some(priority) =
                    super::road_linkers::roadmark_priority(&self.roads[index], &connections)
                else {
                    continue;
                };
                if best.is_none_or(|(_, best_priority)| priority < best_priority) {
                    best = Some((index, priority));
                    if priority == 1 {
                        break;
                    }
                }
            }
            if let Some((index, _)) = best {
                let connections = super::road_linkers::road_side_connections(&self.roads, index);
                let mut road = self.roads[index].clone();
                let adjusted =
                    super::road_linkers::adjust_roadmarks_from_connections(&mut road, &connections);
                if !adjusted {
                    break;
                }
                self.roads[index] = road;
                self.warnings.extend(super::road_linkers::roadmark_warnings(
                    &self.roads[index],
                    &connections,
                    1e-6,
                ));
                continue;
            }
            let Some(index) = self
                .roads
                .iter()
                .position(|road| !road.lanes.roadmarks_adjusted && road.road_type == -1)
                .or_else(|| {
                    self.roads
                        .iter()
                        .position(|road| !road.lanes.roadmarks_adjusted)
                })
            else {
                break;
            };
            super::road_linkers::seed_roadmarks(&mut self.roads[index]);
        }
        Ok(())
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("OpenDRIVE");
        self.base.append_to(&mut element);
        element.add_child(self.header.to_element());
        for road in &self.roads {
            element.add_child(road.to_element()?);
        }
        for junction in &self.junctions {
            element.add_child(junction.to_element());
        }
        Ok(element)
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        self.to_element()?.to_xml()
    }

    pub fn to_document_xml(&self) -> Result<String, Error> {
        self.to_element()?.to_document_xml()
    }

    pub fn write_xml(
        &self,
        filename: Option<&Path>,
        prettyprint: bool,
        encoding: &str,
    ) -> Result<(), Error> {
        let default = format!("{}.xodr", self.name);
        let path = filename.unwrap_or_else(|| Path::new(&default));
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|error| {
                Error::validation(format!(
                    "could not create OpenDRIVE output directory: {error}"
                ))
            })?;
        }
        let document = if prettyprint {
            self.to_element()?.to_pretty_document_xml(encoding)?
        } else {
            if !encoding.eq_ignore_ascii_case("utf-8") && !encoding.eq_ignore_ascii_case("utf8") {
                return Err(Error::validation(format!(
                    "{encoding} is not a valid encoding option."
                )));
            }
            self.to_document_xml()?
        };
        std::fs::write(path, document)
            .map_err(|error| Error::validation(format!("could not write OpenDRIVE: {error}")))
    }
}

fn fit_clothoid_geometries_between(
    start: (f64, f64, f64),
    end: (f64, f64, f64),
) -> Option<Vec<GeometryType>> {
    if let Some(segments) =
        solve_g2_clothoids(start.0, start.1, start.2, 1e-9, end.0, end.1, end.2, 1e-9)
    {
        let geometries: Option<Vec<_>> = segments
            .into_iter()
            .map(|segment| {
                Spiral::new(
                    segment.start_curvature,
                    segment.end_curvature,
                    Some(segment.length),
                    None,
                    None,
                )
                .ok()
                .map(GeometryType::Spiral)
            })
            .collect();
        if geometries.is_some() {
            return geometries;
        }
    }
    fit_geometry_between(start, end).map(|geometry| vec![geometry])
}

fn fit_geometry_between(start: (f64, f64, f64), end: (f64, f64, f64)) -> Option<GeometryType> {
    let chord_x = end.0 - start.0;
    let chord_y = end.1 - start.1;
    let chord = (chord_x * chord_x + chord_y * chord_y).sqrt();
    if chord < 1e-12 {
        return None;
    }
    let p1 = (
        start.0 + start.2.cos() * chord / 3.0,
        start.1 + start.2.sin() * chord / 3.0,
    );
    let p2 = (
        end.0 - end.2.cos() * chord / 3.0,
        end.1 - end.2.sin() * chord / 3.0,
    );
    let to_local = |x: f64, y: f64| {
        let dx = x - start.0;
        let dy = y - start.1;
        (
            dx * start.2.cos() + dy * start.2.sin(),
            -dx * start.2.sin() + dy * start.2.cos(),
        )
    };
    let (_, _) = to_local(start.0, start.1);
    let (u1, v1) = to_local(p1.0, p1.1);
    let (u2, v2) = to_local(p2.0, p2.1);
    let (u3, v3) = to_local(end.0, end.1);
    let au = 0.0;
    let bu = 3.0 * u1;
    let cu = 3.0 * (u2 - 2.0 * u1);
    let du = u3 + 3.0 * (u1 - u2);
    let av = 0.0;
    let bv = 3.0 * v1;
    let cv = 3.0 * (v2 - 2.0 * v1);
    let dv = v3 + 3.0 * (v1 - v2);
    ParamPoly3::new(au, bu, cu, du, av, bv, cv, dv, "normalized", None)
        .ok()
        .map(GeometryType::ParamPoly3)
}

fn lateral_width_at_end(
    road: &Road,
    section_index: usize,
    left: bool,
    count: usize,
    from_end: bool,
) -> f64 {
    let Some(section) = road.lanes.lane_sections().get(section_index) else {
        return 0.0;
    };
    let lanes = if left {
        section.left_lanes()
    } else {
        section.right_lanes()
    };
    let local_s = if from_end {
        let total_length = road
            .adjustable_planview
            .as_ref()
            .and_then(|planview| planview.lanes_length)
            .unwrap_or_else(|| road.planview.get_total_length());
        total_length - section.s()
    } else {
        0.0
    };
    lanes
        .iter()
        .take(count)
        .map(|lane| lane.get_width(local_s))
        .sum()
}

pub fn connection_lateral_offset(
    main: &Road,
    neighbor: &Road,
    main_from_end: bool,
    neighbor_from_end: bool,
    direct_junction: bool,
) -> f64 {
    let head_on = main_from_end == neighbor_from_end;
    let main_section_index = if main_from_end {
        main.lanes.lane_sections().len().saturating_sub(1)
    } else {
        0
    };
    let neighbor_section_index = if neighbor_from_end {
        neighbor.lanes.lane_sections().len().saturating_sub(1)
    } else {
        0
    };
    if direct_junction {
        let offset = if main_from_end {
            main.succ_direct_junction.get(&neighbor.id)
        } else {
            main.pred_direct_junction.get(&neighbor.id)
        }
        .copied()
        .unwrap_or(0);
        if offset == 0 {
            return 0.0;
        }
        let sign = offset.signum();
        let neighbor_sign = if head_on { sign } else { -sign };
        let main_skipped_left = -sign > 0;
        let neighbor_skipped_left = -neighbor_sign > 0;
        let neighbor_matching_left = neighbor_sign > 0;
        let main_skipped_count = main
            .lanes
            .lane_sections()
            .get(main_section_index)
            .map(|section| {
                if main_skipped_left {
                    section.left_lanes().len()
                } else {
                    section.right_lanes().len()
                }
            })
            .unwrap_or(0);
        let neighbor_matching_count = neighbor
            .lanes
            .lane_sections()
            .get(neighbor_section_index)
            .map(|section| {
                if neighbor_matching_left {
                    section.left_lanes().len()
                } else {
                    section.right_lanes().len()
                }
            })
            .unwrap_or(0);
        let width = if main_skipped_count > neighbor_matching_count {
            lateral_width_at_end(
                main,
                main_section_index,
                main_skipped_left,
                offset.unsigned_abs() as usize,
                main_from_end,
            )
        } else {
            lateral_width_at_end(
                neighbor,
                neighbor_section_index,
                neighbor_skipped_left,
                offset.unsigned_abs() as usize,
                neighbor_from_end,
            )
        };
        let negative = if main_from_end { sign < 0 } else { sign > 0 };
        return if negative { -width.abs() } else { width.abs() };
    }
    if main.road_type == -1 {
        return 0.0;
    }
    let offset = if main_from_end {
        main.lane_offset_suc.get(&neighbor.id.to_string())
    } else {
        main.lane_offset_pred.get(&neighbor.id.to_string())
    }
    .copied()
    .unwrap_or(0);
    if offset == 0 {
        return 0.0;
    }
    let main_has_right_lanes = main
        .lanes
        .lane_sections()
        .get(main_section_index)
        .is_some_and(|section| !section.right_lanes().is_empty());
    let negative_left_lanes = head_on;
    let use_left = if offset < 0 {
        negative_left_lanes
    } else {
        !negative_left_lanes
    };
    let width = lateral_width_at_end(
        neighbor,
        neighbor_section_index,
        use_left,
        offset.unsigned_abs() as usize,
        neighbor_from_end,
    );
    if main_has_right_lanes {
        -width.abs()
    } else {
        width.abs()
    }
}

pub fn related_lanesection(
    road: &Road,
    connected: &Road,
) -> (Option<&'static str>, Option<i32>, Option<usize>) {
    if let Some(successor) = &road.successor
        && successor.element_type() == Some(ElementType::Road)
        && successor.element_id() == connected.id.to_string()
    {
        let sign = match successor.contact_point() {
            Some(ContactPoint::Start) => Some(1),
            Some(ContactPoint::End) => Some(-1),
            None => None,
        };
        return (
            Some("successor"),
            sign,
            road.lanes.lane_sections.len().checked_sub(1),
        );
    }
    if let Some(predecessor) = &road.predecessor
        && predecessor.element_type() == Some(ElementType::Road)
        && predecessor.element_id() == connected.id.to_string()
    {
        let sign = match predecessor.contact_point() {
            Some(ContactPoint::Start) => Some(-1),
            Some(ContactPoint::End) => Some(1),
            None => None,
        };
        return (
            Some("predecessor"),
            sign,
            if road.lanes.lane_sections.is_empty() {
                None
            } else {
                Some(0)
            },
        );
    }
    let last_section = road.lanes.lane_sections.len().checked_sub(1);
    let first_section = (!road.lanes.lane_sections.is_empty()).then_some(0);
    if road.predecessor.as_ref().is_some_and(|link| {
        connected.predecessor.as_ref().is_some_and(|other| {
            link.element_type() == Some(ElementType::Junction)
                && other.element_type() == Some(ElementType::Junction)
                && link.element_id() == other.element_id()
        })
    }) {
        return (Some("predecessor"), Some(-1), first_section);
    }
    if road.successor.as_ref().is_some_and(|link| {
        connected.predecessor.as_ref().is_some_and(|other| {
            link.element_type() == Some(ElementType::Junction)
                && other.element_type() == Some(ElementType::Junction)
                && link.element_id() == other.element_id()
        })
    }) {
        return (Some("successor"), Some(1), last_section);
    }
    if road.successor.as_ref().is_some_and(|link| {
        connected.successor.as_ref().is_some_and(|other| {
            link.element_type() == Some(ElementType::Junction)
                && other.element_type() == Some(ElementType::Junction)
                && link.element_id() == other.element_id()
        })
    }) {
        return (Some("successor"), Some(-1), last_section);
    }
    if road.predecessor.as_ref().is_some_and(|link| {
        connected.successor.as_ref().is_some_and(|other| {
            link.element_type() == Some(ElementType::Junction)
                && other.element_type() == Some(ElementType::Junction)
                && link.element_id() == other.element_id()
        })
    }) {
        return (Some("predecessor"), Some(1), first_section);
    }
    if connected.road_type != -1 {
        let connected_last = connected.lanes.lane_sections.len().checked_sub(1);
        let connected_first = (!connected.lanes.lane_sections.is_empty()).then_some(0);
        if let Some(predecessor) = &connected.predecessor
            && predecessor.element_id() == road.id.to_string()
        {
            return match predecessor.contact_point() {
                Some(ContactPoint::Start) => (None, Some(-1), connected_first),
                Some(ContactPoint::End) => (None, Some(1), connected_last),
                None => (None, None, None),
            };
        }
        if let Some(successor) = &connected.successor
            && successor.element_id() == road.id.to_string()
        {
            return match successor.contact_point() {
                Some(ContactPoint::Start) => (None, Some(1), connected_first),
                Some(ContactPoint::End) => (None, Some(-1), connected_last),
                None => (None, None, None),
            };
        }
    }
    (None, None, None)
}

pub fn are_roads_consecutive(first: &Road, second: &Road) -> bool {
    let Some(successor) = &first.successor else {
        return false;
    };
    let Some(predecessor) = &second.predecessor else {
        return false;
    };
    successor.element_type() == Some(ElementType::Road)
        && predecessor.element_type() == Some(ElementType::Road)
        && successor.element_id() == second.id.to_string()
        && predecessor.element_id() == first.id.to_string()
}

pub fn are_roads_connected(first: &Road, second: &Road) -> Option<&'static str> {
    if let (Some(first_link), Some(second_link)) = (&first.successor, &second.successor)
        && first_link.element_type() == Some(ElementType::Road)
        && second_link.element_type() == Some(ElementType::Road)
        && first_link.element_id() == second.id.to_string()
        && second_link.element_id() == first.id.to_string()
    {
        return Some("successor");
    }
    if let (Some(first_link), Some(second_link)) = (&first.predecessor, &second.predecessor)
        && first_link.element_type() == Some(ElementType::Road)
        && second_link.element_type() == Some(ElementType::Road)
        && first_link.element_id() == second.id.to_string()
        && second_link.element_id() == first.id.to_string()
    {
        return Some("predecessor");
    }
    None
}

fn create_links_connecting_road(connecting: &mut Road, road: &Road) -> Result<(), Error> {
    let (link_type, sign, connecting_section) = related_lanesection(connecting, road);
    let Some(link_type) = link_type else {
        return Ok(());
    };
    let Some(sign) = sign else {
        return Ok(());
    };
    let Some(connecting_section) = connecting_section else {
        return Ok(());
    };
    let (_, _, target_section) = related_lanesection(road, connecting);
    let Some(target_section) = target_section else {
        return Ok(());
    };
    let offset = if link_type == "predecessor" {
        connecting
            .lane_offset_pred
            .get(&road.id.to_string())
            .copied()
            .unwrap_or(0)
    } else {
        connecting
            .lane_offset_suc
            .get(&road.id.to_string())
            .copied()
            .unwrap_or(0)
    };
    let source_left: Vec<i32> = connecting
        .lanes
        .lane_sections()
        .get(target_section)
        .map(|section| {
            section
                .left_lanes()
                .iter()
                .filter_map(|lane| lane.lane_id())
                .collect()
        })
        .unwrap_or_default();
    let source_right: Vec<i32> = connecting
        .lanes
        .lane_sections()
        .get(target_section)
        .map(|section| {
            section
                .right_lanes()
                .iter()
                .filter_map(|lane| lane.lane_id())
                .collect()
        })
        .unwrap_or_default();
    let adjust_offset = |lane_id: i32| {
        if offset == 0 {
            lane_id
        } else if lane_id >= 0 {
            lane_id + offset.abs()
        } else {
            lane_id - offset.abs()
        }
    };
    let section = &mut connecting.lanes.lane_sections[connecting_section];
    for (index, lane_id) in source_left.into_iter().enumerate() {
        let target = adjust_offset(lane_id * sign);
        if let Some(lane) = section.left_lanes.get_mut(index) {
            lane.add_link(link_type, target, None);
        }
    }
    for (index, lane_id) in source_right.into_iter().enumerate() {
        let target = adjust_offset(lane_id * sign);
        if let Some(lane) = section.right_lanes.get_mut(index) {
            lane.add_link(link_type, target, None);
        }
    }
    Ok(())
}

fn create_links_roads(
    first: &mut Road,
    second: &mut Road,
    same_type: Option<&'static str>,
) -> Result<(), Error> {
    let Some(same_type) = same_type else {
        let (first_type, first_sign, first_section) = related_lanesection(first, second);
        let (second_type, _, second_section) = related_lanesection(second, first);
        let (
            Some(first_type),
            Some(first_sign),
            Some(first_section),
            Some(second_type),
            Some(second_section),
        ) = (
            first_type,
            first_sign,
            first_section,
            second_type,
            second_section,
        )
        else {
            return Ok(());
        };
        let first_left = first.lanes.lane_sections[first_section].left_lanes.len();
        let second_left = second.lanes.lane_sections[second_section].left_lanes.len();
        if first_left != second_left {
            return Err(Error::named_exception(
                "NotSameAmountOfLanesError",
                format!(
                    "Road {} and road {} does not have the same number of left lanes.",
                    first.id, second.id
                ),
            ));
        }
        let first_right = first.lanes.lane_sections[first_section].right_lanes.len();
        let second_right = second.lanes.lane_sections[second_section].right_lanes.len();
        if first_right != second_right {
            return Err(Error::named_exception(
                "NotSameAmountOfLanesError",
                format!(
                    "Road {} and road {} does not have the same number of right lanes.",
                    first.id, second.id
                ),
            ));
        }
        for index in 0..first_left {
            let link_id = first.lanes.lane_sections[first_section].left_lanes[index]
                .lane_id()
                .unwrap_or(index as i32 + 1)
                * first_sign;
            first.lanes.lane_sections[first_section].left_lanes[index]
                .add_link(first_type, link_id, None);
            second.lanes.lane_sections[second_section].left_lanes[index].add_link(
                second_type,
                link_id * first_sign,
                None,
            );
        }
        for index in 0..first_right {
            let link_id = first.lanes.lane_sections[first_section].right_lanes[index]
                .lane_id()
                .unwrap_or(-(index as i32 + 1));
            first.lanes.lane_sections[first_section].right_lanes[index]
                .add_link(first_type, link_id, None);
            second.lanes.lane_sections[second_section].right_lanes[index].add_link(
                second_type,
                link_id,
                None,
            );
        }
        return Ok(());
    };

    let section = if same_type == "successor" {
        first.lanes.lane_sections.len().saturating_sub(1)
    } else {
        0
    };
    if section >= first.lanes.lane_sections.len() || section >= second.lanes.lane_sections.len() {
        return Ok(());
    }
    let first_left = first.lanes.lane_sections[section].left_lanes.len();
    let second_right = second.lanes.lane_sections[section].right_lanes.len();
    if first_left != second_right {
        return Err(Error::named_exception(
            "NotSameAmountOfLanesError",
            format!(
                "Road {} and road {} does not have the same number of right and left lanes, \
                 to connect as {same_type}/{same_type}",
                first.id, second.id
            ),
        ));
    }
    for index in 0..first_left {
        let link_id = first.lanes.lane_sections[section].left_lanes[index]
            .lane_id()
            .unwrap_or(index as i32 + 1);
        first.lanes.lane_sections[section].left_lanes[index].add_link(same_type, -link_id, None);
        second.lanes.lane_sections[section].right_lanes[index].add_link(same_type, link_id, None);
    }
    let first_right = first.lanes.lane_sections[section].right_lanes.len();
    let second_left = second.lanes.lane_sections[section].left_lanes.len();
    if first_right != second_left {
        return Err(Error::named_exception(
            "NotSameAmountOfLanesError",
            format!(
                "Road {} and road {} does not have the same number of right and left lanes, \
                 to connect as {same_type}/{same_type}",
                first.id, second.id
            ),
        ));
    }
    for index in 0..first_right {
        let link_id = first.lanes.lane_sections[section].right_lanes[index]
            .lane_id()
            .unwrap_or(-(index as i32 + 1));
        first.lanes.lane_sections[section].right_lanes[index].add_link(same_type, -link_id, None);
        second.lanes.lane_sections[section].left_lanes[index].add_link(same_type, link_id, None);
    }
    Ok(())
}

pub fn create_lane_links(first: &mut Road, second: &mut Road) -> Result<(), Error> {
    if are_roads_consecutive(first, second) {
        create_links_roads(first, second, None)
    } else if are_roads_consecutive(second, first) {
        create_links_roads(second, first, None)
    } else if let Some(same_type) = are_roads_connected(first, second) {
        create_links_roads(first, second, Some(same_type))
    } else if first.road_type != -1 {
        create_links_connecting_road(first, second)
    } else if second.road_type != -1 {
        create_links_connecting_road(second, first)
    } else {
        Ok(())
    }
}

pub fn create_lane_links_from_ids(
    first: &mut Road,
    second: &mut Road,
    first_lane_ids: &[i32],
    second_lane_ids: &[i32],
) -> Result<(), Error> {
    if first_lane_ids.len() != second_lane_ids.len() {
        return Err(Error::named_exception(
            "GeneralIssueInputArguments",
            "Length of the lane ID lists is not the same.",
        ));
    }
    if first_lane_ids.contains(&0) || second_lane_ids.contains(&0) {
        return Err(Error::validation(
            "The center lane (ID 0) should not be linked.",
        ));
    }
    if first.road_type != -1 || second.road_type != -1 {
        return Err(Error::validation(
            "This API currently does not support linking with junction connecting roads.",
        ));
    }
    let (first_type, _, first_section) = related_lanesection(first, second);
    let (second_type, _, second_section) = related_lanesection(second, first);
    let (Some(first_type), Some(first_section), Some(second_type), Some(second_section)) =
        (first_type, first_section, second_type, second_section)
    else {
        return Err(Error::validation(format!(
            "Unable to create lane links for road with ID {} and road with ID {} due to non \
             reciprocal road successor/predecessor links.",
            first.id, second.id
        )));
    };
    for (first_id, second_id) in first_lane_ids.iter().zip(second_lane_ids) {
        let first_lanes = if *first_id > 0 {
            &mut first.lanes.lane_sections[first_section].left_lanes
        } else {
            &mut first.lanes.lane_sections[first_section].right_lanes
        };
        if let Some(lane) = first_lanes.get_mut(first_id.unsigned_abs() as usize - 1) {
            lane.add_link(first_type, *second_id, None);
        }
        let second_lanes = if *second_id > 0 {
            &mut second.lanes.lane_sections[second_section].left_lanes
        } else {
            &mut second.lanes.lane_sections[second_section].right_lanes
        };
        if let Some(lane) = second_lanes.get_mut(second_id.unsigned_abs() as usize - 1) {
            lane.add_link(second_type, *first_id, None);
        }
    }
    Ok(())
}

pub fn get_lane_sec_and_s_for_lane_calc(road: &Road, contact_point: ContactPoint) -> (isize, f64) {
    match contact_point {
        ContactPoint::Start => (0, 0.0),
        // Python indexes the end lane section with -1. Keep that sentinel:
        // callers use it directly as a slice index and it works even before
        // the plan view has been adjusted.
        ContactPoint::End => (-1, road.planview.get_total_length()),
    }
}
