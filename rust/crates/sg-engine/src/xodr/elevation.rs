use crate::error::Error;

use super::enumerations::{CrossSectionProfileType, StripMode};
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationType {
    Elevation,
    Superelevation,
    Shape,
}

impl ElevationType {
    pub fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "elevation" => Ok(Self::Elevation),
            "superelevation" => Ok(Self::Superelevation),
            "shape" => Ok(Self::Shape),
            value => Err(Error::validation(format!(
                "elevation_type can only be: elevation, superelevation, or shape, not {value}"
            ))),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elevation => "elevation",
            Self::Superelevation => "superelevation",
            Self::Shape => "shape",
        }
    }
}

/// Third-degree OpenDRIVE profile used for elevation, superelevation and shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Poly3Profile {
    s: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    t: Option<f64>,
    elevation_type: ElevationType,
}

impl Poly3Profile {
    pub fn new(
        s: f64,
        a: f64,
        b: f64,
        c: f64,
        d: f64,
        t: Option<f64>,
        elevation_type: ElevationType,
    ) -> Self {
        Self {
            s,
            a,
            b,
            c,
            d,
            t,
            elevation_type,
        }
    }

    pub fn elevation(s: f64, a: f64, b: f64, c: f64, d: f64) -> Self {
        Self::new(s, a, b, c, d, None, ElevationType::Elevation)
    }

    pub fn superelevation(s: f64, a: f64, b: f64, c: f64, d: f64) -> Self {
        Self::new(s, a, b, c, d, None, ElevationType::Superelevation)
    }

    pub fn shape(s: f64, t: f64, a: f64, b: f64, c: f64, d: f64) -> Self {
        Self::new(s, a, b, c, d, Some(t), ElevationType::Shape)
    }

    pub fn s(&self) -> f64 {
        self.s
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

    pub fn t(&self) -> Option<f64> {
        self.t
    }

    pub fn elevation_type(&self) -> ElevationType {
        self.elevation_type
    }

    pub fn set_elevation_type(&mut self, elevation_type: ElevationType) {
        self.elevation_type = elevation_type;
    }

    pub fn eval_at_s(&self, s: f64) -> Result<f64, Error> {
        if s < self.s {
            return Err(Error::validation(
                "When evaluating elevation, s must be larger than s_start.",
            ));
        }
        let ds = s - self.s;
        Ok(self.a + self.b * ds + self.c * ds * ds + self.d * ds * ds * ds)
    }

    pub fn eval_t_at_s(&self, s: f64, t: f64) -> Result<f64, Error> {
        match self.elevation_type {
            ElevationType::Elevation => self.eval_at_s(s),
            ElevationType::Superelevation => Ok(t * self.eval_at_s(s)?.tan()),
            ElevationType::Shape => Err(Error::validation(
                "t calculations for shape are not implemented yet.",
            )),
        }
    }

    pub fn eval_derivative_at_s(&self, s: f64) -> Result<f64, Error> {
        if s < self.s {
            return Err(Error::validation(
                "When evaluating elevation, s must be larger than s_start.",
            ));
        }
        let ds = s - self.s;
        Ok(self.b + 2.0 * self.c * ds + 3.0 * self.d * ds * ds)
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("s".to_owned(), float_string(self.s))];
        if let Some(t) = self.t {
            attributes.push(("t".to_owned(), float_string(t)));
        }
        attributes.extend([
            ("a".to_owned(), float_string(self.a)),
            ("b".to_owned(), float_string(self.b)),
            ("c".to_owned(), float_string(self.c)),
            ("d".to_owned(), float_string(self.d)),
        ]);
        attributes
    }

    pub fn to_element(&self, element_name: Option<&str>) -> Result<XmlElement, Error> {
        let name = element_name.unwrap_or(self.elevation_type.as_str());
        if name == "shape" && self.t.is_none() {
            return Err(Error::validation(
                "When shape is used, the t value has to be set.",
            ));
        }
        if name != "shape" && self.t.is_some() {
            return Err(Error::validation(
                "When shape is not used, the t value should not be set.",
            ));
        }
        let mut element = XmlElement::new(name);
        for (attribute, value) in self.attributes() {
            element.add_attr(attribute, value);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElevationProfile {
    elevations: Vec<Poly3Profile>,
    base: XodrBase,
}

impl ElevationProfile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_elevation(&mut self, elevation: Poly3Profile) -> &mut Self {
        self.elevations.push(elevation);
        self
    }

    pub fn elevations(&self) -> &[Poly3Profile] {
        &self.elevations
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    fn active_at(&self, s: f64) -> Result<&Poly3Profile, Error> {
        self.elevations
            .iter()
            .rev()
            .find(|profile| profile.s() <= s)
            .ok_or_else(|| Error::validation("No elevation profile is active at s"))
    }

    pub fn eval_at_s(&self, s: f64) -> Result<f64, Error> {
        self.active_at(s)?.eval_at_s(s)
    }

    pub fn eval_derivative_at_s(&self, s: f64) -> Result<f64, Error> {
        self.active_at(s)?.eval_derivative_at_s(s)
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("elevationProfile");
        self.base.append_to(&mut element);
        for profile in &self.elevations {
            element.add_child(profile.to_element(Some("elevation"))?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LateralProfile {
    superelevations: Vec<Poly3Profile>,
    shapes: Vec<Poly3Profile>,
    cross_section_surface: Option<CrossSectionSurface>,
    base: XodrBase,
}

impl LateralProfile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn add_superelevation(&mut self, profile: Poly3Profile) -> Result<&mut Self, Error> {
        if self.cross_section_surface.is_some() {
            return Err(Error::validation(
                "A cross section surface cannot be combined with superelevation",
            ));
        }
        self.superelevations.push(profile);
        Ok(self)
    }

    pub fn add_shape(&mut self, profile: Poly3Profile) -> Result<&mut Self, Error> {
        if self.cross_section_surface.is_some() {
            return Err(Error::validation(
                "A cross section surface cannot be combined with shape",
            ));
        }
        self.shapes.push(profile);
        Ok(self)
    }

    pub fn set_cross_section_surface(
        &mut self,
        surface: CrossSectionSurface,
    ) -> Result<&mut Self, Error> {
        if !self.superelevations.is_empty() || !self.shapes.is_empty() {
            return Err(Error::validation(
                "A cross section surface cannot be combined with shape or superelevation",
            ));
        }
        self.cross_section_surface = Some(surface);
        Ok(self)
    }

    pub fn superelevations(&self) -> &[Poly3Profile] {
        &self.superelevations
    }

    pub fn shapes(&self) -> &[Poly3Profile] {
        &self.shapes
    }

    pub fn cross_section_surface(&self) -> Option<&CrossSectionSurface> {
        self.cross_section_surface.as_ref()
    }

    fn active_superelevation(&self, s: f64) -> Option<&Poly3Profile> {
        self.superelevations
            .iter()
            .rev()
            .find(|profile| profile.s() <= s)
    }

    pub fn eval_superelevation_at_s(&self, s: f64) -> Result<f64, Error> {
        match self.active_superelevation(s) {
            Some(profile) => profile.eval_at_s(s),
            None => Ok(0.0),
        }
    }

    pub fn eval_t_superelevation_at_s(&self, s: f64, t: f64) -> Result<f64, Error> {
        match self.active_superelevation(s) {
            Some(profile) => profile.eval_t_at_s(s, t),
            None => Ok(0.0),
        }
    }

    pub fn eval_superelevation_derivative_at_s(&self, s: f64) -> Result<f64, Error> {
        match self.active_superelevation(s) {
            Some(profile) => profile.eval_derivative_at_s(s),
            None => Ok(0.0),
        }
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("lateralProfile");
        self.base.append_to(&mut element);
        for profile in &self.superelevations {
            element.add_child(profile.to_element(Some("superelevation"))?);
        }
        for profile in &self.shapes {
            element.add_child(profile.to_element(Some("shape"))?);
        }
        if let Some(surface) = &self.cross_section_surface {
            element.add_child(surface.to_element()?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSectionCoefficients {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    s: f64,
    a_text: Option<String>,
    b_text: Option<String>,
    c_text: Option<String>,
    d_text: Option<String>,
    s_text: Option<String>,
}

impl CrossSectionCoefficients {
    pub fn new(a: f64, b: f64, c: f64, d: f64, s: f64) -> Result<Self, Error> {
        if s < 0.0 {
            return Err(Error::validation("s must be non-negative"));
        }
        Ok(Self {
            a,
            b,
            c,
            d,
            s,
            a_text: None,
            b_text: None,
            c_text: None,
            d_text: None,
            s_text: None,
        })
    }

    pub fn with_attribute_texts(
        mut self,
        a: Option<String>,
        b: Option<String>,
        c: Option<String>,
        d: Option<String>,
        s: Option<String>,
    ) -> Self {
        self.a_text = a;
        self.b_text = b;
        self.c_text = c;
        self.d_text = d;
        self.s_text = s;
        self
    }

    pub fn s(&self) -> f64 {
        self.s
    }

    pub fn to_element(&self) -> XmlElement {
        XmlElement::new("coefficients")
            .attr(
                "a",
                self.a_text.clone().unwrap_or_else(|| float_string(self.a)),
            )
            .attr(
                "b",
                self.b_text.clone().unwrap_or_else(|| float_string(self.b)),
            )
            .attr(
                "c",
                self.c_text.clone().unwrap_or_else(|| float_string(self.c)),
            )
            .attr(
                "d",
                self.d_text.clone().unwrap_or_else(|| float_string(self.d)),
            )
            .attr(
                "s",
                self.s_text.clone().unwrap_or_else(|| float_string(self.s)),
            )
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "a".to_owned(),
                self.a_text.clone().unwrap_or_else(|| float_string(self.a)),
            ),
            (
                "b".to_owned(),
                self.b_text.clone().unwrap_or_else(|| float_string(self.b)),
            ),
            (
                "c".to_owned(),
                self.c_text.clone().unwrap_or_else(|| float_string(self.c)),
            ),
            (
                "d".to_owned(),
                self.d_text.clone().unwrap_or_else(|| float_string(self.d)),
            ),
            (
                "s".to_owned(),
                self.s_text.clone().unwrap_or_else(|| float_string(self.s)),
            ),
        ]
    }
}

fn sorted_coefficients(
    coefficients: &[CrossSectionCoefficients],
) -> Result<Vec<CrossSectionCoefficients>, Error> {
    let mut ordered = coefficients.to_vec();
    ordered.sort_by(|left, right| left.s.total_cmp(&right.s));
    if ordered.first().is_none_or(|item| item.s != 0.0) {
        return Err(Error::validation(
            "Cross section coefficients must start at s=0",
        ));
    }
    for pair in ordered.windows(2) {
        if pair[0].s == pair[1].s {
            return Err(Error::validation(
                "Cross section coefficient positions must be unique",
            ));
        }
    }
    Ok(ordered)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSectionStripProfile {
    profile_type: CrossSectionProfileType,
    coefficients: Vec<CrossSectionCoefficients>,
}

impl CrossSectionStripProfile {
    pub fn new(profile_type: CrossSectionProfileType) -> Self {
        Self {
            profile_type,
            coefficients: Vec::new(),
        }
    }

    pub fn add_coefficients(&mut self, coefficients: CrossSectionCoefficients) -> &mut Self {
        self.coefficients.push(coefficients);
        self
    }

    pub fn profile_type(&self) -> CrossSectionProfileType {
        self.profile_type
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new(self.profile_type.as_str());
        for coefficients in sorted_coefficients(&self.coefficients)? {
            element.add_child(coefficients.to_element());
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossSectionStripWidth {
    coefficients: Vec<CrossSectionCoefficients>,
}

impl CrossSectionStripWidth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_coefficients(&mut self, coefficients: CrossSectionCoefficients) -> &mut Self {
        self.coefficients.push(coefficients);
        self
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("width");
        for coefficients in sorted_coefficients(&self.coefficients)? {
            element.add_child(coefficients.to_element());
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSectionStrip {
    id: i32,
    mode: Option<StripMode>,
    width: Option<CrossSectionStripWidth>,
    profiles: Vec<CrossSectionStripProfile>,
}

impl Default for CrossSectionStrip {
    fn default() -> Self {
        Self {
            id: 1,
            mode: None,
            width: None,
            profiles: Vec::new(),
        }
    }
}

impl CrossSectionStrip {
    pub fn new(
        width: Option<CrossSectionStripWidth>,
        profile: Option<CrossSectionStripProfile>,
        id: i32,
        mode: Option<StripMode>,
    ) -> Result<Self, Error> {
        if !matches!(id, -2 | -1 | 1 | 2) {
            return Err(Error::validation("Strip ID must be -2, -1, 1, or 2"));
        }
        if mode.is_some() && id.abs() != 2 {
            return Err(Error::validation("Only outer strips may define a mode"));
        }
        if width.is_some() && id.abs() == 2 {
            return Err(Error::validation("Only inner strips may define a width"));
        }
        Ok(Self {
            id,
            mode,
            width,
            profiles: profile.into_iter().collect(),
        })
    }

    pub fn add_profile(&mut self, profile: CrossSectionStripProfile) -> Result<&mut Self, Error> {
        if self
            .profiles
            .iter()
            .any(|existing| existing.profile_type == profile.profile_type)
        {
            return Err(Error::validation(
                "A strip may contain each polynomial component only once",
            ));
        }
        self.profiles.push(profile);
        Ok(self)
    }

    pub fn id(&self) -> i32 {
        self.id
    }

    pub fn width(&self) -> Option<&CrossSectionStripWidth> {
        self.width.as_ref()
    }

    pub fn profiles(&self) -> &[CrossSectionStripProfile] {
        &self.profiles
    }

    pub fn mode(&self) -> Option<StripMode> {
        self.mode
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![("id".to_owned(), self.id.to_string())];
        if let Some(mode) = self.mode {
            attributes.push(("mode".to_owned(), mode.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("strip");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        if let Some(width) = &self.width {
            element.add_child(width.to_element()?);
        }
        let mut profiles = self.profiles.clone();
        profiles.sort_by_key(|profile| profile.profile_type);
        for profile in profiles {
            element.add_child(profile.to_element()?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossSectionSurfaceStrips {
    strips: Vec<CrossSectionStrip>,
}

impl CrossSectionSurfaceStrips {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_strip(&mut self, strip: CrossSectionStrip) -> &mut Self {
        self.strips.push(strip);
        self
    }

    pub fn strips(&self) -> &[CrossSectionStrip] {
        &self.strips
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        if !(1..=4).contains(&self.strips.len()) {
            return Err(Error::validation(
                "A cross section surface requires one to four strips",
            ));
        }
        let mut ids = std::collections::HashSet::new();
        for strip in &self.strips {
            if !ids.insert(strip.id) {
                return Err(Error::validation("Strip IDs must be unique"));
            }
        }
        for strip in &self.strips {
            if strip.id.abs() == 2 && !ids.contains(&(strip.id / 2)) {
                return Err(Error::validation(
                    "An outer strip requires an inner strip on the same side",
                ));
            }
            if strip.id.abs() == 1 {
                let has_outer = ids.contains(&(strip.id * 2));
                if has_outer != strip.width.is_some() {
                    return Err(Error::validation(
                        "An inner strip requires a width exactly when an outer strip exists",
                    ));
                }
            }
        }
        let mut element = XmlElement::new("surfaceStrips");
        for strip in &self.strips {
            element.add_child(strip.to_element()?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrossSectionTOffset {
    coefficients: Vec<CrossSectionCoefficients>,
}

impl CrossSectionTOffset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_coefficients(&mut self, coefficients: CrossSectionCoefficients) -> &mut Self {
        self.coefficients.push(coefficients);
        self
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("tOffset");
        for coefficients in sorted_coefficients(&self.coefficients)? {
            element.add_child(coefficients.to_element());
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossSectionSurface {
    strips: CrossSectionSurfaceStrips,
    t_offset: Option<CrossSectionTOffset>,
}

impl CrossSectionSurface {
    pub fn new(strips: CrossSectionSurfaceStrips) -> Self {
        Self {
            strips,
            t_offset: None,
        }
    }

    pub fn with_t_offset(mut self, t_offset: CrossSectionTOffset) -> Self {
        self.t_offset = Some(t_offset);
        self
    }

    pub fn strips(&self) -> &CrossSectionSurfaceStrips {
        &self.strips
    }

    pub fn t_offset(&self) -> Option<&CrossSectionTOffset> {
        self.t_offset.as_ref()
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("crossSectionSurface");
        if let Some(t_offset) = &self.t_offset {
            element.add_child(t_offset.to_element()?);
        }
        element.add_child(self.strips.to_element()?);
        Ok(element)
    }
}

/// Fits a road's elevation or superelevation profile from its neighbors.
#[derive(Debug, Clone)]
pub struct ElevationCalculator {
    main_road: super::opendrive::Road,
    successors: Vec<super::opendrive::Road>,
    predecessors: Vec<super::opendrive::Road>,
    super_elevation_needed: bool,
    elevation_needed: bool,
}

impl ElevationCalculator {
    pub fn new(main_road: &super::opendrive::Road) -> Self {
        Self {
            main_road: main_road.clone(),
            successors: Vec::new(),
            predecessors: Vec::new(),
            super_elevation_needed: !main_road.is_adjusted("superelevation").unwrap_or(false),
            elevation_needed: !main_road.is_adjusted("elevation").unwrap_or(false),
        }
    }

    pub fn main_road(&self) -> &super::opendrive::Road {
        &self.main_road
    }

    pub fn main_road_mut(&mut self) -> &mut super::opendrive::Road {
        &mut self.main_road
    }

    pub fn super_elevation_needed(&self) -> bool {
        self.super_elevation_needed
    }

    pub fn elevation_needed(&self) -> bool {
        self.elevation_needed
    }

    pub fn add_successor(&mut self, road: &super::opendrive::Road) -> Result<(), Error> {
        let linked = road
            .predecessor()
            .is_some_and(|link| link.element_id() == self.main_road.id().to_string())
            || road
                .successor()
                .is_some_and(|link| link.element_id() == self.main_road.id().to_string());
        if !linked {
            return Err(Error::validation("could not figure out the contact point"));
        }
        self.successors.push(road.clone());
        Ok(())
    }

    pub fn add_predecessor(&mut self, road: &super::opendrive::Road) -> Result<(), Error> {
        let linked = road
            .successor()
            .is_some_and(|link| link.element_id() == self.main_road.id().to_string())
            || road
                .predecessor()
                .is_some_and(|link| link.element_id() == self.main_road.id().to_string());
        if !linked {
            return Err(Error::validation("could not figure out the contact point"));
        }
        self.predecessors.push(road.clone());
        Ok(())
    }

    pub fn set_zero_elevation(&mut self) {
        self.main_road.add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
        self.elevation_needed = false;
    }

    pub fn create_profile(&mut self, domain: &str) -> Result<(), Error> {
        match domain {
            "superelevation" => {
                if self
                    .main_road
                    .lateral_profile()
                    .cross_section_surface()
                    .is_some()
                {
                    self.super_elevation_needed = false;
                    return Ok(());
                }
                if !self.super_elevation_needed {
                    return Ok(());
                }
            }
            "elevation" => {
                if !self.elevation_needed {
                    return Ok(());
                }
            }
            "shape" => {
                return Err(Error::validation(
                    "Shape adjustment is not implemented yet.",
                ));
            }
            other => {
                return Err(Error::validation(format!(
                    "Domain can only be: elevation, superelevation, or shape, not {other}."
                )));
            }
        }
        let mut network = super::opendrive::OpenDrive::new("elevation", "1", "9", None::<String>);
        for road in std::iter::once(&self.main_road)
            .chain(self.predecessors.iter())
            .chain(self.successors.iter())
        {
            let _ = network.add_road(road.clone());
        }
        for road in network.roads_mut() {
            if !road.planview().adjusted {
                road.planview_mut().adjust_geometries(false);
            }
        }
        network.adjust_elevations()?;
        if let Some(updated) = network.road(self.main_road.id()) {
            if domain == "superelevation" {
                self.main_road
                    .lateral_profile_mut()
                    .clone_from(updated.lateral_profile());
                self.super_elevation_needed = false;
            } else {
                self.main_road
                    .elevation_profile_mut()
                    .clone_from(updated.elevation_profile());
                self.elevation_needed = false;
            }
        }
        Ok(())
    }
}
