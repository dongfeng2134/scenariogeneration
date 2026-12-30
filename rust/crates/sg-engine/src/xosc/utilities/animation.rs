use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::actions::{PedestrianMotionType, VehicleComponentType};
use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::version::OpenScenarioVersion;
use super::common::{UtilityCodec, impl_utility_api};
use super::enums::PedestrianGestureType;
use super::xml;

fn require_v1_2(version: OpenScenarioVersion, message: &str) -> Result<(), Error> {
    if version.minor() < 2 {
        return Err(Error::new(ErrorCode::VersionFeature, message));
    }
    Ok(())
}

/// Animation or motion file reference.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationFile {
    file: String,
    time_offset: Option<NumericValue>,
}

impl AnimationFile {
    pub fn new(file: impl Into<String>, time_offset: Option<NumericValue>) -> Self {
        Self {
            file: file.into(),
            time_offset,
        }
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn time_offset(&self) -> Option<&NumericValue> {
        self.time_offset.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        self.time_offset
            .as_ref()
            .map(|offset| vec![("timeOffset".to_owned(), offset.python_string())])
            .unwrap_or_default()
    }
}

impl UtilityCodec for AnimationFile {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(version, "AnimationFile was introduced in OpenSCENARIO V1.2")?;
        if self.file.is_empty() {
            xml::empty(writer, "AnimationFile", &self.attributes())
        } else {
            xml::start(writer, "AnimationFile", &self.attributes())?;
            xml::empty(
                writer,
                "File",
                &[("filepath".to_owned(), self.file.clone())],
            )?;
            xml::end(writer, "AnimationFile")
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let file = xml::child(node, "File")?;
        Ok(Self::new(
            required_attribute(file, "filepath")?,
            node.attribute("timeOffset")
                .map(NumericValue::parse)
                .transpose()?,
        ))
    }
}
impl_utility_api!(AnimationFile);

/// Weights for traffic travelling opposite to or in the same direction as the master.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectionOfTravelDistribution {
    opposite: NumericValue,
    same: NumericValue,
}

impl DirectionOfTravelDistribution {
    pub fn new(opposite: NumericValue, same: NumericValue) -> Self {
        Self { opposite, same }
    }

    pub fn opposite(&self) -> &NumericValue {
        &self.opposite
    }

    pub fn same(&self) -> &NumericValue {
        &self.same
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("opposite".to_owned(), self.opposite.python_string()),
            ("same".to_owned(), self.same.python_string()),
        ]
    }
}

impl UtilityCodec for DirectionOfTravelDistribution {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "DirectionOfTravelDistribution was introduced in OpenSCENARIO V1.2",
        )?;
        xml::empty(writer, "DirectionOfTravelDistribution", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "opposite")?)?,
            NumericValue::parse(required_attribute(node, "same")?)?,
        ))
    }
}
impl_utility_api!(DirectionOfTravelDistribution);

/// User-defined animation name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDefinedAnimation {
    animation_type: String,
}

impl UserDefinedAnimation {
    pub fn new(animation_type: impl Into<String>) -> Self {
        Self {
            animation_type: animation_type.into(),
        }
    }

    pub fn animation_type(&self) -> &str {
        &self.animation_type
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![(
            "userDefinedAnimationType".to_owned(),
            self.animation_type.clone(),
        )]
    }
}

impl UtilityCodec for UserDefinedAnimation {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "UserDefinedAnimation was introduced in OpenSCENARIO V1.2",
        )?;
        xml::empty(writer, "UserDefinedAnimation", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(
            node,
            "userDefinedAnimationType",
        )?))
    }
}
impl_utility_api!(UserDefinedAnimation);

/// User-defined component name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserDefinedComponent {
    component_type: String,
}

impl UserDefinedComponent {
    pub fn new(component_type: impl Into<String>) -> Self {
        Self {
            component_type: component_type.into(),
        }
    }

    pub fn component_type(&self) -> &str {
        &self.component_type
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![(
            "userDefinedComponentType".to_owned(),
            self.component_type.clone(),
        )]
    }
}

impl UtilityCodec for UserDefinedComponent {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "UserDefinedComponent was introduced in OpenSCENARIO V1.2",
        )?;
        xml::empty(writer, "UserDefinedComponent", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(
            node,
            "userDefinedComponentType",
        )?))
    }
}
impl_utility_api!(UserDefinedComponent);

/// Standard vehicle component identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleComponent {
    component_type: VehicleComponentType,
}

impl VehicleComponent {
    pub fn new(component_type: VehicleComponentType) -> Self {
        Self { component_type }
    }

    pub fn component_type(&self) -> &VehicleComponentType {
        &self.component_type
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![(
            "vehicleComponentType".to_owned(),
            self.component_type.raw_name().to_owned(),
        )]
    }
}

impl UtilityCodec for VehicleComponent {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "VehicleComponent was introduced in OpenSCENARIO V1.2",
        )?;
        xml::empty(writer, "VehicleComponent", &self.attributes())
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(VehicleComponentType::parse(required_attribute(
            node,
            "vehicleComponentType",
        )?)?))
    }
}
impl_utility_api!(VehicleComponent);

/// Component targeted by a component animation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComponentTarget {
    Vehicle(VehicleComponent),
    UserDefined(UserDefinedComponent),
}

/// Animation applied to a vehicle or user-defined component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentAnimation {
    component: ComponentTarget,
}

impl ComponentAnimation {
    pub fn new(component: impl Into<ComponentTarget>) -> Self {
        Self {
            component: component.into(),
        }
    }

    pub fn component(&self) -> &ComponentTarget {
        &self.component
    }
}

impl From<VehicleComponent> for ComponentTarget {
    fn from(value: VehicleComponent) -> Self {
        Self::Vehicle(value)
    }
}

impl From<UserDefinedComponent> for ComponentTarget {
    fn from(value: UserDefinedComponent) -> Self {
        Self::UserDefined(value)
    }
}

impl UtilityCodec for ComponentAnimation {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "ComponentAnimation was introduced in OpenSCENARIO V1.2",
        )?;
        xml::start(writer, "ComponentAnimation", &[])?;
        match &self.component {
            ComponentTarget::Vehicle(component) => {
                component.write_xml(writer, version, &mut Vec::new())?
            }
            ComponentTarget::UserDefined(component) => {
                component.write_xml(writer, version, &mut Vec::new())?
            }
        }
        xml::end(writer, "ComponentAnimation")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if let Some(component) = xml::optional_child(node, "VehicleComponent") {
            let component: VehicleComponent =
                UtilityCodec::parse_node(component, OpenScenarioVersion::latest())?;
            return Ok(Self::new(component));
        }
        if let Some(component) = xml::optional_child(node, "UserDefinedComponent") {
            let component: UserDefinedComponent =
                UtilityCodec::parse_node(component, OpenScenarioVersion::latest())?;
            return Ok(Self::new(component));
        }
        Err(Error::missing_field(
            "VehicleComponent",
            "ComponentAnimation",
        ))
    }
}
impl_utility_api!(ComponentAnimation);

/// Pedestrian motion and gesture description.
#[derive(Debug, Clone)]
pub struct PedestrianAnimation {
    motion: Option<PedestrianMotionType>,
    user_defined_animation: Option<String>,
    gestures: Vec<PedestrianGestureType>,
}

impl PartialEq for PedestrianAnimation {
    fn eq(&self, other: &Self) -> bool {
        self.motion == other.motion
            && self.user_defined_animation.as_deref().unwrap_or("None")
                == other.user_defined_animation.as_deref().unwrap_or("None")
            && self.gestures == other.gestures
    }
}
impl Eq for PedestrianAnimation {}

impl PedestrianAnimation {
    pub fn new(
        motion: Option<PedestrianMotionType>,
        user_defined_animation: Option<String>,
    ) -> Self {
        Self {
            motion,
            user_defined_animation,
            gestures: Vec::new(),
        }
    }

    pub fn motion(&self) -> Option<&PedestrianMotionType> {
        self.motion.as_ref()
    }

    pub fn user_defined_animation(&self) -> Option<&str> {
        self.user_defined_animation.as_deref()
    }

    pub fn add_gesture(&mut self, gesture: PedestrianGestureType) -> &mut Self {
        self.gestures.push(gesture);
        self
    }

    pub fn gestures(&self) -> &[PedestrianGestureType] {
        &self.gestures
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let motion = self
            .motion
            .as_ref()
            .ok_or_else(|| Error::validation("PedestrianAnimation requires a motion"))?
            .wire_name(version)?
            .0
            .to_owned();
        Ok(vec![
            ("motion".to_owned(), motion),
            (
                "userDefinedPedestrianAnimation".to_owned(),
                self.user_defined_animation
                    .clone()
                    .unwrap_or_else(|| "None".to_owned()),
            ),
        ])
    }
}

impl UtilityCodec for PedestrianAnimation {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        require_v1_2(
            version,
            "PedestrianAnimation was introduced in OpenSCENARIO V1.2",
        )?;
        let attributes = self.attributes(version)?;
        if self.gestures.is_empty() {
            xml::empty(writer, "PedestrianAnimation", &attributes)
        } else {
            xml::start(writer, "PedestrianAnimation", &attributes)?;
            for gesture in &self.gestures {
                xml::empty(
                    writer,
                    "PedestrianGesture",
                    &[(
                        "gesture".to_owned(),
                        gesture.wire_name(version)?.0.to_owned(),
                    )],
                )?;
            }
            xml::end(writer, "PedestrianAnimation")
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let mut animation = Self::new(
            Some(PedestrianMotionType::parse(required_attribute(
                node, "motion",
            )?)?),
            Some(required_attribute(node, "userDefinedPedestrianAnimation")?.to_owned()),
        );
        for gesture in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("PedestrianGesture"))
        {
            animation
                .gestures
                .push(PedestrianGestureType::parse(required_attribute(
                    gesture, "gesture",
                )?)?);
        }
        Ok(animation)
    }
}
impl_utility_api!(PedestrianAnimation);

/// Any supported OpenSCENARIO animation payload.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimationType {
    AnimationFile(AnimationFile),
    UserDefinedAnimation(UserDefinedAnimation),
    UserDefinedComponent(UserDefinedComponent),
    PedestrianAnimation(PedestrianAnimation),
    ComponentAnimation(ComponentAnimation),
}

impl AnimationType {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        match self {
            Self::AnimationFile(animation) => animation.to_xml(version),
            Self::UserDefinedAnimation(animation) => animation.to_xml(version),
            Self::UserDefinedComponent(component) => component.to_xml(version),
            Self::PedestrianAnimation(animation) => animation.to_xml(version),
            Self::ComponentAnimation(animation) => animation.to_xml(version),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        let root = document.root_element();
        let node = if root.has_tag_name("AnimationType") {
            root.children()
                .find(roxmltree::Node::is_element)
                .ok_or_else(|| Error::missing_field("AnimationType", "AnimationType"))?
        } else {
            root
        };
        if node.has_tag_name("AnimationFile") {
            UtilityCodec::parse_node(node, version).map(Self::AnimationFile)
        } else if node.has_tag_name("UserDefinedAnimation") {
            UtilityCodec::parse_node(node, version).map(Self::UserDefinedAnimation)
        } else if node.has_tag_name("UserDefinedComponent") {
            UtilityCodec::parse_node(node, version).map(Self::UserDefinedComponent)
        } else if node.has_tag_name("PedestrianAnimation") {
            UtilityCodec::parse_node(node, version).map(Self::PedestrianAnimation)
        } else if node.has_tag_name("ComponentAnimation") {
            UtilityCodec::parse_node(node, version).map(Self::ComponentAnimation)
        } else {
            Err(Error::named_exception(
                "NotAValidElement",
                "element is not a valid animation",
            ))
        }
    }
}
