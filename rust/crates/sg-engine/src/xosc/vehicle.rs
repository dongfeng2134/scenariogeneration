use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::axle::Axle;
use super::axles::Axles;
use super::bounding_box::BoundingBox;
use super::diagnostics::{RenderedXml, Warning};
use super::dynamics_constraints::DynamicsConstraints;
use super::entity_ref::EntityRef;
use super::enums::{Role, VehicleCategory};
use super::hitch_coupler::HitchCoupler;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter::Parameter;
use super::parameter_declarations::ParameterDeclarations;
use super::properties::Properties;
use super::scenario_object::ScenarioObject;
use super::version::OpenScenarioVersion;

/// Trailer reference or inline ScenarioObject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VehicleTrailer {
    Reference(String),
    ScenarioObject(Box<ScenarioObject>),
}

/// OpenSCENARIO Vehicle catalog entity.
#[derive(Debug, Clone)]
pub struct Vehicle {
    name: String,
    vehicle_type: VehicleCategory,
    bounding_box: BoundingBox,
    axles: Axles,
    dynamics: DynamicsConstraints,
    properties: Properties,
    parameters: ParameterDeclarations,
    mass: Option<NumericValue>,
    model3d: Option<String>,
    role: Option<Role>,
    trailer_hitch: Option<HitchCoupler>,
    trailer_coupler: Option<HitchCoupler>,
    trailer: Option<VehicleTrailer>,
}

impl Vehicle {
    pub fn new(
        name: impl Into<String>,
        vehicle_type: VehicleCategory,
        bounding_box: BoundingBox,
        axles: Axles,
        dynamics: DynamicsConstraints,
    ) -> Self {
        Self {
            name: name.into(),
            vehicle_type,
            bounding_box,
            axles,
            dynamics,
            properties: Properties::new(),
            parameters: ParameterDeclarations::new(),
            mass: None,
            model3d: None,
            role: None,
            trailer_hitch: None,
            trailer_coupler: None,
            trailer: None,
        }
    }

    pub fn with_mass(mut self, mass: NumericValue) -> Self {
        self.mass = Some(mass);
        self
    }

    pub fn with_model3d(mut self, model3d: impl Into<String>) -> Self {
        self.model3d = Some(model3d.into());
        self
    }

    pub fn with_role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    pub fn with_trailer_hitch(mut self, hitch: HitchCoupler) -> Self {
        self.trailer_hitch = Some(hitch);
        self
    }

    pub fn with_trailer_coupler(mut self, coupler: HitchCoupler) -> Self {
        self.trailer_coupler = Some(coupler);
        self
    }

    pub fn with_trailer(mut self, trailer: VehicleTrailer) -> Self {
        self.trailer = Some(trailer);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn vehicle_type(&self) -> &VehicleCategory {
        &self.vehicle_type
    }

    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    pub fn axles(&self) -> &Axles {
        &self.axles
    }

    pub fn dynamics(&self) -> &DynamicsConstraints {
        &self.dynamics
    }

    pub fn mass(&self) -> Option<&NumericValue> {
        self.mass.as_ref()
    }

    pub fn model3d(&self) -> Option<&str> {
        self.model3d.as_deref()
    }

    pub fn role(&self) -> Option<&Role> {
        self.role.as_ref()
    }

    pub fn trailer_hitch(&self) -> Option<&HitchCoupler> {
        self.trailer_hitch.as_ref()
    }

    pub fn trailer_coupler(&self) -> Option<&HitchCoupler> {
        self.trailer_coupler.as_ref()
    }

    pub fn trailer(&self) -> Option<&VehicleTrailer> {
        self.trailer.as_ref()
    }

    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    pub fn parameters(&self) -> &ParameterDeclarations {
        &self.parameters
    }

    pub fn add_axle(&mut self, axle: Axle) -> &mut Self {
        self.axles.add_additional_axle(axle);
        self
    }

    pub fn add_property(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.properties.add_property(name, value);
        self
    }

    pub fn add_property_file(&mut self, filename: impl Into<String>) -> &mut Self {
        self.properties.add_file(filename);
        self
    }

    pub fn add_parameter(&mut self, parameter: Parameter) -> &mut Self {
        self.parameters.add_parameter(parameter);
        self
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let exact_1_0 = version == OpenScenarioVersion::new(1, 0);
        let mut attributes = vec![
            ("name".to_owned(), self.name.clone()),
            (
                "vehicleCategory".to_owned(),
                self.vehicle_type.wire_name(version)?.0.to_owned(),
            ),
        ];
        if self.mass.as_ref().is_some_and(NumericValue::is_truthy) {
            if exact_1_0 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "Mass of a vehcile was introduced in OSC 1.1",
                ));
            }
            attributes.push((
                "mass".to_owned(),
                self.mass
                    .as_ref()
                    .map(NumericValue::python_string)
                    .unwrap_or_default(),
            ));
        }
        if let Some(model3d) = &self.model3d
            && !model3d.is_empty()
        {
            if exact_1_0 {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "model3d of a vehcile was introduced in OSC 1.1",
                ));
            }
            attributes.push(("model3d".to_owned(), model3d.clone()));
        }
        if let Some(role) = &self.role {
            if 1 >= version.major() && 1 >= version.minor() {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "the role of a vehcile was introduced in OSC 1.1",
                ));
            }
            attributes.push(("role".to_owned(), role.wire_name(version)?.0.to_owned()));
        }
        Ok(attributes)
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to(&mut writer, version, &mut warnings)?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(root: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if !root.has_tag_name("Vehicle") {
            return Err(Error::new(
                ErrorCode::Xml,
                format!(
                    "expected XML element `Vehicle`, found `{}`",
                    root.tag_name().name()
                ),
            ));
        }
        let name = required_attribute(root, "name")?;
        let vehicle_type = VehicleCategory::parse(required_attribute(root, "vehicleCategory")?)?;
        let mass = root
            .attribute("mass")
            .map(NumericValue::parse)
            .transpose()?;
        let model3d = root.attribute("model3d").map(str::to_owned);
        let role = root.attribute("role").map(Role::parse).transpose()?;

        let mut parameters = ParameterDeclarations::new();
        let mut bounding_box = None;
        let mut properties = Properties::new();
        let mut dynamics = None;
        let mut axles = None;
        let mut trailer_hitch = None;
        let mut trailer_coupler = None;
        let mut trailer = None;
        for child in root.children().filter(roxmltree::Node::is_element) {
            if child.has_tag_name("ParameterDeclarations") {
                parameters = ParameterDeclarations::parse_node(child)?;
            } else if child.has_tag_name("BoundingBox") {
                bounding_box = Some(BoundingBox::parse_node(child)?);
            } else if child.has_tag_name("Properties") {
                properties = Properties::parse_node(child)?;
            } else if child.has_tag_name("Performance") {
                dynamics = Some(DynamicsConstraints::parse_node(child)?);
            } else if child.has_tag_name("Axles") {
                axles = Some(Axles::parse_node(child)?);
            } else if child.has_tag_name("TrailerHitch") {
                trailer_hitch = Some(HitchCoupler::parse_node(child)?);
            } else if child.has_tag_name("TrailerCoupler") {
                trailer_coupler = Some(HitchCoupler::parse_node(child)?);
            } else if child.has_tag_name("Trailer") {
                if let Some(object) = child
                    .children()
                    .find(|node| node.is_element() && node.has_tag_name("Trailer"))
                {
                    trailer = Some(VehicleTrailer::ScenarioObject(Box::new(
                        ScenarioObject::parse_node(object)?,
                    )));
                } else {
                    let reference = child
                        .children()
                        .find(|node| node.is_element() && node.has_tag_name("TrailerRef"))
                        .ok_or_else(|| Error::missing_field("TrailerRef", "Trailer"))?;
                    trailer = Some(VehicleTrailer::Reference(
                        EntityRef::parse_node(reference)?.entity().to_owned(),
                    ));
                }
            }
        }

        let bounding_box =
            bounding_box.ok_or_else(|| Error::missing_field("BoundingBox", "Vehicle"))?;
        let dynamics = dynamics.ok_or_else(|| Error::missing_field("Performance", "Vehicle"))?;
        let axles = axles.ok_or_else(|| Error::missing_field("Axles", "Vehicle"))?;

        let mut vehicle = Self::new(name, vehicle_type, bounding_box, axles, dynamics);
        vehicle.parameters = parameters;
        vehicle.properties = properties;
        vehicle.mass = mass;
        vehicle.model3d = model3d;
        vehicle.role = role;
        vehicle.trailer_hitch = trailer_hitch;
        vehicle.trailer_coupler = trailer_coupler;
        vehicle.trailer = trailer;
        Ok(vehicle)
    }

    pub(crate) fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        let attributes = self.attributes(version)?;
        let mut root = BytesStart::new("Vehicle");
        for (name, value) in attributes {
            root.push_attribute((name.as_str(), value.as_str()));
        }
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write Vehicle: {error}")))?;
        self.parameters.write_to(writer, version, warnings)?;
        self.bounding_box.write_to(writer)?;
        self.dynamics.write_to(writer, "Performance", version)?;
        self.axles.write_to(writer, version)?;
        self.properties.write_to(writer, version)?;
        if let Some(hitch) = &self.trailer_hitch {
            hitch.write_to(writer, "Hitch", version)?;
        }
        if let Some(coupler) = &self.trailer_coupler {
            coupler.write_to(writer, "Coupler", version)?;
        }
        if let Some(trailer) = &self.trailer {
            writer
                .write_event(Event::Start(BytesStart::new("Trailer")))
                .map_err(|error| Error::xml(format!("failed to write Trailer: {error}")))?;
            match trailer {
                VehicleTrailer::Reference(reference) => {
                    EntityRef::new(reference).write_to(writer, "TrailerRef")?;
                }
                VehicleTrailer::ScenarioObject(object) => {
                    object.write_to_named(writer, "Trailer", version, warnings)?;
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("Trailer")))
                .map_err(|error| Error::xml(format!("failed to write Trailer: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Vehicle")))
            .map_err(|error| Error::xml(format!("failed to write Vehicle: {error}")))
    }
}

impl PartialEq for Vehicle {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.vehicle_type == other.vehicle_type
            && self.bounding_box == other.bounding_box
            && self.axles == other.axles
            && self.dynamics == other.dynamics
            && self.properties == other.properties
            && self.parameters == other.parameters
            && self.mass.as_ref().map(NumericValue::python_string)
                == other.mass.as_ref().map(NumericValue::python_string)
            && self.model3d == other.model3d
            && self.role == other.role
            && self.trailer_hitch == other.trailer_hitch
            && self.trailer_coupler == other.trailer_coupler
            && self.trailer == other.trailer
    }
}

impl Eq for Vehicle {}
