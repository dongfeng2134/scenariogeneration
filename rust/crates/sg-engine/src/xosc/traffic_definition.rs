use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::catalog_reference::CatalogReference;
use super::controller::Controller;
use super::diagnostics::RenderedXml;
use super::enums::{Role, VehicleCategory};
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::scenario_object::ControllerEntry;
use super::version::OpenScenarioVersion;

/// Traffic category/controller/role distributions.
#[derive(Debug, Clone)]
pub struct TrafficDefinition {
    name: String,
    vehicle_categories: Vec<VehicleCategory>,
    vehicle_weights: Vec<String>,
    controllers: Vec<ControllerEntry>,
    controller_weights: Vec<String>,
    vehicle_roles: Vec<Role>,
    vehicle_role_weights: Vec<NumericValue>,
}

impl TrafficDefinition {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            vehicle_categories: Vec::new(),
            vehicle_weights: Vec::new(),
            controllers: Vec::new(),
            controller_weights: Vec::new(),
            vehicle_roles: Vec::new(),
            vehicle_role_weights: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn add_vehicle(
        &mut self,
        category: VehicleCategory,
        weight: impl Into<String>,
    ) -> &mut Self {
        self.vehicle_categories.push(category);
        self.vehicle_weights.push(weight.into());
        self
    }

    pub fn add_controller(
        &mut self,
        controller: ControllerEntry,
        weight: impl Into<String>,
    ) -> &mut Self {
        self.controllers.push(controller);
        self.controller_weights.push(weight.into());
        self
    }

    pub fn add_vehicle_role(&mut self, role: Role, weight: NumericValue) -> &mut Self {
        self.vehicle_roles.push(role);
        self.vehicle_role_weights.push(weight);
        self
    }

    pub fn attributes(&self) -> Vec<(&str, &str)> {
        vec![("name", self.name())]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<RenderedXml, Error> {
        if self.controllers.is_empty() {
            return Err(Error::validation(
                "No controllers defined for the TrafficDefinition",
            ));
        }
        if self.vehicle_categories.is_empty() {
            return Err(Error::validation(
                "No Vehicles defined for the TrafficDefinition",
            ));
        }
        if !self.vehicle_roles.is_empty() && version.minor() < 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "VehicleRoleDistribution was added in OSC V1.2",
            ));
        }

        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        let mut root = BytesStart::new("TrafficDefinition");
        root.push_attribute(("name", self.name.as_str()));
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write TrafficDefinition: {error}")))?;

        writer
            .write_event(Event::Start(BytesStart::new("VehicleCategoryDistribution")))
            .map_err(|error| {
                Error::xml(format!(
                    "failed to write VehicleCategoryDistribution: {error}"
                ))
            })?;
        for (category, weight) in self.vehicle_categories.iter().zip(&self.vehicle_weights) {
            let mut entry = BytesStart::new("VehicleCategoryDistributionEntry");
            entry.push_attribute(("category", category.wire_name(version)?.0));
            entry.push_attribute(("weight", weight.as_str()));
            writer.write_event(Event::Empty(entry)).map_err(|error| {
                Error::xml(format!(
                    "failed to write VehicleCategoryDistributionEntry: {error}"
                ))
            })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("VehicleCategoryDistribution")))
            .map_err(|error| {
                Error::xml(format!(
                    "failed to write VehicleCategoryDistribution: {error}"
                ))
            })?;

        writer
            .write_event(Event::Start(BytesStart::new("ControllerDistribution")))
            .map_err(|error| {
                Error::xml(format!("failed to write ControllerDistribution: {error}"))
            })?;
        for (controller, weight) in self.controllers.iter().zip(&self.controller_weights) {
            let mut entry = BytesStart::new("ControllerDistributionEntry");
            entry.push_attribute(("weight", weight.as_str()));
            writer.write_event(Event::Start(entry)).map_err(|error| {
                Error::xml(format!(
                    "failed to write ControllerDistributionEntry: {error}"
                ))
            })?;
            match controller {
                ControllerEntry::Controller(controller) => {
                    controller.write_to(&mut writer, version, &mut warnings)?;
                }
                ControllerEntry::CatalogReference(reference) => {
                    reference.write_to(&mut writer, "CatalogReference")?;
                }
            }
            writer
                .write_event(Event::End(BytesEnd::new("ControllerDistributionEntry")))
                .map_err(|error| {
                    Error::xml(format!(
                        "failed to write ControllerDistributionEntry: {error}"
                    ))
                })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ControllerDistribution")))
            .map_err(|error| {
                Error::xml(format!("failed to write ControllerDistribution: {error}"))
            })?;

        if !self.vehicle_roles.is_empty() {
            writer
                .write_event(Event::Start(BytesStart::new("VehicleRoleDistribution")))
                .map_err(|error| {
                    Error::xml(format!("failed to write VehicleRoleDistribution: {error}"))
                })?;
            for (role, weight) in self.vehicle_roles.iter().zip(&self.vehicle_role_weights) {
                let mut entry = BytesStart::new("VehicleRoleDistributionEntry");
                entry.push_attribute(("role", role.wire_name(version)?.0));
                entry.push_attribute(("weight", weight.python_string().as_str()));
                writer.write_event(Event::Empty(entry)).map_err(|error| {
                    Error::xml(format!(
                        "failed to write VehicleRoleDistributionEntry: {error}"
                    ))
                })?;
            }
            writer
                .write_event(Event::End(BytesEnd::new("VehicleRoleDistribution")))
                .map_err(|error| {
                    Error::xml(format!("failed to write VehicleRoleDistribution: {error}"))
                })?;
        }

        writer
            .write_event(Event::End(BytesEnd::new("TrafficDefinition")))
            .map_err(|error| Error::xml(format!("failed to write TrafficDefinition: {error}")))?;
        let xml = String::from_utf8(writer.into_inner())
            .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
        Ok(RenderedXml::new(xml, warnings))
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        let root = document.root_element();
        let mut traffic = Self::new(required_attribute(root, "name")?);

        let vehicle_distribution = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("VehicleCategoryDistribution"))
            .ok_or_else(|| {
                Error::missing_field("VehicleCategoryDistribution", "TrafficDefinition")
            })?;
        for entry in vehicle_distribution.children().filter(|child| {
            child.is_element() && child.has_tag_name("VehicleCategoryDistributionEntry")
        }) {
            let weight = NumericValue::parse(required_attribute(entry, "weight")?)?;
            let category = VehicleCategory::parse(required_attribute(entry, "category")?)?;
            traffic.vehicle_categories.push(category);
            traffic.vehicle_weights.push(weight.python_string());
        }

        let controller_distribution = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ControllerDistribution"))
            .ok_or_else(|| Error::missing_field("ControllerDistribution", "TrafficDefinition"))?;
        for entry in controller_distribution
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ControllerDistributionEntry"))
        {
            let weight = NumericValue::parse(required_attribute(entry, "weight")?)?;
            let controller = if let Some(controller) = entry
                .children()
                .find(|child| child.is_element() && child.has_tag_name("Controller"))
            {
                ControllerEntry::Controller(Controller::parse_node(controller)?)
            } else {
                let reference = entry
                    .children()
                    .find(|child| child.is_element() && child.has_tag_name("CatalogReference"))
                    .ok_or_else(|| {
                        Error::missing_field("CatalogReference", "ControllerDistributionEntry")
                    })?;
                ControllerEntry::CatalogReference(CatalogReference::parse_node(reference)?)
            };
            traffic.controllers.push(controller);
            traffic.controller_weights.push(weight.python_string());
        }

        if let Some(role_distribution) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name("VehicleRoleDistribution"))
        {
            for entry in role_distribution.children().filter(|child| {
                child.is_element() && child.has_tag_name("VehicleRoleDistributionEntry")
            }) {
                traffic
                    .vehicle_roles
                    .push(Role::parse(required_attribute(entry, "role")?)?);
                traffic
                    .vehicle_role_weights
                    .push(NumericValue::parse(required_attribute(entry, "weight")?)?);
            }
        }
        Ok(traffic)
    }
}

impl PartialEq for TrafficDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.vehicle_categories == other.vehicle_categories
            && self.vehicle_weights == other.vehicle_weights
            && self.controllers == other.controllers
            && self.controller_weights == other.controller_weights
            && self.vehicle_roles == other.vehicle_roles
            && self
                .vehicle_role_weights
                .iter()
                .map(NumericValue::python_string)
                .collect::<Vec<_>>()
                == other
                    .vehicle_role_weights
                    .iter()
                    .map(NumericValue::python_string)
                    .collect::<Vec<_>>()
    }
}

impl Eq for TrafficDefinition {}
