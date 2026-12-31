use crate::error::Error;

use super::enumerations::{
    Access, Dynamic, FillType, LaneLayer, LaneType, ObjectType, Orientation, PersonCategory,
    RoadMarkColor, RoadMarkWeight, SideType, SignalLaneSemantic, SignalRestrictionType, TunnelType,
    VehicleCategory,
};
use super::geometry::GeometryType;
use super::utils::{XodrBase, float_string};
use super::xml::XmlElement;

fn bool_string(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn orientation_wire(orientation: Orientation) -> &'static str {
    match orientation {
        Orientation::Positive => "+",
        Orientation::Negative => "-",
        Orientation::None => "none",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Validity {
    from_lane: i32,
    to_lane: i32,
    layer: Option<LaneLayer>,
    base: XodrBase,
}

impl Validity {
    pub fn new(from_lane: i32, to_lane: i32, layer: Option<LaneLayer>) -> Self {
        Self {
            from_lane,
            to_lane,
            layer,
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("fromLane".to_owned(), self.from_lane.to_string()),
            ("toLane".to_owned(), self.to_lane.to_string()),
        ];
        if let Some(layer) = self.layer {
            attributes.push(("layer".to_owned(), layer.as_str().to_owned()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("validity");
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
pub struct Dependency {
    id: String,
    dependency_type: String,
    base: XodrBase,
}

impl Dependency {
    pub fn new(id: impl Into<String>, dependency_type: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            dependency_type: dependency_type.into(),
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("id".to_owned(), self.id.clone()),
            ("type".to_owned(), self.dependency_type.clone()),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("dependency");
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
pub struct Reference {
    element_id: String,
    element_type: String,
    reference_type: Option<String>,
    base: XodrBase,
}

impl Reference {
    pub fn new(
        element_id: impl Into<String>,
        element_type: impl Into<String>,
        reference_type: Option<impl Into<String>>,
    ) -> Self {
        Self {
            element_id: element_id.into(),
            element_type: element_type.into(),
            reference_type: reference_type.map(Into::into),
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("elementId".to_owned(), self.element_id.clone()),
            ("elementType".to_owned(), self.element_type.clone()),
        ];
        if let Some(reference_type) = &self.reference_type {
            attributes.push(("type".to_owned(), reference_type.clone()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("reference");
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
pub struct SignalSemantics {
    lanes: Vec<SignalLaneSemantic>,
    restrictions: Vec<SignalRestriction>,
    base: XodrBase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignalRestriction {
    restriction: SignalRestrictionType,
    animal: bool,
    persons: Vec<PersonCategory>,
    vehicles: Vec<VehicleCategory>,
}

impl Default for SignalSemantics {
    fn default() -> Self {
        Self {
            lanes: Vec::new(),
            restrictions: Vec::new(),
            base: XodrBase::new(),
        }
    }
}

impl SignalSemantics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_lane(&mut self, lane: SignalLaneSemantic) -> &mut Self {
        self.lanes.push(lane);
        self
    }

    pub fn add_restriction(
        &mut self,
        restriction: SignalRestrictionType,
        animal: bool,
        persons: Vec<PersonCategory>,
        vehicles: Vec<VehicleCategory>,
    ) -> Result<&mut Self, Error> {
        if !animal && persons.is_empty() && vehicles.is_empty() {
            return Err(Error::validation(
                "A signal restriction must specify a road user",
            ));
        }
        self.restrictions.push(SignalRestriction {
            restriction,
            animal,
            persons,
            vehicles,
        });
        Ok(self)
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("semantics");
        self.base.append_to(&mut element);
        for lane in &self.lanes {
            element.add_child(XmlElement::new("lane").attr("type", lane.as_str()));
        }
        for restriction_type in SignalRestrictionType::ALL {
            for restriction in self
                .restrictions
                .iter()
                .filter(|restriction| restriction.restriction == *restriction_type)
            {
                let mut entry = XmlElement::new(restriction_type.as_str());
                if restriction.animal {
                    entry.add_child(XmlElement::new("animal"));
                }
                for person in &restriction.persons {
                    entry.add_child(
                        XmlElement::new("person")
                            .child(XmlElement::new("type").text(person.as_str())),
                    );
                }
                for vehicle in &restriction.vehicles {
                    entry.add_child(
                        XmlElement::new("vehicle")
                            .child(XmlElement::new("type").text(vehicle.as_str())),
                    );
                }
                element.add_child(entry);
            }
        }
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    s: f64,
    t: f64,
    id: Option<String>,
    type_name: String,
    subtype: String,
    dynamic: Dynamic,
    name: Option<String>,
    z_offset: f64,
    orientation: Orientation,
    pitch: f64,
    roll: f64,
    width: Option<f64>,
    height: Option<f64>,
    length: Option<f64>,
    temporary: Option<bool>,
    invalidated: Option<bool>,
    country: String,
    country_revision: Option<String>,
    value: Option<f64>,
    unit: Option<String>,
    h_offset: f64,
    validity: Option<Validity>,
    references: Vec<Reference>,
    semantics: Option<SignalSemantics>,
    static_boards: Vec<StaticBoard>,
    base: XodrBase,
}

impl Signal {
    pub fn new(
        s: f64,
        t: f64,
        country: impl Into<String>,
        type_name: impl Into<String>,
        subtype: impl Into<String>,
        dynamic: Dynamic,
        id: Option<String>,
    ) -> Self {
        Self {
            s,
            t,
            id,
            type_name: type_name.into(),
            subtype: subtype.into(),
            dynamic,
            name: None,
            z_offset: 1.5,
            orientation: Orientation::Positive,
            pitch: 0.0,
            roll: 0.0,
            width: None,
            height: None,
            length: None,
            temporary: None,
            invalidated: None,
            country: country.into(),
            country_revision: None,
            value: None,
            unit: None,
            h_offset: 0.0,
            validity: None,
            references: Vec::new(),
            semantics: None,
            static_boards: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_z_offset(mut self, offset: f64) -> Self {
        self.z_offset = offset;
        self
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn with_dimensions(
        mut self,
        width: Option<f64>,
        height: Option<f64>,
        length: Option<f64>,
    ) -> Self {
        self.width = width;
        self.height = height;
        self.length = length;
        self
    }

    pub fn with_pose(mut self, pitch: f64, roll: f64, h_offset: f64) -> Self {
        self.pitch = pitch;
        self.roll = roll;
        self.h_offset = h_offset;
        self
    }

    pub fn with_country_revision(mut self, revision: impl Into<String>) -> Self {
        self.country_revision = Some(revision.into());
        self
    }

    pub fn with_value(mut self, value: f64, unit: impl Into<String>) -> Self {
        self.value = Some(value);
        self.unit = Some(unit.into());
        self
    }

    pub fn with_optional_value(mut self, value: Option<f64>, unit: Option<String>) -> Self {
        self.value = value;
        self.unit = unit;
        self
    }

    pub fn with_flags(mut self, temporary: Option<bool>, invalidated: Option<bool>) -> Self {
        self.temporary = temporary;
        self.invalidated = invalidated;
        self
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn id_mut(&mut self) -> &mut Option<String> {
        &mut self.id
    }

    pub fn set_id(&mut self, id: Option<String>) {
        self.id = id;
    }

    pub fn add_validity(
        &mut self,
        from_lane: i32,
        to_lane: i32,
        layer: Option<LaneLayer>,
    ) -> Result<&mut Self, Error> {
        if self.validity.is_some() {
            return Err(Error::validation("only one validity is allowed"));
        }
        self.validity = Some(Validity::new(from_lane, to_lane, layer));
        Ok(self)
    }

    pub fn add_static_board(&mut self, board: StaticBoard) -> &mut Self {
        self.static_boards.push(board);
        self
    }

    pub fn set_semantics(&mut self, semantics: SignalSemantics) -> &mut Self {
        self.semantics = Some(semantics);
        self
    }

    pub fn add_reference(&mut self, reference: Reference) -> &mut Self {
        self.references.push(reference);
        self
    }

    pub fn attributes(&self) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            (
                "id".to_owned(),
                self.id.clone().unwrap_or_else(|| "None".to_owned()),
            ),
            ("s".to_owned(), float_string(self.s)),
            ("t".to_owned(), float_string(self.t)),
            ("subtype".to_owned(), self.subtype.clone()),
            ("dynamic".to_owned(), self.dynamic.as_str().to_owned()),
        ];
        if let Some(temporary) = self.temporary {
            attributes.push(("temporary".to_owned(), bool_string(temporary).to_owned()));
        }
        if let Some(invalidated) = self.invalidated {
            attributes.push((
                "invalidated".to_owned(),
                bool_string(invalidated).to_owned(),
            ));
        }
        attributes.extend([
            ("zOffset".to_owned(), float_string(self.z_offset)),
            ("pitch".to_owned(), float_string(self.pitch)),
            ("roll".to_owned(), float_string(self.roll)),
        ]);
        if let Some(width) = self.width {
            attributes.push(("width".to_owned(), float_string(width)));
        }
        if let Some(height) = self.height {
            attributes.push(("height".to_owned(), float_string(height)));
        }
        if let Some(length) = self.length {
            attributes.push(("length".to_owned(), float_string(length)));
        }
        if let Some(name) = &self.name {
            attributes.push(("name".to_owned(), name.clone()));
        }
        attributes.extend([
            ("type".to_owned(), self.type_name.clone()),
            (
                "orientation".to_owned(),
                orientation_wire(self.orientation).to_owned(),
            ),
            ("country".to_owned(), self.country.to_uppercase()),
            ("subtype".to_owned(), self.subtype.clone()),
        ]);
        if let Some(revision) = &self.country_revision {
            attributes.push(("countryRevision".to_owned(), revision.clone()));
        }
        attributes.push(("hOffset".to_owned(), float_string(self.h_offset)));
        if let Some(value) = self.value {
            let Some(unit) = &self.unit else {
                return Err(Error::named_exception(
                    "NotEnoughInputArguments",
                    "If value is set for a signal, unit has to be added aswell",
                ));
            };
            attributes.push(("value".to_owned(), float_string(value)));
            attributes.push(("unit".to_owned(), unit.clone()));
        }
        // The Python base and Signal attribute builders both include subtype;
        // keeping one entry avoids invalid duplicate XML attributes.
        let mut seen = std::collections::HashSet::new();
        attributes.retain(|(name, _)| seen.insert(name.clone()));
        Ok(attributes)
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        self.to_named_element("signal", false)
    }

    fn to_named_element(&self, tag: &str, local: bool) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new(tag);
        for (name, value) in self.attributes()? {
            if local && matches!(name.as_str(), "s" | "t" | "zOffset") {
                continue;
            }
            element.add_attr(name, value);
        }
        if !local {
            self.base.append_to(&mut element);
            if let Some(validity) = &self.validity {
                element.add_child(validity.to_element());
            }
            for reference in &self.references {
                element.add_child(reference.to_element());
            }
            if let Some(semantics) = &self.semantics {
                element.add_child(semantics.to_element());
            }
            for board in &self.static_boards {
                element.add_child(board.to_element()?);
            }
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticBoard {
    signs: Vec<(Signal, Option<String>, Option<String>)>,
    base: XodrBase,
}

impl Default for StaticBoard {
    fn default() -> Self {
        Self {
            signs: Vec::new(),
            base: XodrBase::new(),
        }
    }
}

impl StaticBoard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_sign(
        &mut self,
        sign: Signal,
        v: Option<f64>,
        z: Option<f64>,
    ) -> Result<&mut Self, Error> {
        self.add_sign_text(sign, v.map(float_string), z.map(float_string))
    }

    pub fn add_sign_text(
        &mut self,
        sign: Signal,
        v: Option<String>,
        z: Option<String>,
    ) -> Result<&mut Self, Error> {
        if sign.id().is_none() {
            return Err(Error::validation(
                "A sign on a static board requires an explicit ID",
            ));
        }
        self.signs.push((sign, v, z));
        Ok(self)
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let mut element = XmlElement::new("staticBoard");
        self.base.append_to(&mut element);
        for (sign, v, z) in &self.signs {
            let mut sign_element = sign.to_named_element("sign", true)?;
            if let Some(v) = v {
                sign_element.add_attr("v", v.clone());
            }
            if let Some(z) = z {
                sign_element.add_attr("z", z.clone());
            }
            element.add_child(sign_element);
        }
        Ok(element)
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectReference {
    s: f64,
    t: f64,
    id: String,
    orientation: Orientation,
    valid_length: Option<f64>,
    z_offset: Option<f64>,
    validity: Option<Validity>,
    base: XodrBase,
}

impl ObjectReference {
    pub fn new(
        s: f64,
        t: f64,
        id: impl Into<String>,
        orientation: Orientation,
        valid_length: Option<f64>,
        z_offset: Option<f64>,
    ) -> Self {
        Self {
            s,
            t,
            id: id.into(),
            orientation,
            valid_length,
            z_offset,
            validity: None,
            base: XodrBase::new(),
        }
    }

    pub fn add_validity(
        &mut self,
        from_lane: i32,
        to_lane: i32,
        layer: Option<LaneLayer>,
    ) -> Result<&mut Self, Error> {
        if self.validity.is_some() {
            return Err(Error::validation("only one validity is allowed"));
        }
        self.validity = Some(Validity::new(from_lane, to_lane, layer));
        Ok(self)
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("id".to_owned(), self.id.clone()),
            ("s".to_owned(), float_string(self.s)),
            ("t".to_owned(), float_string(self.t)),
            (
                "orientation".to_owned(),
                orientation_wire(self.orientation).to_owned(),
            ),
        ];
        if let Some(valid_length) = self.valid_length {
            attributes.push(("validLength".to_owned(), float_string(valid_length)));
        }
        if let Some(z_offset) = self.z_offset {
            attributes.push(("zOffset".to_owned(), float_string(z_offset)));
        }
        attributes
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("objectReference");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if let Some(validity) = &self.validity {
            element.add_child(validity.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalReference {
    s: f64,
    t: f64,
    id: Option<String>,
    orientation: Orientation,
    validity: Option<Validity>,
    base: XodrBase,
}

impl SignalReference {
    pub fn new(s: f64, t: f64, id: Option<String>, orientation: Orientation) -> Self {
        Self {
            s,
            t,
            id,
            orientation,
            validity: None,
            base: XodrBase::new(),
        }
    }

    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn id_mut(&mut self) -> &mut Option<String> {
        &mut self.id
    }

    pub fn set_id(&mut self, id: Option<String>) {
        self.id = id;
    }

    pub fn add_validity(
        &mut self,
        from_lane: i32,
        to_lane: i32,
        layer: Option<LaneLayer>,
    ) -> Result<&mut Self, Error> {
        if self.validity.is_some() {
            return Err(Error::validation("only one validity is allowed"));
        }
        self.validity = Some(Validity::new(from_lane, to_lane, layer));
        Ok(self)
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "id".to_owned(),
                self.id.clone().unwrap_or_else(|| "None".to_owned()),
            ),
            ("s".to_owned(), float_string(self.s)),
            ("t".to_owned(), float_string(self.t)),
            (
                "orientation".to_owned(),
                orientation_wire(self.orientation).to_owned(),
            ),
        ]
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("signalReference");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        if let Some(validity) = &self.validity {
            element.add_child(validity.to_element());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectRepeat {
    attributes: Vec<(String, String)>,
}

impl ObjectRepeat {
    pub fn new(
        repeat_length: f64,
        repeat_distance: f64,
        parent_s: f64,
        parent_t: f64,
        parent_height: Option<f64>,
        parent_z_offset: f64,
    ) -> Self {
        let height = parent_height
            .map(float_string)
            .unwrap_or_else(|| "None".to_owned());
        Self {
            attributes: vec![
                ("length".to_owned(), float_string(repeat_length)),
                ("distance".to_owned(), float_string(repeat_distance)),
                ("s".to_owned(), float_string(parent_s)),
                ("tStart".to_owned(), float_string(parent_t)),
                ("tEnd".to_owned(), float_string(parent_t)),
                ("heightStart".to_owned(), height.clone()),
                ("heightEnd".to_owned(), height),
                ("zOffsetStart".to_owned(), float_string(parent_z_offset)),
                ("zOffsetEnd".to_owned(), float_string(parent_z_offset)),
            ],
        }
    }

    pub fn with_start(mut self, s_start: Option<f64>, t_start: Option<f64>) -> Self {
        if let Some(s_start) = s_start {
            self.set("s", float_string(s_start));
        }
        if let Some(t_start) = t_start {
            self.set("tStart", float_string(t_start));
        }
        self
    }

    pub fn with_end(mut self, t_end: Option<f64>) -> Self {
        if let Some(t_end) = t_end {
            self.set("tEnd", float_string(t_end));
        }
        self
    }

    pub fn with_heights(mut self, height_start: Option<f64>, height_end: Option<f64>) -> Self {
        if let Some(value) = height_start {
            self.set("heightStart", float_string(value));
        }
        if let Some(value) = height_end {
            self.set("heightEnd", float_string(value));
        }
        self
    }

    pub fn with_widths(mut self, start: Option<f64>, end: Option<f64>) -> Self {
        if let Some(value) = start {
            self.set("widthStart", float_string(value));
        }
        if let Some(value) = end {
            self.set("widthEnd", float_string(value));
        }
        self
    }

    pub fn with_lengths(mut self, start: Option<f64>, end: Option<f64>) -> Self {
        if let Some(value) = start {
            self.set("lengthStart", float_string(value));
        }
        if let Some(value) = end {
            self.set("lengthEnd", float_string(value));
        }
        self
    }

    pub fn with_radii(mut self, start: Option<f64>, end: Option<f64>) -> Self {
        if let Some(value) = start {
            self.set("radiusStart", float_string(value));
        }
        if let Some(value) = end {
            self.set("radiusEnd", float_string(value));
        }
        self
    }

    pub fn with_detach(mut self, detach: Option<bool>) -> Self {
        if let Some(detach) = detach {
            self.set("detachFromReferenceLine", bool_string(detach).to_owned());
        }
        self
    }

    pub fn with_polynomial(mut self, bt: Option<f64>, ct: Option<f64>, dt: Option<f64>) -> Self {
        for (name, value) in [("bT", bt), ("cT", ct), ("dT", dt)] {
            if let Some(value) = value {
                self.set(name, float_string(value));
            }
        }
        self
    }

    pub fn with_attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        self.set(&name, value.into());
        self
    }

    fn set(&mut self, name: &str, value: String) {
        if let Some((_, current)) = self
            .attributes
            .iter_mut()
            .find(|(candidate, _)| candidate == name)
        {
            *current = value;
        } else {
            self.attributes.push((name.to_owned(), value));
        }
    }

    pub fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("repeat");
        for (name, value) in &self.attributes {
            element.add_attr(name, value.clone());
        }
        element
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Corner {
    Local(CornerLocal),
    Road(CornerRoad),
}

impl Corner {
    pub fn id(&self) -> Option<i32> {
        match self {
            Self::Local(corner) => corner.id,
            Self::Road(corner) => corner.id,
        }
    }

    fn to_element(&self) -> XmlElement {
        match self {
            Self::Local(corner) => corner.to_element(),
            Self::Road(corner) => corner.to_element(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CornerLocal {
    u: f64,
    v: f64,
    z: f64,
    height: f64,
    id: Option<i32>,
    base: XodrBase,
}

impl CornerLocal {
    pub fn new(u: f64, v: f64, z: f64, height: f64, id: Option<i32>) -> Self {
        Self {
            u,
            v,
            z,
            height,
            id,
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("u".to_owned(), float_string(self.u)),
            ("v".to_owned(), float_string(self.v)),
            ("z".to_owned(), float_string(self.z)),
            ("height".to_owned(), float_string(self.height)),
        ];
        if let Some(id) = self.id {
            attributes.push(("id".to_owned(), id.to_string()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("cornerLocal");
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
pub struct CornerRoad {
    s: f64,
    t: f64,
    dz: f64,
    height: f64,
    id: Option<i32>,
    base: XodrBase,
}

impl CornerRoad {
    pub fn new(s: f64, t: f64, dz: f64, height: f64, id: Option<i32>) -> Self {
        Self {
            s,
            t,
            dz,
            height,
            id,
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("s".to_owned(), float_string(self.s)),
            ("t".to_owned(), float_string(self.t)),
            ("dz".to_owned(), float_string(self.dz)),
            ("height".to_owned(), float_string(self.height)),
        ];
        if let Some(id) = self.id {
            attributes.push(("id".to_owned(), id.to_string()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("cornerRoad");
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
pub struct CurveLocal {
    u: f64,
    v: f64,
    z: f64,
    height: f64,
    length: f64,
    heading: f64,
    geometry: GeometryType,
    id: Option<i32>,
    base: XodrBase,
}

impl CurveLocal {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        u: f64,
        v: f64,
        z: f64,
        height: f64,
        length: f64,
        heading: f64,
        geometry: GeometryType,
        id: Option<i32>,
    ) -> Result<Self, Error> {
        if !matches!(
            geometry,
            GeometryType::Line(_) | GeometryType::Arc(_) | GeometryType::ParamPoly3(_)
        ) {
            return Err(Error::validation(
                "geometry must be a Line, Arc, or ParamPoly3",
            ));
        }
        if length <= 0.0 || height < 0.0 || id.is_some_and(|id| id < 0) {
            return Err(Error::validation(
                "Curve length must be positive; height and ID must be non-negative",
            ));
        }
        Ok(Self {
            u,
            v,
            z,
            height,
            length,
            heading,
            geometry,
            id,
            base: XodrBase::new(),
        })
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("u".to_owned(), float_string(self.u)),
            ("v".to_owned(), float_string(self.v)),
            ("z".to_owned(), float_string(self.z)),
            ("height".to_owned(), float_string(self.height)),
            ("length".to_owned(), float_string(self.length)),
            ("hdg".to_owned(), float_string(self.heading)),
        ];
        if let Some(id) = self.id {
            attributes.push(("id".to_owned(), id.to_string()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("curveLocal");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        element.add_child(self.geometry.to_element());
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Marking {
    color: RoadMarkColor,
    line_length: f64,
    side: SideType,
    space_length: f64,
    start_offset: f64,
    stop_offset: f64,
    weight: Option<RoadMarkWeight>,
    width: Option<f64>,
    z_offset: Option<f64>,
    corner_references: Vec<i32>,
    base: XodrBase,
}

impl Marking {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        color: RoadMarkColor,
        line_length: f64,
        side: SideType,
        space_length: f64,
        start_offset: f64,
        stop_offset: f64,
        weight: Option<RoadMarkWeight>,
        width: Option<f64>,
        z_offset: Option<f64>,
    ) -> Self {
        Self {
            color,
            line_length,
            side,
            space_length,
            start_offset,
            stop_offset,
            weight,
            width,
            z_offset,
            corner_references: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn add_corner_reference(&mut self, id: i32) -> &mut Self {
        self.corner_references.push(id);
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("color".to_owned(), self.color.as_str().to_owned()),
            ("lineLength".to_owned(), float_string(self.line_length)),
            ("side".to_owned(), self.side.as_str().to_owned()),
            ("spaceLength".to_owned(), float_string(self.space_length)),
            ("startOffset".to_owned(), float_string(self.start_offset)),
            ("stopOffset".to_owned(), float_string(self.stop_offset)),
        ];
        if let Some(weight) = self.weight {
            attributes.push(("weight".to_owned(), weight.as_str().to_owned()));
        }
        if let Some(width) = self.width {
            attributes.push(("width".to_owned(), float_string(width)));
        }
        if let Some(z_offset) = self.z_offset {
            attributes.push(("zOffset".to_owned(), float_string(z_offset)));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("marking");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for reference in &self.corner_references {
            element.add_child(XmlElement::new("cornerReference").attr("id", reference.to_string()));
        }
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    closed: Option<bool>,
    fill_type: Option<FillType>,
    lane_type: Option<LaneType>,
    outer: Option<bool>,
    id: Option<i32>,
    corners: Vec<Corner>,
    curves: Vec<CurveLocal>,
    markings: Vec<Marking>,
    base: XodrBase,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            closed: None,
            fill_type: None,
            lane_type: None,
            outer: None,
            id: None,
            corners: Vec::new(),
            curves: Vec::new(),
            markings: Vec::new(),
            base: XodrBase::new(),
        }
    }
}

impl Outline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_attributes(
        mut self,
        closed: Option<bool>,
        fill_type: Option<FillType>,
        lane_type: Option<LaneType>,
        outer: Option<bool>,
        id: Option<i32>,
    ) -> Self {
        self.closed = closed;
        self.fill_type = fill_type;
        self.lane_type = lane_type;
        self.outer = outer;
        self.id = id;
        self
    }

    pub fn add_corner(&mut self, corner: Corner) -> Result<&mut Self, Error> {
        if !self.curves.is_empty() {
            return Err(Error::named_exception(
                "GeneralIssueInputArguments",
                "Cannot mix outline corners and curves",
            ));
        }
        if let Some(first) = self.corners.first()
            && std::mem::discriminant(first) != std::mem::discriminant(&corner)
        {
            return Err(Error::named_exception(
                "GeneralIssueInputArguments",
                "Mix of cornertypes not allowed. ",
            ));
        }
        self.corners.push(corner);
        Ok(self)
    }

    pub fn add_curve(&mut self, curve: CurveLocal) -> Result<&mut Self, Error> {
        if !self.corners.is_empty() {
            return Err(Error::named_exception(
                "GeneralIssueInputArguments",
                "Cannot mix outline corners and curves",
            ));
        }
        self.curves.push(curve);
        Ok(self)
    }

    pub fn add_marking(&mut self, marking: Marking) -> &mut Self {
        self.markings.push(marking);
        self
    }

    pub fn corner_ids(&self) -> Vec<i32> {
        self.corners.iter().filter_map(Corner::id).collect()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(closed) = self.closed {
            attributes.push(("closed".to_owned(), bool_string(closed).to_owned()));
        }
        if let Some(outer) = self.outer {
            attributes.push(("outer".to_owned(), bool_string(outer).to_owned()));
        }
        if let Some(fill_type) = self.fill_type {
            attributes.push(("fillType".to_owned(), fill_type.as_str().to_owned()));
        }
        if let Some(lane_type) = self.lane_type {
            attributes.push(("laneType".to_owned(), lane_type.as_str().to_owned()));
        }
        if let Some(id) = self.id {
            attributes.push(("id".to_owned(), id.to_string()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("outline");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for corner in &self.corners {
            element.add_child(corner.to_element());
        }
        for curve in &self.curves {
            element.add_child(curve.to_element());
        }
        if !self.markings.is_empty() {
            let mut markings = XmlElement::new("markings");
            for marking in &self.markings {
                markings.add_child(marking.to_element());
            }
            element.add_child(markings);
        }
        element
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParkingSpace {
    access: Option<Access>,
    restrictions: Option<String>,
    base: XodrBase,
}

impl ParkingSpace {
    pub fn new(access: Option<Access>, restrictions: Option<String>) -> Self {
        Self {
            access,
            restrictions,
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(access) = self.access {
            attributes.push(("access".to_owned(), access.as_str().to_owned()));
        }
        if let Some(restrictions) = &self.restrictions {
            attributes.push(("restrictions".to_owned(), restrictions.clone()));
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("parkingSpace");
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
pub enum SkeletonVertex {
    Local {
        u: Option<f64>,
        v: Option<f64>,
        z: Option<f64>,
        id: Option<i32>,
        radius: Option<f64>,
        intersection: Option<bool>,
    },
    Road {
        s: Option<f64>,
        t: Option<f64>,
        dz: Option<f64>,
        id: Option<i32>,
        radius: Option<f64>,
        intersection: Option<bool>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VertexLocal {
    pub u: Option<f64>,
    pub v: Option<f64>,
    pub z: Option<f64>,
    pub id: Option<i32>,
    pub radius: Option<f64>,
    pub intersection_point: Option<bool>,
}

impl From<VertexLocal> for SkeletonVertex {
    fn from(value: VertexLocal) -> Self {
        Self::Local {
            u: value.u,
            v: value.v,
            z: value.z,
            id: value.id,
            radius: value.radius,
            intersection: value.intersection_point,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VertexRoad {
    pub s: Option<f64>,
    pub t: Option<f64>,
    pub dz: Option<f64>,
    pub id: Option<i32>,
    pub radius: Option<f64>,
    pub intersection_point: Option<bool>,
}

impl From<VertexRoad> for SkeletonVertex {
    fn from(value: VertexRoad) -> Self {
        Self::Road {
            s: value.s,
            t: value.t,
            dz: value.dz,
            id: value.id,
            radius: value.radius,
            intersection: value.intersection_point,
        }
    }
}

impl SkeletonVertex {
    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        match self {
            Self::Local {
                u,
                v,
                z,
                id,
                radius,
                intersection,
            } => {
                if let Some(id) = id {
                    attributes.push(("id".to_owned(), id.to_string()));
                }
                if let Some(value) = u {
                    attributes.push(("u".to_owned(), float_string(*value)));
                }
                if let Some(value) = v {
                    attributes.push(("v".to_owned(), float_string(*value)));
                }
                if let Some(value) = z {
                    attributes.push(("z".to_owned(), float_string(*value)));
                }
                if let Some(value) = radius {
                    attributes.push(("radius".to_owned(), float_string(*value)));
                }
                if let Some(value) = intersection {
                    attributes.push((
                        "intersectionPoint".to_owned(),
                        bool_string(*value).to_owned(),
                    ));
                }
            }
            Self::Road {
                s,
                t,
                dz,
                id,
                radius,
                intersection,
            } => {
                if let Some(id) = id {
                    attributes.push(("id".to_owned(), id.to_string()));
                }
                for (name, value) in [("s", s), ("t", t), ("dz", dz)] {
                    if let Some(value) = value {
                        attributes.push((name.to_owned(), float_string(*value)));
                    }
                }
                if let Some(value) = radius {
                    attributes.push(("radius".to_owned(), float_string(*value)));
                }
                if let Some(value) = intersection {
                    attributes.push((
                        "intersectionPoint".to_owned(),
                        bool_string(*value).to_owned(),
                    ));
                }
            }
        }
        attributes
    }

    pub fn to_element(&self) -> XmlElement {
        let tag = match self {
            Self::Local { .. } => "vertexLocal",
            Self::Road { .. } => "vertexRoad",
        };
        let mut element = XmlElement::new(tag);
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        element
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkeletonPolyline {
    id: Option<i32>,
    vertices: Vec<SkeletonVertex>,
    base: XodrBase,
}

impl SkeletonPolyline {
    pub fn new(id: Option<i32>) -> Self {
        Self {
            id,
            vertices: Vec::new(),
            base: XodrBase::new(),
        }
    }

    pub fn add_vertex(&mut self, vertex: SkeletonVertex) -> Result<&mut Self, Error> {
        if let Some(first) = self.vertices.first()
            && std::mem::discriminant(first) != std::mem::discriminant(&vertex)
        {
            return Err(Error::named_exception(
                "GeneralIssueInputArguments",
                "Mix of skeleton vertex types not allowed",
            ));
        }
        self.vertices.push(vertex);
        Ok(self)
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        self.id
            .map(|id| vec![("id".to_owned(), id.to_string())])
            .unwrap_or_default()
    }

    pub fn vertices(&self) -> &[SkeletonVertex] {
        &self.vertices
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        if self.vertices.len() < 2 {
            return Err(Error::validation(
                "A skeleton polyline requires at least two vertices",
            ));
        }
        let mut element = XmlElement::new("polyline");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        for vertex in &self.vertices {
            element.add_child(vertex.to_element());
        }
        self.base.append_to(&mut element);
        Ok(element)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Skeleton {
    polylines: Vec<SkeletonPolyline>,
    base: XodrBase,
}

impl Skeleton {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_polyline(&mut self, polyline: SkeletonPolyline) -> &mut Self {
        self.polylines.push(polyline);
        self
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        if self.polylines.is_empty() {
            return Err(Error::validation(
                "A skeleton requires at least one polyline",
            ));
        }
        let mut element = XmlElement::new("skeleton");
        for polyline in &self.polylines {
            element.add_child(polyline.to_element()?);
        }
        self.base.append_to(&mut element);
        Ok(element)
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoadObject {
    s: f64,
    t: f64,
    id: Option<String>,
    type_name: String,
    subtype: Option<String>,
    dynamic: Dynamic,
    name: Option<String>,
    z_offset: f64,
    orientation: Orientation,
    heading: f64,
    pitch: f64,
    roll: f64,
    width: Option<f64>,
    length: Option<f64>,
    height: Option<f64>,
    radius: Option<f64>,
    valid_length: Option<f64>,
    temporary: Option<bool>,
    invalidated: Option<bool>,
    repeats: Vec<ObjectRepeat>,
    validity: Option<Validity>,
    outlines: Vec<Outline>,
    markings: Vec<Marking>,
    materials: Vec<Vec<(String, String)>>,
    parking_space: Option<ParkingSpace>,
    skeleton: Option<Skeleton>,
    base: XodrBase,
}

impl RoadObject {
    pub fn new(s: f64, t: f64, type_name: impl Into<String>) -> Self {
        Self {
            s,
            t,
            id: None,
            type_name: type_name.into(),
            subtype: None,
            dynamic: Dynamic::No,
            name: None,
            z_offset: 0.0,
            orientation: Orientation::None,
            heading: 0.0,
            pitch: 0.0,
            roll: 0.0,
            width: None,
            length: None,
            height: None,
            radius: None,
            valid_length: None,
            temporary: None,
            invalidated: None,
            repeats: Vec::new(),
            validity: None,
            outlines: Vec::new(),
            markings: Vec::new(),
            materials: Vec::new(),
            parking_space: None,
            skeleton: None,
            base: XodrBase::new(),
        }
    }

    pub fn from_type(s: f64, t: f64, object_type: ObjectType) -> Self {
        Self::new(s, t, object_type.as_str())
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_subtype(mut self, subtype: impl Into<String>) -> Self {
        self.subtype = Some(subtype.into());
        self
    }

    pub fn with_dynamic(mut self, dynamic: Dynamic) -> Self {
        self.dynamic = dynamic;
        self
    }

    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    pub fn z_offset(&self) -> f64 {
        self.z_offset
    }

    pub fn height(&self) -> Option<f64> {
        self.height
    }

    pub fn with_flags(mut self, temporary: Option<bool>, invalidated: Option<bool>) -> Self {
        self.temporary = temporary;
        self.invalidated = invalidated;
        self
    }

    pub fn with_dimensions(
        mut self,
        width: Option<f64>,
        length: Option<f64>,
        height: Option<f64>,
        radius: Option<f64>,
        valid_length: Option<f64>,
    ) -> Self {
        if radius.is_some() && (width.is_some() || length.is_some()) {
            self.width = None;
            self.length = None;
        } else {
            self.width = width.or_else(|| length.map(|_| 0.0));
            self.length = length.or_else(|| width.map(|_| 0.0));
        }
        self.height = height;
        self.radius = radius;
        self.valid_length = valid_length;
        self
    }

    pub fn with_pose(mut self, z_offset: f64, heading: f64, pitch: f64, roll: f64) -> Self {
        self.z_offset = z_offset;
        self.heading = heading;
        self.pitch = pitch;
        self.roll = roll;
        self
    }

    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn id_mut(&mut self) -> &mut Option<String> {
        &mut self.id
    }

    pub fn set_id(&mut self, id: Option<String>) {
        self.id = id;
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn s(&self) -> f64 {
        self.s
    }

    pub fn t(&self) -> f64 {
        self.t
    }

    pub fn set_pose(&mut self, s: f64, t: f64, heading: f64) {
        self.s = s;
        self.t = t;
        self.heading = heading;
    }

    pub fn add_repeat(&mut self, repeat: ObjectRepeat) -> &mut Self {
        self.repeats.push(repeat);
        self
    }

    pub fn add_validity(
        &mut self,
        from_lane: i32,
        to_lane: i32,
        layer: Option<LaneLayer>,
    ) -> Result<&mut Self, Error> {
        if self.validity.is_some() {
            return Err(Error::validation("only one validity is allowed"));
        }
        self.validity = Some(Validity::new(from_lane, to_lane, layer));
        Ok(self)
    }

    pub fn add_outline(&mut self, outline: Outline) -> &mut Self {
        self.outlines.push(outline);
        self
    }

    pub fn add_parking_space(&mut self, parking_space: ParkingSpace) -> &mut Self {
        self.parking_space = Some(parking_space);
        self
    }

    pub fn add_marking(&mut self, marking: Marking) -> &mut Self {
        self.markings.push(marking);
        self
    }

    pub fn set_skeleton(&mut self, skeleton: Skeleton) -> &mut Self {
        self.skeleton = Some(skeleton);
        self
    }

    pub fn add_material(
        &mut self,
        friction: Option<f64>,
        color: Option<RoadMarkColor>,
        roughness: Option<f64>,
        surface: Option<String>,
    ) -> &mut Self {
        let mut attributes = Vec::new();
        if let Some(friction) = friction {
            attributes.push(("friction".to_owned(), float_string(friction)));
        }
        if let Some(color) = color {
            attributes.push(("roadMarkColor".to_owned(), color.as_str().to_owned()));
        }
        if let Some(roughness) = roughness {
            attributes.push(("roughness".to_owned(), float_string(roughness)));
        }
        if let Some(surface) = surface {
            attributes.push(("surface".to_owned(), surface));
        }
        self.materials.push(attributes);
        self
    }

    pub fn base_mut(&mut self) -> &mut XodrBase {
        &mut self.base
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            (
                "id".to_owned(),
                self.id.clone().unwrap_or_else(|| "None".to_owned()),
            ),
            ("s".to_owned(), float_string(self.s)),
            ("t".to_owned(), float_string(self.t)),
            (
                "subtype".to_owned(),
                self.subtype.clone().unwrap_or_else(|| "None".to_owned()),
            ),
            ("dynamic".to_owned(), self.dynamic.as_str().to_owned()),
        ];
        if let Some(temporary) = self.temporary {
            attributes.push(("temporary".to_owned(), bool_string(temporary).to_owned()));
        }
        if let Some(invalidated) = self.invalidated {
            attributes.push((
                "invalidated".to_owned(),
                bool_string(invalidated).to_owned(),
            ));
        }
        attributes.extend([
            ("zOffset".to_owned(), float_string(self.z_offset)),
            ("pitch".to_owned(), float_string(self.pitch)),
            ("roll".to_owned(), float_string(self.roll)),
        ]);
        if let Some(width) = self.width {
            attributes.push(("width".to_owned(), float_string(width)));
        }
        if let Some(height) = self.height {
            attributes.push(("height".to_owned(), float_string(height)));
        }
        if let Some(length) = self.length {
            attributes.push(("length".to_owned(), float_string(length)));
        }
        if let Some(name) = &self.name {
            attributes.push(("name".to_owned(), name.clone()));
        }
        attributes.extend([
            ("type".to_owned(), self.type_name.clone()),
            (
                "orientation".to_owned(),
                orientation_wire(self.orientation).to_owned(),
            ),
        ]);
        if let Some(valid_length) = self.valid_length {
            attributes.push(("validLength".to_owned(), float_string(valid_length)));
        }
        attributes.push(("hdg".to_owned(), float_string(self.heading)));
        if let Some(radius) = self.radius {
            attributes.push(("radius".to_owned(), float_string(radius)));
        } else if let (Some(width), Some(length)) = (self.width, self.length) {
            attributes.push(("width".to_owned(), float_string(width)));
            attributes.push(("length".to_owned(), float_string(length)));
        }
        let mut seen = std::collections::HashSet::new();
        attributes.retain(|(name, _)| seen.insert(name.clone()));
        attributes
    }

    pub fn to_element(&self) -> Result<XmlElement, Error> {
        let valid_corner_ids: std::collections::HashSet<i32> =
            self.outlines.iter().flat_map(Outline::corner_ids).collect();
        for marking in &self.markings {
            for reference in &marking.corner_references {
                if !valid_corner_ids.contains(reference) {
                    return Err(Error::validation(format!(
                        "Marking references corner id {reference} which does not exist in outlines."
                    )));
                }
            }
        }
        let mut element = XmlElement::new("object");
        for (name, value) in self.attributes() {
            element.add_attr(name, value);
        }
        self.base.append_to(&mut element);
        for repeat in &self.repeats {
            element.add_child(repeat.to_element());
        }
        if let Some(validity) = &self.validity {
            element.add_child(validity.to_element());
        }
        if let Some(parking_space) = &self.parking_space {
            element.add_child(parking_space.to_element());
        }
        if !self.outlines.is_empty() {
            let mut outlines = XmlElement::new("outlines");
            for outline in &self.outlines {
                outlines.add_child(outline.to_element());
            }
            element.add_child(outlines);
        }
        if !self.markings.is_empty() {
            let mut markings = XmlElement::new("markings");
            for marking in &self.markings {
                markings.add_child(marking.to_element());
            }
            element.add_child(markings);
        }
        for material in &self.materials {
            let mut child = XmlElement::new("material");
            for (name, value) in material {
                child.add_attr(name, value.clone());
            }
            element.add_child(child);
        }
        if let Some(skeleton) = &self.skeleton {
            element.add_child(skeleton.to_element()?);
        }
        Ok(element)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tunnel {
    s: f64,
    length: f64,
    id: String,
    name: String,
    tunnel_type: TunnelType,
    daylight: f64,
    lighting: f64,
    base: XodrBase,
}

impl Tunnel {
    pub fn new(
        s: f64,
        length: f64,
        id: impl Into<String>,
        name: impl Into<String>,
        tunnel_type: TunnelType,
        daylight: f64,
        lighting: f64,
    ) -> Self {
        Self {
            s,
            length,
            id: id.into(),
            name: name.into(),
            tunnel_type,
            daylight,
            lighting,
            base: XodrBase::new(),
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("s".to_owned(), float_string(self.s)),
            ("length".to_owned(), float_string(self.length)),
            ("id".to_owned(), self.id.clone()),
            ("name".to_owned(), self.name.clone()),
            ("type".to_owned(), self.tunnel_type.as_str().to_owned()),
            ("daylight".to_owned(), float_string(self.daylight)),
            ("lighting".to_owned(), float_string(self.lighting)),
        ]
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    pub fn to_element(&self) -> XmlElement {
        let mut element = XmlElement::new("tunnel");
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
