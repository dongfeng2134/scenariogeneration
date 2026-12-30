use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::error::Error;

use super::lane::RoadMark;
use super::lane_def::LaneSide;
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

pub fn wrap_pi(angle: f64) -> f64 {
    angle.rem_euclid(TAU)
}

fn adaptive_simpson<F>(function: &F, start: f64, end: f64, tolerance: f64, depth: u32) -> f64
where
    F: Fn(f64) -> f64,
{
    fn simpson<F: Fn(f64) -> f64>(function: &F, a: f64, b: f64) -> f64 {
        let middle = 0.5 * (a + b);
        (b - a) * (function(a) + 4.0 * function(middle) + function(b)) / 6.0
    }

    fn recurse<F: Fn(f64) -> f64>(
        function: &F,
        a: f64,
        b: f64,
        whole: f64,
        tolerance: f64,
        depth: u32,
    ) -> f64 {
        let middle = 0.5 * (a + b);
        let left = simpson(function, a, middle);
        let right = simpson(function, middle, b);
        let delta = left + right - whole;
        if depth == 0 || delta.abs() <= 15.0 * tolerance {
            left + right + delta / 15.0
        } else {
            recurse(function, a, middle, left, tolerance / 2.0, depth - 1)
                + recurse(function, middle, b, right, tolerance / 2.0, depth - 1)
        }
    }

    let whole = simpson(function, start, end);
    recurse(function, start, end, whole, tolerance, depth)
}

fn integrate<F>(function: F, start: f64, end: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    adaptive_simpson(&function, start, end, 1.0e-12, 20)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    length: f64,
    base: XodrBase,
}

impl Line {
    pub fn new(length: f64) -> Self {
        Self {
            length,
            base: XodrBase::new(),
        }
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        (
            self.length * h.cos() + x,
            self.length * h.sin() + y,
            h,
            self.length,
        )
    }

    pub fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        (
            self.length * end_h.cos() + end_x,
            self.length * end_h.sin() + end_y,
            end_h,
            self.length,
        )
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("line");
        self.base.append_to(&mut element);
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arc {
    curvature: f64,
    length: f64,
    angle: f64,
    base: XodrBase,
}

impl Arc {
    pub fn new(curvature: f64) -> Result<Self, Error> {
        Ok(Self {
            curvature,
            length: 0.0,
            angle: 0.0,
            base: XodrBase::new(),
        })
    }

    pub fn from_length(curvature: f64, length: f64) -> Result<Self, Error> {
        if curvature == 0.0 {
            return Err(Error::validation(
                "You are creating a straight line, please use Line instead",
            ));
        }
        let angle = length * curvature;
        Ok(Self {
            curvature,
            length,
            angle,
            base: XodrBase::new(),
        })
    }

    pub fn from_angle(curvature: f64, angle: f64) -> Result<Self, Error> {
        if curvature == 0.0 {
            return Err(Error::validation(
                "You are creating a straight line, please use Line instead",
            ));
        }
        let length = (angle / curvature).abs();
        Ok(Self {
            curvature,
            length,
            angle,
            base: XodrBase::new(),
        })
    }

    pub fn curvature(&self) -> f64 {
        self.curvature
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn angle(&self) -> f64 {
        self.angle
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        let radius = 1.0 / self.curvature.abs();
        let (phi_0, center_x, center_y) = if self.curvature < 0.0 {
            let phi = h + FRAC_PI_2;
            (phi, x - phi.cos() * radius, y - phi.sin() * radius)
        } else {
            let phi = h - FRAC_PI_2;
            (phi, x - phi.cos() * radius, y - phi.sin() * radius)
        };
        let angle = if self.length != 0.0 {
            self.length * self.curvature
        } else {
            self.angle
        };
        let length = if angle != 0.0 {
            (radius * angle).abs()
        } else {
            self.length
        };
        let tangent_angle = angle + phi_0;
        (
            tangent_angle.cos() * radius + center_x,
            tangent_angle.sin() * radius + center_y,
            h + angle,
            length,
        )
    }

    pub fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        let inverse_curvature = -self.curvature;
        let radius = 1.0 / inverse_curvature.abs();
        let (phi_0, center_x, center_y) = if inverse_curvature < 0.0 {
            let phi = end_h + FRAC_PI_2;
            (phi, end_x - phi.cos() * radius, end_y - phi.sin() * radius)
        } else {
            let phi = end_h - FRAC_PI_2;
            (phi, end_x - phi.cos() * radius, end_y - phi.sin() * radius)
        };
        let angle = if self.length != 0.0 {
            self.length * inverse_curvature
        } else {
            -self.angle
        };
        let length = if angle != 0.0 {
            (radius * angle).abs()
        } else {
            self.length
        };
        let tangent_angle = angle + phi_0;
        (
            tangent_angle.cos() * radius + center_x,
            tangent_angle.sin() * radius + center_y,
            end_h + angle,
            length,
        )
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("arc").attr("curvature", float_string(self.curvature));
        self.base.append_to(&mut element);
        element
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("curvature".to_owned(), float_string(self.curvature))]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamPoly3 {
    au: f64,
    bu: f64,
    cu: f64,
    du: f64,
    av: f64,
    bv: f64,
    cv: f64,
    dv: f64,
    prange: String,
    length: f64,
    base: XodrBase,
}

impl ParamPoly3 {
    #[expect(
        clippy::too_many_arguments,
        reason = "the OpenDRIVE polynomial has eight independent coefficients"
    )]
    pub fn new(
        au: f64,
        bu: f64,
        cu: f64,
        du: f64,
        av: f64,
        bv: f64,
        cv: f64,
        dv: f64,
        prange: impl Into<String>,
        length: Option<f64>,
    ) -> Result<Self, Error> {
        let prange = prange.into();
        if prange == "arcLength" && length.is_none() {
            return Err(Error::validation(
                "No length was provided for ParamPoly3 with arcLength option",
            ));
        }
        let mut geometry = Self {
            au,
            bu,
            cu,
            du,
            av,
            bv,
            cv,
            dv,
            prange,
            length: length.unwrap_or(0.0),
            base: XodrBase::new(),
        };
        if length.is_none() {
            geometry.length = geometry.compute_length(0.0);
        }
        Ok(geometry)
    }

    pub fn prange(&self) -> &str {
        &self.prange
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn coefficients(&self) -> (f64, f64, f64, f64, f64, f64, f64, f64) {
        (
            self.au, self.bu, self.cu, self.du, self.av, self.bv, self.cv, self.dv,
        )
    }

    fn polynomial(&self, p: f64) -> (f64, f64) {
        (
            self.au + self.bu * p + self.cu * p.powi(2) + self.du * p.powi(3),
            self.av + self.bv * p + self.cv * p.powi(2) + self.dv * p.powi(3),
        )
    }

    fn derivative(&self, p: f64) -> (f64, f64) {
        (
            self.bu + 2.0 * self.cu * p + 3.0 * self.du * p.powi(2),
            self.bv + 2.0 * self.cv * p + 3.0 * self.dv * p.powi(2),
        )
    }

    fn compute_length(&self, p: f64) -> f64 {
        let upper = if self.prange == "normalized" {
            1.0
        } else {
            if p == 0.0 { self.length } else { p }
        };
        integrate(
            |parameter| {
                let (du, dv) = self.derivative(parameter);
                (du * du + dv * dv).sqrt()
            },
            0.0,
            upper,
        )
    }

    pub fn get_end_data(&mut self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        let p = if self.prange == "normalized" {
            1.0
        } else {
            self.length
        };
        if self.prange == "normalized" {
            self.length = self.compute_length(1.0);
        }
        let (u, v) = self.polynomial(p);
        let (du, dv) = self.derivative(p);
        let new_x = x + u * h.cos() - h.sin() * v;
        let new_y = y + u * h.sin() + h.cos() * v;
        let new_h = h + dv.atan2(du);
        (new_x, new_y, new_h, self.length)
    }

    pub fn get_start_data(&mut self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        let p = if self.prange == "normalized" {
            self.length = self.compute_length(1.0);
            1.0
        } else {
            self.length
        };
        let (u, v) = self.polynomial(p);
        let (du, dv) = self.derivative(p);
        let new_h = h - dv.atan2(du);
        let start_h = new_h - PI;
        let new_x = x - (u * start_h.cos() - start_h.sin() * v);
        let new_y = y - (u * start_h.sin() + start_h.cos() * v);
        (new_x, new_y, new_h, self.length)
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("paramPoly3")
            .attr("aU", float_string(self.au))
            .attr("bU", float_string(self.bu))
            .attr("cU", float_string(self.cu))
            .attr("dU", float_string(self.du))
            .attr("aV", float_string(self.av))
            .attr("bV", float_string(self.bv))
            .attr("cV", float_string(self.cv))
            .attr("dV", float_string(self.dv))
            .attr("pRange", self.prange.clone());
        self.base.append_to(&mut element);
        element
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("aU".to_owned(), float_string(self.au)),
            ("bU".to_owned(), float_string(self.bu)),
            ("cU".to_owned(), float_string(self.cu)),
            ("dU".to_owned(), float_string(self.du)),
            ("aV".to_owned(), float_string(self.av)),
            ("bV".to_owned(), float_string(self.bv)),
            ("cV".to_owned(), float_string(self.cv)),
            ("dV".to_owned(), float_string(self.dv)),
            ("pRange".to_owned(), self.prange.clone()),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spiral {
    curvstart: f64,
    curvend: f64,
    length: f64,
    base: XodrBase,
}

impl Spiral {
    pub fn new(
        curvstart: f64,
        curvend: f64,
        length: Option<f64>,
        angle: Option<f64>,
        cdot: Option<f64>,
    ) -> Result<Self, Error> {
        let supplied = usize::from(length.is_some())
            + usize::from(angle.is_some())
            + usize::from(cdot.is_some());
        if supplied == 0 {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "Spiral is underdefined",
            ));
        }
        if supplied > 1 {
            return Err(Error::named_exception(
                "ToManyOptionalArguments",
                "Spiral is overdefined, please use only one of the optional inputs",
            ));
        }
        let length = if let Some(angle) = angle {
            if curvstart + curvend == 0.0 {
                return Err(Error::validation(
                    "The heading change of a spiral with curvstart + curvend = 0 is 0, \
                     so angle cannot be used to set its length.",
                ));
            }
            2.0 * angle.abs() / (curvstart + curvend).abs()
        } else if let Some(cdot) = cdot {
            (curvend - curvstart) / cdot
        } else {
            length.unwrap_or(0.0)
        };
        Ok(Self {
            curvstart,
            curvend,
            length,
            base: XodrBase::new(),
        })
    }

    pub fn curvstart(&self) -> f64 {
        self.curvstart
    }

    pub fn curvend(&self) -> f64 {
        self.curvend
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn get_end_data(&self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        let rate = (self.curvend - self.curvstart) / self.length;
        let dx = integrate(
            |s| (h + self.curvstart * s + 0.5 * rate * s * s).cos(),
            0.0,
            self.length,
        );
        let dy = integrate(
            |s| (h + self.curvstart * s + 0.5 * rate * s * s).sin(),
            0.0,
            self.length,
        );
        let end_h = h + 0.5 * (self.curvstart + self.curvend) * self.length;
        (x + dx, y + dy, end_h, self.length)
    }

    pub fn get_start_data(&self, end_x: f64, end_y: f64, end_h: f64) -> (f64, f64, f64, f64) {
        let inverse_start = -self.curvend;
        let rate = (self.curvend - self.curvstart) / self.length;
        let dx = integrate(
            |s| (end_h + inverse_start * s + 0.5 * rate * s * s).cos(),
            0.0,
            self.length,
        );
        let dy = integrate(
            |s| (end_h + inverse_start * s + 0.5 * rate * s * s).sin(),
            0.0,
            self.length,
        );
        let start_h = end_h - 0.5 * (self.curvstart + self.curvend) * self.length;
        (end_x + dx, end_y + dy, start_h, self.length)
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("spiral")
            .attr("curvStart", float_string(self.curvstart))
            .attr("curvEnd", float_string(self.curvend));
        self.base.append_to(&mut element);
        element
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("curvStart".to_owned(), float_string(self.curvstart)),
            ("curvEnd".to_owned(), float_string(self.curvend)),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GeometryType {
    Line(Line),
    Arc(Arc),
    ParamPoly3(ParamPoly3),
    Spiral(Spiral),
}

impl GeometryType {
    pub fn get_end_data(&mut self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        match self {
            Self::Line(value) => value.get_end_data(x, y, h),
            Self::Arc(value) => value.get_end_data(x, y, h),
            Self::ParamPoly3(value) => value.get_end_data(x, y, h),
            Self::Spiral(value) => value.get_end_data(x, y, h),
        }
    }

    pub fn get_start_data(&mut self, x: f64, y: f64, h: f64) -> (f64, f64, f64, f64) {
        match self {
            Self::Line(value) => value.get_start_data(x, y, h),
            Self::Arc(value) => value.get_start_data(x, y, h),
            Self::ParamPoly3(value) => value.get_start_data(x, y, h),
            Self::Spiral(value) => value.get_start_data(x, y, h),
        }
    }

    pub fn length(&self) -> f64 {
        match self {
            Self::Line(value) => value.length(),
            Self::Arc(value) => value.length(),
            Self::ParamPoly3(value) => value.length(),
            Self::Spiral(value) => value.length(),
        }
    }

    pub fn to_element(&self) -> XmlElement {
        match self {
            Self::Line(value) => value.to_element(),
            Self::Arc(value) => value.to_element(),
            Self::ParamPoly3(value) => value.to_element(),
            Self::Spiral(value) => value.to_element(),
        }
    }

    pub fn base(&self) -> &XodrBase {
        match self {
            Self::Line(value) => value.base(),
            Self::Arc(value) => value.base(),
            Self::ParamPoly3(value) => value.base(),
            Self::Spiral(value) => value.base(),
        }
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        match self {
            Self::Line(value) => value.base_mut(),
            Self::Arc(value) => value.base_mut(),
            Self::ParamPoly3(value) => value.base_mut(),
            Self::Spiral(value) => value.base_mut(),
        }
    }
}

impl From<Line> for GeometryType {
    fn from(value: Line) -> Self {
        Self::Line(value)
    }
}
impl From<Arc> for GeometryType {
    fn from(value: Arc) -> Self {
        Self::Arc(value)
    }
}
impl From<ParamPoly3> for GeometryType {
    fn from(value: ParamPoly3) -> Self {
        Self::ParamPoly3(value)
    }
}
impl From<Spiral> for GeometryType {
    fn from(value: Spiral) -> Self {
        Self::Spiral(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    s: Option<f64>,
    x: f64,
    y: f64,
    heading: f64,
    length: f64,
    geometry_type: GeometryType,
    base: XodrBase,
}

impl Geometry {
    pub fn new(s: f64, x: f64, y: f64, heading: f64, mut geometry_type: GeometryType) -> Self {
        let (_, _, _, length) = geometry_type.get_end_data(x, y, heading);
        Self {
            s: Some(s),
            x,
            y,
            heading,
            length,
            geometry_type,
            base: XodrBase::new(),
        }
    }

    pub fn s(&self) -> Option<f64> {
        self.s
    }

    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    pub fn heading(&self) -> f64 {
        self.heading
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn geometry_type(&self) -> &GeometryType {
        &self.geometry_type
    }

    pub fn geometry_type_mut(&mut self) -> &mut GeometryType {
        &mut self.geometry_type
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn get_end_data(&mut self) -> (f64, f64, f64, f64) {
        self.geometry_type
            .get_end_data(self.x, self.y, self.heading)
    }

    pub fn get_start_data(&mut self) -> (f64, f64, f64, f64) {
        let (x, y, heading, length) =
            self.geometry_type
                .get_start_data(self.x, self.y, self.heading);
        self.x = x;
        self.y = y;
        self.heading = heading + PI;
        self.s = None;
        self.length = length;
        (x, y, heading, length)
    }

    pub fn set_s(&mut self, s: f64) {
        self.s = Some(s);
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("geometry")
            .attr(
                "s",
                self.s
                    .map(float_string)
                    .unwrap_or_else(|| "None".to_owned()),
            )
            .attr("x", float_string(self.x))
            .attr("y", float_string(self.y))
            .attr("hdg", float_string(self.heading))
            .attr("length", float_string(self.length));
        self.base.append_to(&mut element);
        element.add_child(self.geometry_type.to_element());
        element
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "s".to_owned(),
                self.s
                    .map(float_string)
                    .unwrap_or_else(|| "None".to_owned()),
            ),
            ("x".to_owned(), float_string(self.x)),
            ("y".to_owned(), float_string(self.y)),
            ("hdg".to_owned(), float_string(self.heading)),
            ("length".to_owned(), float_string(self.length)),
        ]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdjustablePlanview {
    pub fixed: bool,
    pub adjusted: bool,
    pub left_lane_defs: Option<LaneSide>,
    pub right_lane_defs: Option<LaneSide>,
    pub center_road_mark: Option<RoadMark>,
    pub lane_width: Option<f64>,
    pub lane_width_end: Option<f64>,
    pub lanes_length: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AdditionMode {
    None,
    Adjustable,
    Fixed,
}

#[derive(Debug, Clone)]
pub struct PlanView {
    present_x: f64,
    present_y: f64,
    present_h: f64,
    present_s: f64,
    pub(crate) fixed: bool,
    start_x: Option<f64>,
    start_y: Option<f64>,
    start_h: Option<f64>,
    end_x: Option<f64>,
    end_y: Option<f64>,
    end_h: Option<f64>,
    raw_geometries: Vec<GeometryType>,
    adjusted_geometries: Vec<Geometry>,
    overridden_headings: Vec<f64>,
    pub(crate) adjusted: bool,
    addition_mode: AdditionMode,
    base: XodrBase,
}

impl PartialEq for PlanView {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && self.adjusted
            && other.adjusted
            && self.adjusted_geometries == other.adjusted_geometries
    }
}

impl Default for PlanView {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanView {
    pub fn new() -> Self {
        Self {
            present_x: 0.0,
            present_y: 0.0,
            present_h: 0.0,
            present_s: 0.0,
            fixed: false,
            start_x: None,
            start_y: None,
            start_h: None,
            end_x: None,
            end_y: None,
            end_h: None,
            raw_geometries: Vec::new(),
            adjusted_geometries: Vec::new(),
            overridden_headings: Vec::new(),
            adjusted: false,
            addition_mode: AdditionMode::None,
            base: XodrBase::new(),
        }
    }

    pub fn with_start_point(x: f64, y: f64, h: f64) -> Self {
        let mut planview = Self::new();
        planview.set_start_point(x, y, h);
        planview
    }

    pub fn base(&self) -> &XodrBase {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn is_adjusted(&self) -> bool {
        self.adjusted
    }

    pub fn add_geometry(
        &mut self,
        geometry: impl Into<GeometryType>,
        heading: Option<f64>,
    ) -> Result<&mut Self, Error> {
        if self.addition_mode == AdditionMode::Fixed {
            return Err(Error::named_exception(
                "MixOfGeometryAddition",
                "A fixed geometry has already been added, please use either add_geometry or \
                 add_fixed_geometry",
            ));
        }
        if let Some(heading) = heading {
            self.overridden_headings.push(heading);
        }
        self.raw_geometries.push(geometry.into());
        self.addition_mode = AdditionMode::Adjustable;
        Ok(self)
    }

    pub fn add_fixed_geometry(
        &mut self,
        geometry: impl Into<GeometryType>,
        x_start: f64,
        y_start: f64,
        h_start: f64,
        s: Option<f64>,
    ) -> Result<&mut Self, Error> {
        if self.addition_mode == AdditionMode::Adjustable {
            return Err(Error::named_exception(
                "MixOfGeometryAddition",
                "A geometry has already been added with add_geometry, please use either \
                 add_geometry, or add_fixed_geometry not both",
            ));
        }
        let present_s = s.unwrap_or(self.present_s);
        if !self.fixed {
            self.start_x = Some(x_start);
            self.start_y = Some(y_start);
            self.start_h = Some(h_start);
            self.fixed = true;
        }
        let geometry = Geometry::new(present_s, x_start, y_start, h_start, geometry.into());
        let (end_x, end_y, end_h, length) = geometry.clone().get_end_data();
        self.adjusted_geometries.push(geometry);
        self.end_x = Some(end_x);
        self.end_y = Some(end_y);
        self.end_h = Some(end_h);
        self.present_s += length;
        self.adjusted = true;
        self.addition_mode = AdditionMode::Fixed;
        Ok(self)
    }

    pub fn set_start_point(&mut self, x: f64, y: f64, h: f64) {
        self.present_x = x;
        self.present_y = y;
        self.present_h = h;
        self.fixed = true;
    }

    pub fn get_start_point(&self) -> (Option<f64>, Option<f64>, Option<f64>) {
        (self.start_x, self.start_y, self.start_h)
    }

    pub fn get_end_point(&self) -> (Option<f64>, Option<f64>, Option<f64>) {
        (self.end_x, self.end_y, self.end_h)
    }

    pub fn start_pose(&self) -> (f64, f64, f64) {
        (
            self.start_x.unwrap_or(self.present_x),
            self.start_y.unwrap_or(self.present_y),
            self.start_h.unwrap_or(self.present_h),
        )
    }

    pub fn end_pose(&self) -> (f64, f64, f64) {
        (
            self.end_x.unwrap_or(self.present_x),
            self.end_y.unwrap_or(self.present_y),
            self.end_h.unwrap_or(self.present_h),
        )
    }

    pub fn raw_geometries(&self) -> &[GeometryType] {
        &self.raw_geometries
    }

    pub fn adjusted_geometries(&self) -> &[Geometry] {
        &self.adjusted_geometries
    }

    pub fn adjust_geometries(&mut self, from_end: bool) {
        self.adjusted_geometries.clear();
        if !from_end {
            self.start_x = Some(self.present_x);
            self.start_y = Some(self.present_y);
            self.start_h = Some(self.present_h);
            for (index, raw) in self.raw_geometries.iter().cloned().enumerate() {
                if let Some(heading) = self.overridden_headings.get(index) {
                    self.present_h = *heading;
                }
                let geometry = Geometry::new(
                    self.present_s,
                    self.present_x,
                    self.present_y,
                    self.present_h,
                    raw,
                );
                let (x, y, h, length) = geometry.clone().get_end_data();
                self.present_x = x;
                self.present_y = y;
                self.present_h = h;
                self.present_s += length;
                self.adjusted_geometries.push(geometry);
            }
            self.end_x = Some(self.present_x);
            self.end_y = Some(self.present_y);
            self.end_h = Some(wrap_pi(self.present_h));
        } else {
            self.end_x = Some(self.present_x);
            self.end_y = Some(self.present_y);
            self.end_h = Some(self.present_h + PI);
            let mut lengths = Vec::new();
            for raw in self.raw_geometries.iter().cloned().rev() {
                let mut geometry = Geometry::new(
                    self.present_s,
                    self.present_x,
                    self.present_y,
                    self.present_h,
                    raw,
                );
                let (x, y, h, length) = geometry.get_start_data();
                self.present_x = x;
                self.present_y = y;
                self.present_h = h;
                lengths.push(length);
                self.adjusted_geometries.push(geometry);
            }
            self.start_x = Some(self.present_x);
            self.start_y = Some(self.present_y);
            self.start_h = Some(wrap_pi(self.present_h + PI));
            self.present_s = 0.0;
            for (index, geometry) in self.adjusted_geometries.iter_mut().rev().enumerate() {
                geometry.set_s(self.present_s);
                self.present_s += lengths[index];
            }
            self.adjusted_geometries.reverse();
        }
        self.start_h = self.start_h.map(wrap_pi);
        self.end_h = self.end_h.map(wrap_pi);
        self.adjusted = true;
    }

    pub fn get_total_length(&self) -> f64 {
        let total = if self.adjusted {
            self.present_s
        } else {
            self.raw_geometries.iter().map(GeometryType::length).sum()
        };
        let nearest = total.round();
        if (total - nearest).abs() <= 1.0e-9 * nearest.abs().max(1.0) {
            nearest
        } else {
            total
        }
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("planView");
        self.base.append_to(&mut element);
        for geometry in &self.adjusted_geometries {
            element.add_child(geometry.to_element());
        }
        element
    }
}
