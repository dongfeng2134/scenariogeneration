use quick_xml::Writer;

use crate::error::Error;

use super::super::catalog_reference::CatalogReference;
use super::super::controller::Controller;
use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::enums::AutomaticGearType;
use super::xml;

fn optional_bool_attribute(
    attributes: &mut Vec<(String, String)>,
    name: &str,
    value: Option<bool>,
) {
    if let Some(value) = value {
        attributes.push((name.to_owned(), xml::bool_string(value)));
    }
}

fn required_f64_attribute(
    node: roxmltree::Node<'_, '_>,
    name: &str,
) -> Result<NumericValue, Error> {
    NumericValue::parse(required_attribute(node, name)?)
}

fn optional_f64_attribute(
    node: roxmltree::Node<'_, '_>,
    name: &str,
) -> Result<Option<NumericValue>, Error> {
    node.attribute(name).map(NumericValue::parse).transpose()
}

/// Controller or catalog reference assigned to an entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignableController {
    Controller(Controller),
    CatalogReference(CatalogReference),
    ObjectController(ObjectController),
}

/// The direct controller payload held by an [`ObjectController`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectControllerSource {
    Controller(Controller),
    CatalogReference(CatalogReference),
}

impl AssignableController {
    fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::Controller(controller) => controller.write_to(writer, version, warnings),
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference"),
            Self::ObjectController(controller) => controller.write_to(writer, version, warnings),
        }
    }
}

/// Named controller wrapper used in OpenSCENARIO 1.3+.
#[derive(Debug, Clone)]
pub struct ObjectController {
    name: String,
    controller: ObjectControllerSource,
}

impl PartialEq for ObjectController {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}
impl Eq for ObjectController {}

impl ObjectController {
    pub fn new(name: impl Into<String>, controller: ObjectControllerSource) -> Self {
        Self {
            name: name.into(),
            controller,
        }
    }

    pub fn with_controller(name: impl Into<String>, controller: Controller) -> Self {
        Self {
            name: name.into(),
            controller: ObjectControllerSource::Controller(controller),
        }
    }

    pub fn with_catalog_reference(name: impl Into<String>, reference: CatalogReference) -> Self {
        Self {
            name: name.into(),
            controller: ObjectControllerSource::CatalogReference(reference),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn controller(&self) -> &ObjectControllerSource {
        &self.controller
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("name".to_owned(), self.name.clone())]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_to(&mut writer, version, &mut warnings)?;
        Ok((xml::finish(writer)?, warnings))
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        Self::parse_node(document.root_element(), version)
    }

    fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "ObjectController", &self.attributes())?;
        match &self.controller {
            ObjectControllerSource::Controller(controller) => {
                controller.write_to(writer, version, warnings)?;
            }
            ObjectControllerSource::CatalogReference(reference) => {
                reference.write_to(writer, "CatalogReference")?;
            }
        }
        xml::write_end(writer, "ObjectController")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let name = required_attribute(node, "name")?;
        let controller = if let Some(controller) = xml::optional_child(node, "Controller") {
            ObjectControllerSource::Controller(Controller::parse_node(controller)?)
        } else if let Some(reference) = xml::optional_child(node, "CatalogReference") {
            let reference_xml = xml::node_xml(reference)?;
            ObjectControllerSource::CatalogReference(CatalogReference::parse_xml(&reference_xml)?)
        } else {
            return Err(Error::named_exception(
                "NotAValidElement",
                "No Controller found for ObjectController",
            ));
        };
        let _ = version;
        Ok(Self::new(name, controller))
    }
}

/// Activates or deactivates controller domains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivateControllerAction {
    lateral: Option<bool>,
    longitudinal: Option<bool>,
    animation: Option<bool>,
    lighting: Option<bool>,
    controller_ref: Option<String>,
}

impl ActivateControllerAction {
    pub fn new(
        lateral: Option<bool>,
        longitudinal: Option<bool>,
        animation: Option<bool>,
        lighting: Option<bool>,
        controller_ref: Option<String>,
    ) -> Self {
        Self {
            lateral,
            longitudinal,
            animation,
            lighting,
            controller_ref,
        }
    }

    pub fn lateral(&self) -> Option<bool> {
        self.lateral
    }

    pub fn longitudinal(&self) -> Option<bool> {
        self.longitudinal
    }

    pub fn animation(&self) -> Option<bool> {
        self.animation
    }

    pub fn lighting(&self) -> Option<bool> {
        self.lighting
    }

    pub fn controller_ref(&self) -> Option<&str> {
        self.controller_ref.as_deref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        optional_bool_attribute(&mut attributes, "lateral", self.lateral);
        optional_bool_attribute(&mut attributes, "longitudinal", self.longitudinal);
        if version.minor() >= 2 {
            optional_bool_attribute(&mut attributes, "animation", self.animation);
            optional_bool_attribute(&mut attributes, "lighting", self.lighting);
        }
        if let Some(controller_ref) = &self.controller_ref {
            if version == OpenScenarioVersion::new(1, 2) {
                attributes.push(("controllerRef".to_owned(), controller_ref.clone()));
            } else if version.minor() >= 3 {
                attributes.push(("objectControllerRef".to_owned(), controller_ref.clone()));
            }
        }
        attributes
    }

    fn write_embedded(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        xml::write_empty(
            writer,
            "ActivateControllerAction",
            &self.attributes(version),
        )
    }

    fn parse_element(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let controller_ref = node
            .attribute("controllerRef")
            .or_else(|| node.attribute("objectControllerRef"))
            .map(str::to_owned);
        Ok(Self::new(
            xml::optional_bool_attr(node, "lateral")?,
            xml::optional_bool_attr(node, "longitudinal")?,
            xml::optional_bool_attr(node, "animation")?,
            xml::optional_bool_attr(node, "lighting")?,
            controller_ref,
        ))
    }
}

impl ActionCodec for ActivateControllerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        if version == OpenScenarioVersion::new(1, 0) {
            self.write_embedded(writer, version)?;
        } else {
            xml::write_start(writer, "ControllerAction", &[])?;
            self.write_embedded(writer, version)?;
            xml::write_end(writer, "ControllerAction")?;
        }
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = if let Some(controller_action) = xml::optional_child(node, "ControllerAction")
        {
            xml::child(controller_action, "ActivateControllerAction")?
        } else {
            xml::child(node, "ActivateControllerAction")?
        };
        Self::parse_element(action)
    }
}
impl_action_api!(ActivateControllerAction);

/// Assigns a controller to the reference entity.
#[derive(Debug, Clone)]
pub struct AssignControllerAction {
    controller: AssignableController,
    activate_lateral: bool,
    activate_longitudinal: bool,
    activate_lighting: bool,
    activate_animation: bool,
}

impl PartialEq for AssignControllerAction {
    fn eq(&self, other: &Self) -> bool {
        self.controller == other.controller
    }
}
impl Eq for AssignControllerAction {}

impl PartialEq<ControllerAction> for AssignControllerAction {
    fn eq(&self, other: &ControllerAction) -> bool {
        other
            .assign_controller_action
            .as_ref()
            .is_some_and(|action| action.controller == self.controller)
    }
}

impl PartialEq<AssignControllerAction> for ControllerAction {
    fn eq(&self, other: &AssignControllerAction) -> bool {
        other == self
    }
}

impl PartialEq<ControllerAction> for ActivateControllerAction {
    fn eq(&self, other: &ControllerAction) -> bool {
        other.activate_controller_action.as_ref() == Some(self)
    }
}

impl PartialEq<ActivateControllerAction> for ControllerAction {
    fn eq(&self, other: &ActivateControllerAction) -> bool {
        self.activate_controller_action.as_ref() == Some(other)
    }
}

impl PartialEq<ControllerAction> for OverrideControllerValueAction {
    fn eq(&self, other: &ControllerAction) -> bool {
        other.override_controller_value_action.as_ref() == Some(self)
    }
}

impl PartialEq<OverrideControllerValueAction> for ControllerAction {
    fn eq(&self, other: &OverrideControllerValueAction) -> bool {
        self.override_controller_value_action.as_ref() == Some(other)
    }
}

impl AssignControllerAction {
    pub fn new(controller: AssignableController) -> Self {
        Self {
            controller,
            activate_lateral: true,
            activate_longitudinal: true,
            activate_lighting: false,
            activate_animation: false,
        }
    }

    pub fn with_activation(
        mut self,
        lateral: bool,
        longitudinal: bool,
        lighting: bool,
        animation: bool,
    ) -> Self {
        self.activate_lateral = lateral;
        self.activate_longitudinal = longitudinal;
        self.activate_lighting = lighting;
        self.activate_animation = animation;
        self
    }

    pub fn controller(&self) -> &AssignableController {
        &self.controller
    }

    pub fn activate_lateral(&self) -> bool {
        self.activate_lateral
    }

    pub fn activate_longitudinal(&self) -> bool {
        self.activate_longitudinal
    }

    pub fn activate_lighting(&self) -> bool {
        self.activate_lighting
    }

    pub fn activate_animation(&self) -> bool {
        self.activate_animation
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if version.minor() >= 1 {
            attributes.push((
                "activateLateral".to_owned(),
                xml::bool_string(self.activate_lateral),
            ));
            attributes.push((
                "activateLongitudinal".to_owned(),
                xml::bool_string(self.activate_longitudinal),
            ));
        }
        if version.minor() >= 2 {
            attributes.push((
                "activateLighting".to_owned(),
                xml::bool_string(self.activate_lighting),
            ));
            attributes.push((
                "activateAnimation".to_owned(),
                xml::bool_string(self.activate_animation),
            ));
        }
        attributes
    }

    fn write_embedded(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() >= 3
            && !matches!(self.controller, AssignableController::ObjectController(_))
        {
            return Err(xml::version_error(
                "In version 1.3 and higher, controller must be of type ObjectController.",
            ));
        }
        xml::write_start(writer, "AssignControllerAction", &self.attributes(version))?;
        self.controller.write_to(writer, version, warnings)?;
        xml::write_end(writer, "AssignControllerAction")
    }
}

impl ActionCodec for AssignControllerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(xml::version_error(
                "AssignControllerAction cannot be used alone in OSC 1.0, please add it to a ControllerAction.",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "ControllerAction", &[])?;
        self.write_embedded(writer, version, warnings)?;
        xml::write_end(writer, "ControllerAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["ControllerAction", "AssignControllerAction"])?;
        let controller = if let Some(controller) = xml::optional_child(action, "Controller") {
            AssignableController::Controller(Controller::parse_node(controller)?)
        } else if let Some(reference) = xml::optional_child(action, "CatalogReference") {
            let reference_xml = xml::node_xml(reference)?;
            AssignableController::CatalogReference(CatalogReference::parse_xml(&reference_xml)?)
        } else if let Some(controller) = xml::optional_child(action, "ObjectController") {
            AssignableController::ObjectController(ObjectController::parse_node(
                controller, version,
            )?)
        } else {
            return Err(Error::named_exception(
                "NotAValidElement",
                "No Controller found for AssignControllerAction",
            ));
        };
        Ok(Self {
            controller,
            activate_lateral: xml::optional_bool_attr(action, "activateLateral")?.unwrap_or(true),
            activate_longitudinal: xml::optional_bool_attr(action, "activateLongitudinal")?
                .unwrap_or(true),
            activate_lighting: xml::optional_bool_attr(action, "activateLighting")?
                .unwrap_or(false),
            activate_animation: xml::optional_bool_attr(action, "activateAnimation")?
                .unwrap_or(false),
        })
    }
}
impl_action_api!(AssignControllerAction);

/// Manual or automatic gear selection for controller override.
#[derive(Debug, Clone, PartialEq)]
pub enum GearValue {
    Manual(NumericValue),
    Automatic(AutomaticGearType),
}

/// Throttle override values.
#[derive(Debug, Clone, PartialEq)]
pub struct ThrottleOverride {
    pub active: bool,
    pub value: NumericValue,
    pub rate: Option<NumericValue>,
}

/// Brake override values.
#[derive(Debug, Clone, PartialEq)]
pub struct BrakeOverride {
    pub active: bool,
    pub value: NumericValue,
    pub rate: Option<NumericValue>,
    pub force: bool,
}

/// Clutch override values.
#[derive(Debug, Clone, PartialEq)]
pub struct ClutchOverride {
    pub active: bool,
    pub value: NumericValue,
    pub rate: Option<NumericValue>,
}

/// Steering wheel override values.
#[derive(Debug, Clone, PartialEq)]
pub struct SteeringOverride {
    pub active: bool,
    pub value: NumericValue,
    pub rate: Option<NumericValue>,
    pub torque: Option<NumericValue>,
}

/// Overrides individual controller values.
#[derive(Debug, Clone, PartialEq)]
pub struct OverrideControllerValueAction {
    throttle: Option<ThrottleOverride>,
    brake: Option<BrakeOverride>,
    clutch: Option<ClutchOverride>,
    steering_wheel: Option<SteeringOverride>,
    gear: Option<(bool, GearValue)>,
    parking_brake: Option<BrakeOverride>,
}

impl Default for OverrideControllerValueAction {
    fn default() -> Self {
        Self::new()
    }
}

impl OverrideControllerValueAction {
    pub fn new() -> Self {
        Self {
            throttle: None,
            brake: None,
            clutch: None,
            steering_wheel: None,
            gear: None,
            parking_brake: None,
        }
    }

    pub fn set_throttle(
        &mut self,
        active: bool,
        value: NumericValue,
        rate: Option<NumericValue>,
    ) -> &mut Self {
        self.throttle = Some(ThrottleOverride {
            active,
            value,
            rate,
        });
        self
    }

    pub fn set_brake(
        &mut self,
        active: bool,
        value: NumericValue,
        rate: Option<NumericValue>,
        interpret_as_force: bool,
    ) -> &mut Self {
        self.brake = Some(BrakeOverride {
            active,
            value,
            rate,
            force: interpret_as_force,
        });
        self
    }

    pub fn set_clutch(
        &mut self,
        active: bool,
        value: NumericValue,
        rate: Option<NumericValue>,
    ) -> &mut Self {
        self.clutch = Some(ClutchOverride {
            active,
            value,
            rate,
        });
        self
    }

    pub fn set_steering_wheel(
        &mut self,
        active: bool,
        value: NumericValue,
        rate: Option<NumericValue>,
        torque: Option<NumericValue>,
    ) -> &mut Self {
        self.steering_wheel = Some(SteeringOverride {
            active,
            value,
            rate,
            torque,
        });
        self
    }

    pub fn set_parking_brake(
        &mut self,
        active: bool,
        value: NumericValue,
        rate: Option<NumericValue>,
        interpret_as_force: bool,
    ) -> &mut Self {
        self.parking_brake = Some(BrakeOverride {
            active,
            value,
            rate,
            force: interpret_as_force,
        });
        self
    }

    pub fn set_gear(&mut self, active: bool, gear: GearValue) -> &mut Self {
        self.gear = Some((active, gear));
        self
    }

    fn is_empty(&self) -> bool {
        self.throttle.is_none()
            && self.brake.is_none()
            && self.clutch.is_none()
            && self.steering_wheel.is_none()
            && self.gear.is_none()
            && self.parking_brake.is_none()
    }

    fn write_rate(
        attributes: &mut Vec<(String, String)>,
        rate: Option<&NumericValue>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if let Some(rate) = rate {
            if version.minor() < 2 {
                return Err(xml::version_error(
                    "maxRate was introduced in OpenSCENARIO v1.2",
                ));
            }
            attributes.push(("maxRate".to_owned(), rate.python_string()));
        }
        Ok(())
    }

    fn write_brake_like(
        writer: &mut Writer<Vec<u8>>,
        name: &str,
        value: &BrakeOverride,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if version.minor() < 2 {
            xml::write_empty(
                writer,
                name,
                &[
                    ("active".to_owned(), xml::bool_string(value.active)),
                    ("value".to_owned(), value.value.python_string()),
                ],
            )
        } else {
            xml::write_start(
                writer,
                name,
                &[("active".to_owned(), xml::bool_string(value.active))],
            )?;
            let mut attributes = vec![("value".to_owned(), value.value.python_string())];
            Self::write_rate(&mut attributes, value.rate.as_ref(), version)?;
            xml::write_empty(
                writer,
                if value.force {
                    "BrakeForce"
                } else {
                    "BrakePercent"
                },
                &attributes,
            )?;
            xml::write_end(writer, name)
        }
    }

    fn write_embedded(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        if self.is_empty() {
            return Err(Error::named_exception(
                "NoActionsDefinedError",
                "No actions were added to the OverrideControllerValueAction",
            ));
        }
        xml::write_start(writer, "OverrideControllerValueAction", &[])?;
        if let Some(throttle) = &self.throttle {
            let mut attributes = vec![
                ("active".to_owned(), xml::bool_string(throttle.active)),
                ("value".to_owned(), throttle.value.python_string()),
            ];
            Self::write_rate(&mut attributes, throttle.rate.as_ref(), version)?;
            xml::write_empty(writer, "Throttle", &attributes)?;
        }
        if let Some(brake) = &self.brake {
            Self::write_brake_like(writer, "Brake", brake, version)?;
        }
        if let Some(clutch) = &self.clutch {
            let mut attributes = vec![
                ("active".to_owned(), xml::bool_string(clutch.active)),
                ("value".to_owned(), clutch.value.python_string()),
            ];
            Self::write_rate(&mut attributes, clutch.rate.as_ref(), version)?;
            xml::write_empty(writer, "Clutch", &attributes)?;
        }
        if let Some(parking_brake) = &self.parking_brake {
            Self::write_brake_like(writer, "ParkingBrake", parking_brake, version)?;
        }
        if let Some(steering) = &self.steering_wheel {
            let mut attributes = vec![
                ("active".to_owned(), xml::bool_string(steering.active)),
                ("value".to_owned(), steering.value.python_string()),
            ];
            if let Some(torque) = &steering.torque {
                if version.minor() < 2 {
                    return Err(xml::version_error(
                        "maxTorque was introduced in OpenSCENARIO v1.2",
                    ));
                }
                attributes.push(("maxTorque".to_owned(), torque.python_string()));
            }
            Self::write_rate(&mut attributes, steering.rate.as_ref(), version)?;
            xml::write_empty(writer, "SteeringWheel", &attributes)?;
        }
        if let Some((active, gear)) = &self.gear {
            if version.minor() < 2 {
                let number = match gear {
                    GearValue::Manual(NumericValue::Number(value)) => (*value as i64).to_string(),
                    GearValue::Manual(value) => value.python_string(),
                    GearValue::Automatic(_) => {
                        return Err(xml::version_error(
                            "AutomaticGearType requires OpenSCENARIO 1.2",
                        ));
                    }
                };
                xml::write_empty(
                    writer,
                    "Gear",
                    &[
                        ("active".to_owned(), xml::bool_string(*active)),
                        ("number".to_owned(), number),
                    ],
                )?;
            } else {
                xml::write_start(
                    writer,
                    "Gear",
                    &[("active".to_owned(), xml::bool_string(*active))],
                )?;
                match gear {
                    GearValue::Manual(value) => {
                        let number = match value {
                            NumericValue::Number(number) => (*number as i64).to_string(),
                            _ => value.python_string(),
                        };
                        xml::write_empty(writer, "ManualGear", &[("number".to_owned(), number)])?;
                    }
                    GearValue::Automatic(value) => {
                        xml::write_empty(
                            writer,
                            "AutomaticGear",
                            &[("gear".to_owned(), value.raw_name().to_owned())],
                        )?;
                    }
                }
                xml::write_end(writer, "Gear")?;
            }
        }
        xml::write_end(writer, "OverrideControllerValueAction")
    }
}

impl ActionCodec for OverrideControllerValueAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(xml::version_error(
                "OverrideControllerValueAction cannot be used alone in OSC 1.0, please add it to a ControllerAction",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "ControllerAction", &[])?;
        self.write_embedded(writer, version)?;
        xml::write_end(writer, "ControllerAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["ControllerAction", "OverrideControllerValueAction"])?;
        let mut override_action = Self::new();
        if let Some(throttle) = xml::optional_child(action, "Throttle") {
            override_action.throttle = Some(ThrottleOverride {
                active: xml::bool_attr(throttle, "active")?,
                value: required_f64_attribute(throttle, "value")?,
                rate: optional_f64_attribute(throttle, "maxRate")?,
            });
        }
        if let Some(brake) = xml::optional_child(action, "Brake") {
            override_action.brake = Some(parse_brake_override(brake)?);
        }
        if let Some(clutch) = xml::optional_child(action, "Clutch") {
            override_action.clutch = Some(ClutchOverride {
                active: xml::bool_attr(clutch, "active")?,
                value: required_f64_attribute(clutch, "value")?,
                rate: optional_f64_attribute(clutch, "maxRate")?,
            });
        }
        if let Some(parking_brake) = xml::optional_child(action, "ParkingBrake") {
            override_action.parking_brake = Some(parse_brake_override(parking_brake)?);
        }
        if let Some(steering) = xml::optional_child(action, "SteeringWheel") {
            override_action.steering_wheel = Some(SteeringOverride {
                active: xml::bool_attr(steering, "active")?,
                value: required_f64_attribute(steering, "value")?,
                rate: optional_f64_attribute(steering, "maxRate")?,
                torque: optional_f64_attribute(steering, "maxTorque")?,
            });
        }
        if let Some(gear) = xml::optional_child(action, "Gear") {
            let active = xml::bool_attr(gear, "active")?;
            let value = if let Some(number) = gear.attribute("number") {
                GearValue::Manual(NumericValue::parse(number)?)
            } else if let Some(automatic) = xml::optional_child(gear, "AutomaticGear") {
                GearValue::Automatic(AutomaticGearType::parse(required_attribute(
                    automatic, "gear",
                )?)?)
            } else if let Some(manual) = xml::optional_child(gear, "ManualGear") {
                GearValue::Manual(required_f64_attribute(manual, "number")?)
            } else {
                return Err(Error::validation(
                    "no gear number found in OverrideGearAction",
                ));
            };
            override_action.gear = Some((active, value));
        }
        Ok(override_action)
    }
}
impl_action_api!(OverrideControllerValueAction);

fn parse_brake_override(node: roxmltree::Node<'_, '_>) -> Result<BrakeOverride, Error> {
    let active = xml::bool_attr(node, "active")?;
    if let Some(value) = node.attribute("value") {
        return Ok(BrakeOverride {
            active,
            value: NumericValue::parse(value)?,
            rate: optional_f64_attribute(node, "maxRate")?,
            force: false,
        });
    }
    let (child, force) = if let Some(percent) = xml::optional_child(node, "BrakePercent") {
        (percent, false)
    } else if let Some(force) = xml::optional_child(node, "BrakeForce") {
        (force, true)
    } else {
        return Err(Error::validation("No value found while parsing brake."));
    };
    Ok(BrakeOverride {
        active,
        value: required_f64_attribute(child, "value")?,
        rate: optional_f64_attribute(child, "maxRate")?,
        force,
    })
}

/// Aggregates controller activation, override, and assignment actions.
#[derive(Debug, Clone, PartialEq)]
pub struct ControllerAction {
    assign_controller_action: Option<AssignControllerAction>,
    override_controller_value_action: Option<OverrideControllerValueAction>,
    activate_controller_action: Option<ActivateControllerAction>,
}

impl ControllerAction {
    pub fn new(
        assign_controller_action: Option<AssignControllerAction>,
        override_controller_value_action: Option<OverrideControllerValueAction>,
        activate_controller_action: Option<ActivateControllerAction>,
    ) -> Self {
        Self {
            assign_controller_action,
            override_controller_value_action,
            activate_controller_action,
        }
    }

    pub fn assign_controller_action(&self) -> Option<&AssignControllerAction> {
        self.assign_controller_action.as_ref()
    }

    pub fn override_controller_value_action(&self) -> Option<&OverrideControllerValueAction> {
        self.override_controller_value_action.as_ref()
    }

    pub fn activate_controller_action(&self) -> Option<&ActivateControllerAction> {
        self.activate_controller_action.as_ref()
    }
}

impl ActionCodec for ControllerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            if self.assign_controller_action.is_none()
                || self.override_controller_value_action.is_none()
            {
                return Err(Error::named_exception(
                    "NotEnoughInputArguments",
                    "Both assignControllerAction and overrideControllerValueAction are required in version 1.0.",
                ));
            }
            if self.activate_controller_action.is_some() {
                return Err(xml::version_error(
                    "activateControllerAction is not parameter in version 1.0.",
                ));
            }
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "ControllerAction", &[])?;
        if let Some(action) = &self.activate_controller_action {
            action.write_embedded(writer, version)?;
        }
        if let Some(action) = &self.override_controller_value_action {
            action.write_embedded(writer, version)?;
        }
        if let Some(action) = &self.assign_controller_action {
            action.write_embedded(writer, version, warnings)?;
        }
        xml::write_end(writer, "ControllerAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "ControllerAction")?;
        let activate = if xml::optional_child(action, "ActivateControllerAction").is_some() {
            Some(ActivateControllerAction::parse_element(xml::child(
                action,
                "ActivateControllerAction",
            )?)?)
        } else {
            None
        };
        let override_action =
            if xml::optional_child(action, "OverrideControllerValueAction").is_some() {
                Some(OverrideControllerValueAction::parse_node(node, version)?)
            } else {
                None
            };
        let assign = if xml::optional_child(action, "AssignControllerAction").is_some() {
            Some(AssignControllerAction::parse_node(node, version)?)
        } else {
            None
        };
        Ok(Self::new(assign, override_action, activate))
    }
}
impl_action_api!(ControllerAction);
