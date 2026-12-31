use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::dynamics_constraints::DynamicsConstraints;
use super::super::enums::FollowingMode;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::transition_dynamics::TransitionDynamics;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::enums::{CoordinateSystem, LongitudinalDisplacement, SpeedTargetValueType};
use super::xml;

fn write_transition_dynamics(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    dynamics: &TransitionDynamics,
    version: OpenScenarioVersion,
) -> Result<(), Error> {
    let xml = dynamics.to_xml_named(name, version)?;
    xml::write_fragment(writer, &xml)
}

fn write_dynamics_constraints(
    writer: &mut Writer<Vec<u8>>,
    constraints: &DynamicsConstraints,
    version: OpenScenarioVersion,
) -> Result<(), Error> {
    let xml = constraints.to_xml(version)?;
    xml::write_fragment(writer, &xml)
}

/// Changes an entity's speed to an absolute value.
#[derive(Debug, Clone, PartialEq)]
pub struct AbsoluteSpeedAction {
    speed: NumericValue,
    transition_dynamics: TransitionDynamics,
}

impl AbsoluteSpeedAction {
    pub fn new(speed: NumericValue, transition_dynamics: TransitionDynamics) -> Self {
        Self {
            speed,
            transition_dynamics,
        }
    }

    pub fn speed(&self) -> &NumericValue {
        &self.speed
    }

    pub fn transition_dynamics(&self) -> &TransitionDynamics {
        &self.transition_dynamics
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.speed.python_string())]
    }
}

impl ActionCodec for AbsoluteSpeedAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LongitudinalAction", &[])?;
        xml::write_start(writer, "SpeedAction", &[])?;
        write_transition_dynamics(
            writer,
            "SpeedActionDynamics",
            &self.transition_dynamics,
            version,
        )?;
        xml::write_start(writer, "SpeedActionTarget", &[])?;
        xml::write_empty(writer, "AbsoluteTargetSpeed", &self.attributes())?;
        xml::write_end(writer, "SpeedActionTarget")?;
        xml::write_end(writer, "SpeedAction")?;
        xml::write_end(writer, "LongitudinalAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LongitudinalAction", "SpeedAction"])?;
        let dynamics = xml::child(action, "SpeedActionDynamics")?;
        let target = xml::path(action, &["SpeedActionTarget", "AbsoluteTargetSpeed"])?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(target, "value")?)?,
            TransitionDynamics::parse_node(dynamics)?,
        ))
    }
}
impl_action_api!(AbsoluteSpeedAction);

/// Changes an entity's speed relative to another entity.
#[derive(Debug, Clone, PartialEq)]
pub struct RelativeSpeedAction {
    speed: NumericValue,
    entity: String,
    transition_dynamics: TransitionDynamics,
    value_type: SpeedTargetValueType,
    continuous: bool,
}

impl RelativeSpeedAction {
    pub fn new(
        speed: NumericValue,
        entity: impl Into<String>,
        transition_dynamics: TransitionDynamics,
    ) -> Self {
        Self {
            speed,
            entity: entity.into(),
            transition_dynamics,
            value_type: SpeedTargetValueType::delta(),
            continuous: true,
        }
    }

    pub fn with_value_type(mut self, value_type: SpeedTargetValueType) -> Self {
        self.value_type = value_type;
        self
    }

    pub fn with_continuous(mut self, continuous: bool) -> Self {
        self.continuous = continuous;
        self
    }

    pub fn speed(&self) -> &NumericValue {
        &self.speed
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn transition_dynamics(&self) -> &TransitionDynamics {
        &self.transition_dynamics
    }

    pub fn value_type(&self) -> &SpeedTargetValueType {
        &self.value_type
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let value_type = self.value_type.wire_name(version)?.0.to_owned();
        Ok(vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("value".to_owned(), self.speed.python_string()),
            ("speedTargetValueType".to_owned(), value_type),
            ("continuous".to_owned(), xml::bool_string(self.continuous)),
        ])
    }
}

impl ActionCodec for RelativeSpeedAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LongitudinalAction", &[])?;
        xml::write_start(writer, "SpeedAction", &[])?;
        write_transition_dynamics(
            writer,
            "SpeedActionDynamics",
            &self.transition_dynamics,
            version,
        )?;
        xml::write_start(writer, "SpeedActionTarget", &[])?;
        xml::write_empty(writer, "RelativeTargetSpeed", &self.attributes(version)?)?;
        xml::write_end(writer, "SpeedActionTarget")?;
        xml::write_end(writer, "SpeedAction")?;
        xml::write_end(writer, "LongitudinalAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LongitudinalAction", "SpeedAction"])?;
        let dynamics = xml::child(action, "SpeedActionDynamics")?;
        let target = xml::path(action, &["SpeedActionTarget", "RelativeTargetSpeed"])?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(target, "value")?)?,
            required_attribute(target, "entityRef")?,
            TransitionDynamics::parse_node(dynamics)?,
        )
        .with_value_type(SpeedTargetValueType::parse(required_attribute(
            target,
            "speedTargetValueType",
        )?)?)
        .with_continuous(xml::bool_attr(target, "continuous")?))
    }
}
impl_action_api!(RelativeSpeedAction);

/// Keeps a longitudinal distance or time gap to another entity.
#[derive(Debug, Clone, PartialEq)]
pub struct LongitudinalDistanceAction {
    entity: String,
    freespace: bool,
    continuous: bool,
    dynamics: DynamicsConstraints,
    distance: Option<NumericValue>,
    time_gap: Option<NumericValue>,
    coordinate_system: CoordinateSystem,
    displacement: LongitudinalDisplacement,
}

impl LongitudinalDistanceAction {
    #[expect(
        clippy::too_many_arguments,
        reason = "matches the OpenSCENARIO action surface"
    )]
    pub fn new(
        entity: impl Into<String>,
        freespace: bool,
        continuous: bool,
        dynamics: DynamicsConstraints,
        distance: Option<NumericValue>,
        time_gap: Option<NumericValue>,
        coordinate_system: CoordinateSystem,
        displacement: LongitudinalDisplacement,
    ) -> Result<Self, Error> {
        if distance.is_some() && time_gap.is_some() {
            return Err(Error::named_exception(
                "ToManyOptionalArguments",
                "Not both of distance and timeGap can be used.",
            ));
        }
        if distance.is_none() && time_gap.is_none() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "Either ds or dsLane is needed as input.",
            ));
        }
        Ok(Self {
            entity: entity.into(),
            freespace,
            continuous,
            dynamics,
            distance,
            time_gap,
            coordinate_system,
            displacement,
        })
    }

    pub fn with_distance(entity: impl Into<String>, distance: NumericValue) -> Result<Self, Error> {
        Self::new(
            entity,
            true,
            true,
            DynamicsConstraints::default(),
            Some(distance),
            None,
            CoordinateSystem::entity(),
            LongitudinalDisplacement::any(),
        )
    }

    pub fn entity(&self) -> &str {
        &self.entity
    }

    pub fn freespace(&self) -> bool {
        self.freespace
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }

    pub fn dynamics(&self) -> &DynamicsConstraints {
        &self.dynamics
    }

    pub fn distance(&self) -> Option<&NumericValue> {
        self.distance.as_ref()
    }

    pub fn time_gap(&self) -> Option<&NumericValue> {
        self.time_gap.as_ref()
    }

    pub fn coordinate_system(&self) -> &CoordinateSystem {
        &self.coordinate_system
    }

    pub fn displacement(&self) -> &LongitudinalDisplacement {
        &self.displacement
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![
            ("entityRef".to_owned(), self.entity.clone()),
            ("freespace".to_owned(), xml::bool_string(self.freespace)),
            ("continuous".to_owned(), xml::bool_string(self.continuous)),
        ];
        if let Some(distance) = &self.distance {
            attributes.push(("distance".to_owned(), distance.python_string()));
        }
        if let Some(time_gap) = &self.time_gap {
            attributes.push(("timeGap".to_owned(), time_gap.python_string()));
        }
        if version != OpenScenarioVersion::new(1, 0) {
            attributes.push((
                "coordinateSystem".to_owned(),
                self.coordinate_system.wire_name(version)?.0.to_owned(),
            ));
            attributes.push((
                "displacement".to_owned(),
                self.displacement.wire_name(version)?.0.to_owned(),
            ));
        }
        Ok(attributes)
    }
}

impl ActionCodec for LongitudinalDistanceAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LongitudinalAction", &[])?;
        xml::write_start(
            writer,
            "LongitudinalDistanceAction",
            &self.attributes(version)?,
        )?;
        if self.dynamics.is_filled() {
            write_dynamics_constraints(writer, &self.dynamics, version)?;
        }
        xml::write_end(writer, "LongitudinalDistanceAction")?;
        xml::write_end(writer, "LongitudinalAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LongitudinalAction", "LongitudinalDistanceAction"])?;
        let dynamics = xml::optional_child(action, "DynamicConstraints")
            .map(DynamicsConstraints::parse_node)
            .transpose()?
            .unwrap_or_default();
        let coordinate_system = match action.attribute("coordinateSystem") {
            Some(value) => CoordinateSystem::parse(value)?,
            None => CoordinateSystem::entity(),
        };
        let displacement = match action.attribute("displacement") {
            Some(value) => LongitudinalDisplacement::parse(value)?,
            None => LongitudinalDisplacement::any(),
        };
        Self::new(
            required_attribute(action, "entityRef")?,
            xml::bool_attr(action, "freespace")?,
            xml::bool_attr(action, "continuous")?,
            dynamics,
            action
                .attribute("distance")
                .map(NumericValue::parse)
                .transpose()?,
            action
                .attribute("timeGap")
                .map(NumericValue::parse)
                .transpose()?,
            coordinate_system,
            displacement,
        )
    }
}
impl_action_api!(LongitudinalDistanceAction);

/// A time/speed profile for longitudinal control.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedProfileAction {
    speeds: Vec<NumericValue>,
    following_mode: FollowingMode,
    times: Option<Vec<NumericValue>>,
    dynamics: Option<DynamicsConstraints>,
    entity: Option<String>,
}

impl SpeedProfileAction {
    pub fn new(
        speeds: Vec<NumericValue>,
        following_mode: FollowingMode,
        times: Option<Vec<NumericValue>>,
        dynamics: Option<DynamicsConstraints>,
        entity: Option<String>,
    ) -> Result<Self, Error> {
        if let Some(times) = &times
            && !times.is_empty()
            && times.len() != speeds.len()
        {
            return Err(Error::validation(
                "times and speeds are not the same lenght",
            ));
        }
        Ok(Self {
            speeds,
            following_mode,
            times,
            dynamics,
            entity,
        })
    }

    pub fn speeds(&self) -> &[NumericValue] {
        &self.speeds
    }

    pub fn following_mode(&self) -> &FollowingMode {
        &self.following_mode
    }

    pub fn times(&self) -> Option<&[NumericValue]> {
        self.times.as_deref()
    }

    pub fn dynamics(&self) -> Option<&DynamicsConstraints> {
        self.dynamics.as_ref()
    }

    pub fn entity(&self) -> Option<&str> {
        self.entity.as_deref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        let mut attributes = vec![(
            "followingMode".to_owned(),
            self.following_mode.wire_name(version)?.0.to_owned(),
        )];
        if let Some(entity) = &self.entity
            && !entity.is_empty()
        {
            attributes.push(("entityRef".to_owned(), entity.clone()));
        }
        Ok(attributes)
    }
}

impl ActionCodec for SpeedProfileAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 2) {
            return Err(xml::version_error(
                "SpeedProfileAction was introduced in OpenSCENARIO V1.2",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "LongitudinalAction", &[])?;
        xml::write_start(writer, "SpeedProfileAction", &self.attributes(version)?)?;
        if let Some(dynamics) = &self.dynamics {
            write_dynamics_constraints(writer, dynamics, version)?;
        }
        let times = self.times.as_deref().filter(|times| !times.is_empty());
        for (index, speed) in self.speeds.iter().enumerate() {
            let mut attributes = vec![("speed".to_owned(), speed.python_string())];
            if let Some(times) = times {
                attributes.push(("time".to_owned(), times[index].python_string()));
            }
            xml::write_empty(writer, "SpeedProfileEntry", &attributes)?;
        }
        xml::write_end(writer, "SpeedProfileAction")?;
        xml::write_end(writer, "LongitudinalAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["LongitudinalAction", "SpeedProfileAction"])?;
        let following_mode = FollowingMode::parse(required_attribute(action, "followingMode")?)?;
        let dynamics = xml::optional_child(action, "DynamicConstraints")
            .map(DynamicsConstraints::parse_node)
            .transpose()?;
        let mut speeds = Vec::new();
        let mut times = Vec::new();
        for entry in action
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("SpeedProfileEntry"))
        {
            speeds.push(NumericValue::parse(required_attribute(entry, "speed")?)?);
            if let Some(time) = entry.attribute("time") {
                times.push(NumericValue::parse(time)?);
            }
        }
        let times = if times.is_empty() {
            Some(Vec::new())
        } else {
            Some(times)
        };
        Self::new(
            speeds,
            following_mode,
            times,
            dynamics,
            action.attribute("entityRef").map(str::to_owned),
        )
    }
}
impl_action_api!(SpeedProfileAction);
