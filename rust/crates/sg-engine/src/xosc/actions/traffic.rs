use quick_xml::Writer;

use crate::error::Error;

use super::super::Range;
use super::super::catalog_reference::CatalogReference;
use super::super::diagnostics::Warning;
use super::super::entity_distributions::TrafficDistribution;
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::position_basic::Position;
use super::super::position_navigation::{Polygon, RoadRange};
use super::super::traffic_definition::TrafficDefinition;
use super::super::utilities::{DirectionOfTravelDistribution, Environment};
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

fn write_position(
    writer: &mut Writer<Vec<u8>>,
    position: &Position,
    version: OpenScenarioVersion,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let (xml, position_warnings) = position.to_xml_with_warnings("Position", version)?;
    warnings.extend(position_warnings);
    xml::write_fragment(writer, &xml)
}

fn traffic_name_attribute(
    name: Option<&str>,
    version: OpenScenarioVersion,
) -> Vec<(String, String)> {
    if version.minor() != 0
        && let Some(name) = name.filter(|name| !name.is_empty())
    {
        vec![("trafficName".to_owned(), name.to_owned())]
    } else {
        Vec::new()
    }
}

/// A traffic provider accepted by source and swarm actions.
#[derive(Debug, Clone, PartialEq)]
pub enum TrafficProvider {
    Definition(TrafficDefinition),
    Distribution(TrafficDistribution),
}

impl From<TrafficDefinition> for TrafficProvider {
    fn from(value: TrafficDefinition) -> Self {
        Self::Definition(value)
    }
}

impl From<TrafficDistribution> for TrafficProvider {
    fn from(value: TrafficDistribution) -> Self {
        Self::Distribution(value)
    }
}

impl TrafficProvider {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::Definition(definition) => {
                let rendered = definition.to_xml(version)?;
                warnings.extend_from_slice(rendered.warnings());
                xml::write_fragment(writer, rendered.xml())
            }
            Self::Distribution(distribution) => {
                let (rendered, mut distribution_warnings) =
                    distribution.to_xml_with_warnings(version)?;
                warnings.append(&mut distribution_warnings);
                xml::write_fragment(writer, &rendered)
            }
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if node.has_tag_name("TrafficDefinition") {
            TrafficDefinition::parse_xml(&xml::node_xml(node)?).map(Self::Definition)
        } else if node.has_tag_name("TrafficDistribution") {
            TrafficDistribution::parse_xml(&xml::node_xml(node)?, version).map(Self::Distribution)
        } else {
            Err(Error::named_exception(
                "NotAValidElement",
                "traffic definition is not a TrafficDefinition or TrafficDistribution",
            ))
        }
    }
}

/// Spawns traffic at a rate inside a radius around a position.
#[derive(Debug, Clone, PartialEq)]
pub struct TrafficSourceAction {
    rate: NumericValue,
    radius: NumericValue,
    position: Position,
    traffic_definition: TrafficProvider,
    velocity: Option<NumericValue>,
    name: Option<String>,
}

impl TrafficSourceAction {
    pub fn new(
        rate: NumericValue,
        radius: NumericValue,
        position: Position,
        traffic_definition: impl Into<TrafficProvider>,
        velocity: Option<NumericValue>,
        name: Option<String>,
    ) -> Self {
        Self {
            rate,
            radius,
            position,
            traffic_definition: traffic_definition.into(),
            velocity,
            name,
        }
    }

    pub fn attributes(&self, version: OpenScenarioVersion) -> Vec<(String, String)> {
        let mut attributes = vec![
            ("rate".to_owned(), self.rate.python_string()),
            ("radius".to_owned(), self.radius.python_string()),
        ];
        if let Some(velocity) = &self.velocity {
            attributes.push((
                if version.minor() < 2 {
                    "velocity"
                } else {
                    "speed"
                }
                .to_owned(),
                velocity.python_string(),
            ));
        }
        attributes
    }

    pub fn rate(&self) -> &NumericValue {
        &self.rate
    }

    pub fn radius(&self) -> &NumericValue {
        &self.radius
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn traffic_definition(&self) -> &TrafficProvider {
        &self.traffic_definition
    }

    pub fn velocity(&self) -> Option<&NumericValue> {
        self.velocity.as_ref()
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

impl ActionCodec for TrafficSourceAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match &self.traffic_definition {
            TrafficProvider::Definition(_) if version.minor() >= 3 => {
                return Err(xml::version_error(
                    "TrafficSourceAction with TrafficDefinition was deprecated in OSC 1.3",
                ));
            }
            TrafficProvider::Distribution(_) if version.minor() <= 2 => {
                return Err(xml::version_error(
                    "TrafficSourceAction with TrafficDistribution was first introduced in OSC 1.3",
                ));
            }
            _ => {}
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "TrafficAction",
            &traffic_name_attribute(self.name.as_deref(), version),
        )?;
        xml::write_start(writer, "TrafficSourceAction", &self.attributes(version))?;
        write_position(writer, &self.position, version, warnings)?;
        self.traffic_definition
            .write_xml(writer, version, warnings)?;
        xml::write_end(writer, "TrafficSourceAction")?;
        xml::write_end(writer, "TrafficAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let traffic = xml::child(node, "TrafficAction")?;
        let action = xml::child(traffic, "TrafficSourceAction")?;
        let provider = action
            .children()
            .find(|child| {
                child.is_element()
                    && (child.has_tag_name("TrafficDefinition")
                        || child.has_tag_name("TrafficDistribution"))
            })
            .ok_or_else(|| Error::missing_field("TrafficDefinition", "TrafficSourceAction"))?;
        let position = xml::node_xml(xml::child(action, "Position")?)?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(action, "rate")?)?,
            NumericValue::parse(required_attribute(action, "radius")?)?,
            Position::parse_xml(&position, version)?,
            TrafficProvider::parse_node(provider, version)?,
            action
                .attribute("velocity")
                .or_else(|| action.attribute("speed"))
                .map(NumericValue::parse)
                .transpose()?,
            traffic.attribute("trafficName").map(str::to_owned),
        ))
    }
}
impl_action_api!(TrafficSourceAction);

/// Removes traffic at a radius around a position.
#[derive(Debug, Clone)]
pub struct TrafficSinkAction {
    radius: NumericValue,
    position: Position,
    traffic_definition: Option<TrafficDefinition>,
    rate: Option<NumericValue>,
    name: Option<String>,
}

impl PartialEq for TrafficSinkAction {
    fn eq(&self, other: &Self) -> bool {
        let normalized_rate = |rate: &Option<NumericValue>| {
            rate.as_ref()
                .filter(|value| value.is_truthy())
                .map(NumericValue::python_string)
        };
        normalized_rate(&self.rate) == normalized_rate(&other.rate)
            && self.radius.python_string() == other.radius.python_string()
            && self.position == other.position
            && self.traffic_definition == other.traffic_definition
    }
}

impl TrafficSinkAction {
    pub fn new(
        radius: NumericValue,
        position: Position,
        traffic_definition: Option<TrafficDefinition>,
        rate: Option<NumericValue>,
        name: Option<String>,
    ) -> Self {
        Self {
            radius,
            position,
            traffic_definition,
            rate,
            name,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        if let Some(rate) = &self.rate
            && rate.is_truthy()
        {
            attributes.push(("rate".to_owned(), rate.python_string()));
        }
        attributes.push(("radius".to_owned(), self.radius.python_string()));
        attributes
    }

    pub fn radius(&self) -> &NumericValue {
        &self.radius
    }

    pub fn position(&self) -> &Position {
        &self.position
    }

    pub fn traffic_definition(&self) -> Option<&TrafficDefinition> {
        self.traffic_definition.as_ref()
    }

    pub fn rate(&self) -> Option<&NumericValue> {
        self.rate.as_ref()
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

impl ActionCodec for TrafficSinkAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if self.traffic_definition.is_some() && version.minor() >= 3 {
            return Err(xml::version_error(
                "TrafficSinkAction with TrafficDefinition was depricated in OSC 1.3",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "TrafficAction",
            &traffic_name_attribute(self.name.as_deref(), version),
        )?;
        xml::write_start(writer, "TrafficSinkAction", &self.attributes())?;
        write_position(writer, &self.position, version, warnings)?;
        if let Some(definition) = &self.traffic_definition {
            let rendered = definition.to_xml(version)?;
            warnings.extend_from_slice(rendered.warnings());
            xml::write_fragment(writer, rendered.xml())?;
        }
        xml::write_end(writer, "TrafficSinkAction")?;
        xml::write_end(writer, "TrafficAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let traffic = xml::child(node, "TrafficAction")?;
        let action = xml::child(traffic, "TrafficSinkAction")?;
        let position = xml::node_xml(xml::child(action, "Position")?)?;
        let traffic_definition = xml::optional_child(action, "TrafficDefinition")
            .map(|child| TrafficDefinition::parse_xml(&xml::node_xml(child)?))
            .transpose()?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(action, "radius")?)?,
            Position::parse_xml(&position, version)?,
            traffic_definition,
            action
                .attribute("rate")
                .map(NumericValue::parse)
                .transpose()?,
            traffic.attribute("trafficName").map(str::to_owned),
        ))
    }
}
impl_action_api!(TrafficSinkAction);

/// Speed input for a traffic swarm.
#[derive(Debug, Clone, PartialEq)]
pub enum TrafficSwarmVelocity {
    Value(NumericValue),
    Range(Range),
}

/// Swarms traffic around a central entity.
#[derive(Debug, Clone)]
pub struct TrafficSwarmAction {
    semi_major_axis: NumericValue,
    semi_minor_axis: NumericValue,
    inner_radius: NumericValue,
    offset: NumericValue,
    number_of_vehicles: i64,
    central_object: String,
    traffic_definition: TrafficProvider,
    velocity: Option<TrafficSwarmVelocity>,
    name: Option<String>,
    direction_of_travel: Option<DirectionOfTravelDistribution>,
}

impl PartialEq for TrafficSwarmAction {
    fn eq(&self, other: &Self) -> bool {
        self.attributes() == other.attributes()
            && self.central_object == other.central_object
            && self.traffic_definition == other.traffic_definition
            && self.velocity == other.velocity
            && self.direction_of_travel == other.direction_of_travel
    }
}

impl TrafficSwarmAction {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the OpenSCENARIO traffic swarm attribute set"
    )]
    pub fn new(
        semi_major_axis: NumericValue,
        semi_minor_axis: NumericValue,
        inner_radius: NumericValue,
        offset: NumericValue,
        number_of_vehicles: i64,
        central_object: impl Into<String>,
        traffic_definition: impl Into<TrafficProvider>,
        velocity: Option<TrafficSwarmVelocity>,
        name: Option<String>,
        direction_of_travel: Option<DirectionOfTravelDistribution>,
    ) -> Self {
        Self {
            semi_major_axis,
            semi_minor_axis,
            inner_radius,
            offset,
            number_of_vehicles,
            central_object: central_object.into(),
            traffic_definition: traffic_definition.into(),
            velocity,
            name,
            direction_of_travel,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![
            (
                "semiMajorAxis".to_owned(),
                self.semi_major_axis.python_string(),
            ),
            (
                "semiMinorAxis".to_owned(),
                self.semi_minor_axis.python_string(),
            ),
            ("innerRadius".to_owned(), self.inner_radius.python_string()),
            ("offset".to_owned(), self.offset.python_string()),
            (
                "numberOfVehicles".to_owned(),
                self.number_of_vehicles.to_string(),
            ),
        ];
        if let Some(TrafficSwarmVelocity::Value(value)) = &self.velocity {
            attributes.push(("velocity".to_owned(), value.python_string()));
        }
        attributes
    }

    pub fn semi_major_axis(&self) -> &NumericValue {
        &self.semi_major_axis
    }

    pub fn semi_minor_axis(&self) -> &NumericValue {
        &self.semi_minor_axis
    }

    pub fn inner_radius(&self) -> &NumericValue {
        &self.inner_radius
    }

    pub fn offset(&self) -> &NumericValue {
        &self.offset
    }

    pub fn number_of_vehicles(&self) -> i64 {
        self.number_of_vehicles
    }

    pub fn central_object(&self) -> &str {
        &self.central_object
    }

    pub fn traffic_definition(&self) -> &TrafficProvider {
        &self.traffic_definition
    }

    pub fn velocity(&self) -> Option<&TrafficSwarmVelocity> {
        self.velocity.as_ref()
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn direction_of_travel(&self) -> Option<&DirectionOfTravelDistribution> {
        self.direction_of_travel.as_ref()
    }
}

impl ActionCodec for TrafficSwarmAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match &self.traffic_definition {
            TrafficProvider::Definition(_) if version.minor() >= 3 => {
                return Err(xml::version_error(
                    "TrafficSourceAction with TrafficDefinition was depricated in OSC 1.3",
                ));
            }
            TrafficProvider::Distribution(_) if version.minor() <= 2 => {
                return Err(xml::version_error(
                    "TrafficSourceAction with TrafficDistribution was first introduced in OSC 1.3",
                ));
            }
            _ => {}
        }
        if version.minor() >= 2 && matches!(self.velocity, Some(TrafficSwarmVelocity::Value(_))) {
            return Err(xml::version_error(
                "Range for TrafficSwarmAction was introduced in OSC V1.2, \
                 velocity should not be used anymore.",
            ));
        }
        if self.direction_of_travel.is_some() && version.minor() < 2 {
            return Err(xml::version_error(
                "DirectionOfTravelDistribution was added in OSC V1.2",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "TrafficAction",
            &traffic_name_attribute(self.name.as_deref(), version),
        )?;
        xml::write_start(writer, "TrafficSwarmAction", &self.attributes())?;
        self.traffic_definition
            .write_xml(writer, version, warnings)?;
        xml::write_empty(
            writer,
            "CentralObject",
            &[("entityRef".to_owned(), self.central_object.clone())],
        )?;
        if version.minor() > 1
            && let Some(TrafficSwarmVelocity::Range(range)) = &self.velocity
        {
            xml::write_fragment(writer, &range.to_xml("InitialSpeedRange")?)?;
        }
        if let Some(direction) = &self.direction_of_travel {
            xml::write_fragment(writer, &direction.to_xml(version)?)?;
        }
        xml::write_end(writer, "TrafficSwarmAction")?;
        xml::write_end(writer, "TrafficAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let traffic = xml::child(node, "TrafficAction")?;
        let action = xml::child(traffic, "TrafficSwarmAction")?;
        let provider = action
            .children()
            .find(|child| {
                child.is_element()
                    && (child.has_tag_name("TrafficDefinition")
                        || child.has_tag_name("TrafficDistribution"))
            })
            .ok_or_else(|| Error::missing_field("TrafficDefinition", "TrafficSwarmAction"))?;
        let central = xml::child(action, "CentralObject")?;
        let velocity = if let Some(velocity) = action.attribute("velocity") {
            Some(TrafficSwarmVelocity::Value(NumericValue::parse(velocity)?))
        } else if let Some(range) = xml::optional_child(action, "InitialSpeedRange") {
            Some(TrafficSwarmVelocity::Range(Range::new(
                NumericValue::parse(required_attribute(range, "lowerLimit")?)?,
                NumericValue::parse(required_attribute(range, "upperLimit")?)?,
            )))
        } else {
            None
        };
        let direction = xml::optional_child(action, "DirectionOfTravelDistribution")
            .map(|node| DirectionOfTravelDistribution::parse_xml(&xml::node_xml(node)?, version))
            .transpose()?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(action, "semiMajorAxis")?)?,
            NumericValue::parse(required_attribute(action, "semiMinorAxis")?)?,
            NumericValue::parse(required_attribute(action, "innerRadius")?)?,
            NumericValue::parse(required_attribute(action, "offset")?)?,
            required_attribute(action, "numberOfVehicles")?
                .parse::<i64>()
                .map_err(|_| {
                    Error::invalid_attribute(
                        "numberOfVehicles",
                        action.attribute("numberOfVehicles").unwrap_or(""),
                        "an integer",
                    )
                })?,
            required_attribute(central, "entityRef")?,
            TrafficProvider::parse_node(provider, version)?,
            velocity,
            traffic.attribute("trafficName").map(str::to_owned),
            direction,
        ))
    }
}
impl_action_api!(TrafficSwarmAction);

/// Area accepted by a traffic-area action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrafficArea {
    Polygon(Polygon),
    RoadRange(RoadRange),
    RoadRanges(Vec<RoadRange>),
}

/// Spawns bounded traffic inside a polygon or road range.
#[derive(Debug, Clone, PartialEq)]
pub struct TrafficAreaAction {
    continuous: bool,
    number_of_entities: i64,
    traffic_distribution: TrafficDistribution,
    traffic_area: TrafficArea,
    name: Option<String>,
}

impl TrafficAreaAction {
    pub fn new(
        continuous: bool,
        number_of_entities: i64,
        traffic_distribution: TrafficDistribution,
        traffic_area: TrafficArea,
        name: Option<String>,
    ) -> Self {
        Self {
            continuous,
            number_of_entities,
            traffic_distribution,
            traffic_area,
            name,
        }
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("continuous".to_owned(), xml::bool_string(self.continuous)),
            (
                "numberOfEntities".to_owned(),
                self.number_of_entities.to_string(),
            ),
        ]
    }

    pub fn continuous(&self) -> bool {
        self.continuous
    }

    pub fn number_of_entities(&self) -> i64 {
        self.number_of_entities
    }

    pub fn traffic_distribution(&self) -> &TrafficDistribution {
        &self.traffic_distribution
    }

    pub fn traffic_area(&self) -> &TrafficArea {
        &self.traffic_area
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

impl ActionCodec for TrafficAreaAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if version.minor() < 3 {
            return Err(xml::version_error(
                "TrafficAreaAction was introduced in OpenSCENARIO V1.3",
            ));
        }
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(
            writer,
            "TrafficAction",
            &traffic_name_attribute(self.name.as_deref(), version),
        )?;
        xml::write_start(writer, "TrafficAreaAction", &self.attributes())?;
        xml::write_start(writer, "TrafficArea", &[])?;
        match &self.traffic_area {
            TrafficArea::Polygon(polygon) => {
                let (rendered, mut area_warnings) = polygon.to_xml_with_warnings(version)?;
                warnings.append(&mut area_warnings);
                xml::write_fragment(writer, &rendered)?;
            }
            TrafficArea::RoadRange(range) => {
                xml::write_fragment(writer, &range.to_xml(version)?)?;
            }
            TrafficArea::RoadRanges(ranges) => {
                for range in ranges {
                    xml::write_fragment(writer, &range.to_xml(version)?)?;
                }
            }
        }
        xml::write_end(writer, "TrafficArea")?;
        let (distribution, mut distribution_warnings) =
            self.traffic_distribution.to_xml_with_warnings(version)?;
        warnings.append(&mut distribution_warnings);
        xml::write_fragment(writer, &distribution)?;
        xml::write_end(writer, "TrafficAreaAction")?;
        xml::write_end(writer, "TrafficAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let traffic = xml::child(node, "TrafficAction")?;
        let action = xml::child(traffic, "TrafficAreaAction")?;
        let area = xml::child(action, "TrafficArea")?;
        let traffic_area = if let Some(polygon) = xml::optional_child(area, "Polygon") {
            TrafficArea::Polygon(Polygon::parse_xml(&xml::node_xml(polygon)?, version)?)
        } else {
            let ranges = area
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("RoadRange"))
                .map(|range| RoadRange::parse_xml(&xml::node_xml(range)?))
                .collect::<Result<Vec<_>, _>>()?;
            match ranges.len() {
                0 => {
                    return Err(Error::missing_field("RoadRange", "TrafficArea"));
                }
                1 => TrafficArea::RoadRange(
                    ranges
                        .into_iter()
                        .next()
                        .ok_or_else(|| Error::missing_field("RoadRange", "TrafficArea"))?,
                ),
                _ => TrafficArea::RoadRanges(ranges),
            }
        };
        let distribution = xml::child(action, "TrafficDistribution")?;
        Ok(Self::new(
            xml::bool_attr(action, "continuous")?,
            required_attribute(action, "numberOfEntities")?
                .parse::<i64>()
                .map_err(|_| {
                    Error::invalid_attribute(
                        "numberOfEntities",
                        action.attribute("numberOfEntities").unwrap_or(""),
                        "an integer",
                    )
                })?,
            TrafficDistribution::parse_xml(&xml::node_xml(distribution)?, version)?,
            traffic_area,
            traffic.attribute("trafficName").map(str::to_owned),
        ))
    }
}
impl_action_api!(TrafficAreaAction);

/// Environment or catalog reference accepted by an environment action.
#[derive(Debug, Clone, PartialEq)]
pub enum EnvironmentSource {
    CatalogReference(CatalogReference),
    Environment(Box<Environment>),
}

impl EnvironmentSource {
    pub fn catalog_reference(reference: CatalogReference) -> Self {
        Self::CatalogReference(reference)
    }

    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        match self {
            Self::CatalogReference(reference) => reference.write_to(writer, "CatalogReference"),
            Self::Environment(environment) => {
                let (rendered, mut environment_warnings) =
                    environment.to_xml_with_warnings(version)?;
                warnings.append(&mut environment_warnings);
                xml::write_fragment(writer, &rendered)
            }
        }
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let rendered = xml::node_xml(node)?;
        if node.has_tag_name("CatalogReference") {
            CatalogReference::parse_xml(&rendered).map(Self::catalog_reference)
        } else {
            Environment::parse_xml(&rendered, version)
                .map(|value| Self::Environment(Box::new(value)))
        }
    }
}

impl From<Environment> for EnvironmentSource {
    fn from(value: Environment) -> Self {
        Self::Environment(Box::new(value))
    }
}

impl From<CatalogReference> for EnvironmentSource {
    fn from(value: CatalogReference) -> Self {
        Self::CatalogReference(value)
    }
}

/// Replaces the scenario environment.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentAction {
    environment: EnvironmentSource,
}

impl EnvironmentAction {
    pub fn new(environment: impl Into<EnvironmentSource>) -> Self {
        Self {
            environment: environment.into(),
        }
    }

    pub fn environment(&self) -> &EnvironmentSource {
        &self.environment
    }
}

impl ActionCodec for EnvironmentAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "GlobalAction", &[])?;
        xml::write_start(writer, "EnvironmentAction", &[])?;
        self.environment.write_xml(writer, version, warnings)?;
        xml::write_end(writer, "EnvironmentAction")?;
        xml::write_end(writer, "GlobalAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::child(node, "EnvironmentAction")?;
        let environment = action
            .children()
            .find(roxmltree::Node::is_element)
            .ok_or_else(|| Error::missing_field("Environment", "EnvironmentAction"))?;
        Ok(Self::new(EnvironmentSource::parse_node(
            environment,
            version,
        )?))
    }
}
impl_action_api!(EnvironmentAction);
