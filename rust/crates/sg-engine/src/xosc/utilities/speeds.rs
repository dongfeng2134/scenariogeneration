use quick_xml::Writer;

use crate::error::{Error, ErrorCode};

use super::super::actions::SpeedTargetValueType;
use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;
use super::common::{UtilityCodec, impl_utility_api};
use super::xml;

/// Steady-state target distance for a final speed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetDistanceSteadyState {
    distance: String,
}

impl TargetDistanceSteadyState {
    pub fn new(distance: impl ToString) -> Self {
        Self {
            distance: distance.to_string(),
        }
    }

    pub fn distance(&self) -> &str {
        &self.distance
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        check_steady_state_version(version, "TargetDistanceSteadyState")?;
        Ok(vec![("distance".to_owned(), self.distance.clone())])
    }
}

impl UtilityCodec for TargetDistanceSteadyState {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::empty(
            writer,
            "TargetDistanceSteadyState",
            &self.attributes(version)?,
        )
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(node, "distance")?))
    }
}
impl_utility_api!(TargetDistanceSteadyState);

/// Steady-state target time gap for a final speed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetTimeSteadyState {
    time_gap: String,
}

impl TargetTimeSteadyState {
    pub fn new(time_gap: impl ToString) -> Self {
        Self {
            time_gap: time_gap.to_string(),
        }
    }

    pub fn time_gap(&self) -> &str {
        &self.time_gap
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        check_steady_state_version(version, "TargetTimeSteadyState")?;
        Ok(vec![("time".to_owned(), self.time_gap.clone())])
    }
}

impl UtilityCodec for TargetTimeSteadyState {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::empty(writer, "TargetTimeSteadyState", &self.attributes(version)?)
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        Ok(Self::new(required_attribute(node, "time")?))
    }
}
impl_utility_api!(TargetTimeSteadyState);

fn check_steady_state_version(
    version: OpenScenarioVersion,
    element_name: &str,
) -> Result<(), Error> {
    if version == OpenScenarioVersion::new(1, 0) {
        return Err(Error::new(
            ErrorCode::VersionFeature,
            format!("{element_name} was introduced in OpenSCENARIO V1.1"),
        ));
    }
    Ok(())
}

/// Optional steady-state criterion used by final-speed targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteadyState {
    Distance(TargetDistanceSteadyState),
    Time(TargetTimeSteadyState),
}

impl SteadyState {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        match self {
            Self::Distance(state) => state.write_xml(writer, version, &mut Vec::new()),
            Self::Time(state) => state.write_xml(writer, version, &mut Vec::new()),
        }
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if node.has_tag_name("TargetDistanceSteadyState") {
            UtilityCodec::parse_node(node, OpenScenarioVersion::latest()).map(Self::Distance)
        } else if node.has_tag_name("TargetTimeSteadyState") {
            UtilityCodec::parse_node(node, OpenScenarioVersion::latest()).map(Self::Time)
        } else {
            Err(Error::named_exception(
                "NotAValidElement",
                "element is not a valid steady state",
            ))
        }
    }
}

impl From<TargetDistanceSteadyState> for SteadyState {
    fn from(value: TargetDistanceSteadyState) -> Self {
        Self::Distance(value)
    }
}

impl From<TargetTimeSteadyState> for SteadyState {
    fn from(value: TargetTimeSteadyState) -> Self {
        Self::Time(value)
    }
}

/// Absolute final-speed target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbsoluteSpeed {
    value: String,
    steady_state: Option<SteadyState>,
}

impl AbsoluteSpeed {
    pub fn new(value: impl ToString, steady_state: Option<impl Into<SteadyState>>) -> Self {
        Self {
            value: value.to_string(),
            steady_state: steady_state.map(Into::into),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn steady_state(&self) -> Option<&SteadyState> {
        self.steady_state.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("value".to_owned(), self.value.clone())]
    }
}

impl UtilityCodec for AbsoluteSpeed {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::start(writer, "FinalSpeed", &[])?;
        if let Some(steady_state) = &self.steady_state {
            if version == OpenScenarioVersion::new(1, 0) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "steadyState was introduced in OpenSCENARIO V1.1",
                ));
            }
            xml::start(writer, "AbsoluteSpeed", &self.attributes())?;
            steady_state.write_xml(writer, version)?;
            xml::end(writer, "AbsoluteSpeed")?;
        } else {
            xml::empty(writer, "AbsoluteSpeed", &self.attributes())?;
        }
        xml::end(writer, "FinalSpeed")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "AbsoluteSpeed")?;
        let steady_state = xml::optional_child(action, "TargetDistanceSteadyState")
            .map(SteadyState::parse_node)
            .or_else(|| {
                xml::optional_child(action, "TargetTimeSteadyState").map(SteadyState::parse_node)
            })
            .transpose()?;
        Ok(Self {
            value: required_attribute(action, "value")?.to_owned(),
            steady_state,
        })
    }
}
impl_utility_api!(AbsoluteSpeed);

/// Final speed relative to the master entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeSpeedToMaster {
    value: String,
    speed_target_value_type: SpeedTargetValueType,
    steady_state: Option<SteadyState>,
}

impl RelativeSpeedToMaster {
    pub fn new(
        value: impl ToString,
        speed_target_value_type: SpeedTargetValueType,
        steady_state: Option<impl Into<SteadyState>>,
    ) -> Self {
        Self {
            value: value.to_string(),
            speed_target_value_type,
            steady_state: steady_state.map(Into::into),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn speed_target_value_type(&self) -> &SpeedTargetValueType {
        &self.speed_target_value_type
    }

    pub fn steady_state(&self) -> Option<&SteadyState> {
        self.steady_state.as_ref()
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Result<Vec<(String, String)>, Error> {
        Ok(vec![
            (
                "speedTargetValueType".to_owned(),
                self.speed_target_value_type
                    .wire_name(version)?
                    .0
                    .to_owned(),
            ),
            ("value".to_owned(), self.value.clone()),
        ])
    }
}

impl UtilityCodec for RelativeSpeedToMaster {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::start(writer, "FinalSpeed", &[])?;
        if let Some(steady_state) = &self.steady_state {
            if version == OpenScenarioVersion::new(1, 0) {
                return Err(Error::new(
                    ErrorCode::VersionFeature,
                    "steadyState was introduced in OpenSCENARIO V1.1",
                ));
            }
            xml::start(writer, "RelativeSpeedToMaster", &self.attributes(version)?)?;
            steady_state.write_xml(writer, version)?;
            xml::end(writer, "RelativeSpeedToMaster")?;
        } else {
            xml::empty(writer, "RelativeSpeedToMaster", &self.attributes(version)?)?;
        }
        xml::end(writer, "FinalSpeed")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "RelativeSpeedToMaster")?;
        let steady_state = xml::optional_child(action, "TargetDistanceSteadyState")
            .map(SteadyState::parse_node)
            .or_else(|| {
                xml::optional_child(action, "TargetTimeSteadyState").map(SteadyState::parse_node)
            })
            .transpose()?;
        Ok(Self {
            value: required_attribute(action, "value")?.to_owned(),
            speed_target_value_type: SpeedTargetValueType::parse(required_attribute(
                action,
                "speedTargetValueType",
            )?)?,
            steady_state,
        })
    }
}
impl_utility_api!(RelativeSpeedToMaster);

/// Final speed used by synchronization and trajectory-following actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinalSpeed {
    Absolute(AbsoluteSpeed),
    Relative(RelativeSpeedToMaster),
}

impl FinalSpeed {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        match self {
            Self::Absolute(speed) => speed.to_xml(version),
            Self::Relative(speed) => speed.to_xml(version),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        let root = document.root_element();
        if xml::optional_child(root, "AbsoluteSpeed").is_some() {
            UtilityCodec::parse_node(root, version).map(Self::Absolute)
        } else if xml::optional_child(root, "RelativeSpeedToMaster").is_some() {
            UtilityCodec::parse_node(root, version).map(Self::Relative)
        } else {
            Err(Error::named_exception(
                "NotAValidElement",
                "element is not a valid FinalSpeed",
            ))
        }
    }
}
