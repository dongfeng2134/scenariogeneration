use quick_xml::Writer;

use crate::error::Error;

use super::super::catalog_reference::CatalogReference;
use super::super::diagnostics::Warning;
use super::super::enums::{FollowingMode, ReferenceContext};
use super::super::license::required_attribute;
use super::super::numeric::NumericValue;
use super::super::position_basic::Position;
use super::super::position_navigation::{Route, Trajectory};
use super::super::position_route::{RouteRef, TrajectoryRef};
use super::super::time_reference::TimeReference;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

fn write_route_ref(
    writer: &mut Writer<Vec<u8>>,
    route_ref: &RouteRef,
    version: OpenScenarioVersion,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    match route_ref {
        RouteRef::Route(route) => {
            let (route_xml, route_warnings) = route.to_xml_with_warnings(version)?;
            warnings.extend(route_warnings);
            xml::write_fragment(writer, &route_xml)
        }
        RouteRef::CatalogReference(reference) => {
            let reference_xml = reference.to_xml()?;
            xml::write_fragment(writer, &reference_xml)
        }
    }
}

fn write_trajectory_ref(
    writer: &mut Writer<Vec<u8>>,
    trajectory_ref: &TrajectoryRef,
    version: OpenScenarioVersion,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    match trajectory_ref {
        TrajectoryRef::Trajectory(trajectory) => {
            let (trajectory_xml, trajectory_warnings) = trajectory.to_xml_with_warnings(version)?;
            warnings.extend(trajectory_warnings);
            xml::write_fragment(writer, &trajectory_xml)
        }
        TrajectoryRef::CatalogReference(reference) => {
            let reference_xml = reference.to_xml()?;
            xml::write_fragment(writer, &reference_xml)
        }
    }
}

fn parse_route_ref(
    node: roxmltree::Node<'_, '_>,
    version: OpenScenarioVersion,
) -> Result<RouteRef, Error> {
    if let Some(route) = xml::optional_child(node, "Route") {
        let route_xml = xml::node_xml(route)?;
        return Route::parse_xml(&route_xml, version).map(RouteRef::route);
    }
    if let Some(reference) = xml::optional_child(node, "CatalogReference") {
        let reference_xml = xml::node_xml(reference)?;
        return CatalogReference::parse_xml(&reference_xml).map(RouteRef::catalog_reference);
    }
    Err(Error::missing_field("Route", "AssignRouteAction"))
}

fn parse_trajectory_ref(
    node: roxmltree::Node<'_, '_>,
    version: OpenScenarioVersion,
) -> Result<TrajectoryRef, Error> {
    if let Some(trajectory) = xml::optional_child(node, "Trajectory") {
        let trajectory_xml = xml::node_xml(trajectory)?;
        return Trajectory::parse_xml(&trajectory_xml, version).map(TrajectoryRef::trajectory);
    }
    if let Some(reference) = xml::optional_child(node, "CatalogReference") {
        let reference_xml = xml::node_xml(reference)?;
        return CatalogReference::parse_xml(&reference_xml).map(TrajectoryRef::catalog_reference);
    }
    Err(Error::missing_field("Trajectory", "FollowTrajectoryAction"))
}

/// Moves an entity directly to a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeleportAction {
    position: Position,
}

impl TeleportAction {
    pub fn new(position: Position) -> Self {
        Self { position }
    }

    pub fn position(&self) -> &Position {
        &self.position
    }
}

impl ActionCodec for TeleportAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "TeleportAction", &[])?;
        let (position_xml, position_warnings) =
            self.position.to_xml_with_warnings("Position", version)?;
        warnings.extend(position_warnings);
        xml::write_fragment(writer, &position_xml)?;
        xml::write_end(writer, "TeleportAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = xml::path(node, &["TeleportAction", "Position"])?;
        let position_xml = xml::node_xml(position)?;
        Position::parse_xml(&position_xml, version).map(Self::new)
    }
}
impl_action_api!(TeleportAction);

/// Requests a route selected at runtime by the executing system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RandomRouteAction;

impl ActionCodec for RandomRouteAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 3) {
            return Err(xml::version_error(
                "RandomRouteAction was introduced in OSC V1.3",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "RoutingAction", &[])?;
        xml::write_empty(writer, "RandomRouteAction", &[])?;
        xml::write_end(writer, "RoutingAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        xml::path(node, &["RoutingAction", "RandomRouteAction"])?;
        Ok(Self)
    }
}
impl_action_api!(RandomRouteAction);

/// Assigns a named or catalog-referenced route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignRouteAction {
    route_ref: RouteRef,
}

impl AssignRouteAction {
    pub fn new(route_ref: RouteRef) -> Self {
        Self { route_ref }
    }

    pub fn route_ref(&self) -> &RouteRef {
        &self.route_ref
    }
}

impl ActionCodec for AssignRouteAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "RoutingAction", &[])?;
        xml::write_start(writer, "AssignRouteAction", &[])?;
        write_route_ref(writer, &self.route_ref, version, warnings)?;
        xml::write_end(writer, "AssignRouteAction")?;
        xml::write_end(writer, "RoutingAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["RoutingAction", "AssignRouteAction"])?;
        parse_route_ref(action, version).map(Self::new)
    }
}
impl_action_api!(AssignRouteAction);

/// Routes an entity toward a target position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquirePositionAction {
    position: Position,
}

impl AcquirePositionAction {
    pub fn new(position: Position) -> Self {
        Self { position }
    }

    pub fn position(&self) -> &Position {
        &self.position
    }
}

impl ActionCodec for AcquirePositionAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "RoutingAction", &[])?;
        xml::write_start(writer, "AcquirePositionAction", &[])?;
        let (position_xml, position_warnings) =
            self.position.to_xml_with_warnings("Position", version)?;
        warnings.extend(position_warnings);
        xml::write_fragment(writer, &position_xml)?;
        xml::write_end(writer, "AcquirePositionAction")?;
        xml::write_end(writer, "RoutingAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let position = xml::path(
            node,
            &["RoutingAction", "AcquirePositionAction", "Position"],
        )?;
        let position_xml = xml::node_xml(position)?;
        Position::parse_xml(&position_xml, version).map(Self::new)
    }
}
impl_action_api!(AcquirePositionAction);

/// Follows a trajectory with a selected following mode and time reference.
#[derive(Debug, Clone, PartialEq)]
pub struct FollowTrajectoryAction {
    trajectory_ref: TrajectoryRef,
    following_mode: FollowingMode,
    time_reference: TimeReference,
    initial_distance_offset: Option<NumericValue>,
}

impl FollowTrajectoryAction {
    pub fn new(
        trajectory_ref: TrajectoryRef,
        following_mode: FollowingMode,
        time_reference: TimeReference,
        initial_distance_offset: Option<NumericValue>,
    ) -> Self {
        Self {
            trajectory_ref,
            following_mode,
            time_reference,
            initial_distance_offset,
        }
    }

    pub fn with_timing(
        trajectory_ref: TrajectoryRef,
        following_mode: FollowingMode,
        reference_domain: Option<ReferenceContext>,
        scale: Option<NumericValue>,
        offset: Option<NumericValue>,
        initial_distance_offset: Option<NumericValue>,
    ) -> Result<Self, Error> {
        Ok(Self::new(
            trajectory_ref,
            following_mode,
            TimeReference::new(reference_domain, scale, offset)?,
            initial_distance_offset,
        ))
    }

    pub fn trajectory_ref(&self) -> &TrajectoryRef {
        &self.trajectory_ref
    }

    pub fn following_mode(&self) -> &FollowingMode {
        &self.following_mode
    }

    pub fn time_reference(&self) -> &TimeReference {
        &self.time_reference
    }

    pub fn initial_distance_offset(&self) -> Option<&NumericValue> {
        self.initial_distance_offset.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        self.initial_distance_offset
            .as_ref()
            .filter(|value| {
                !matches!(value, NumericValue::Number(number) if *number == 0.0)
                    && **value != NumericValue::Unset
                    && !matches!(value, NumericValue::Expression(text) if text.is_empty())
            })
            .map(|value| vec![("initialDistanceOffset".to_owned(), value.python_string())])
            .unwrap_or_default()
    }
}

impl ActionCodec for FollowTrajectoryAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "RoutingAction", &[])?;
        xml::write_start(writer, "FollowTrajectoryAction", &self.attributes())?;
        if version == OpenScenarioVersion::new(1, 0) {
            write_trajectory_ref(writer, &self.trajectory_ref, version, warnings)?;
        } else {
            xml::write_start(writer, "TrajectoryRef", &[])?;
            write_trajectory_ref(writer, &self.trajectory_ref, version, warnings)?;
            xml::write_end(writer, "TrajectoryRef")?;
        }
        let time_reference_xml = self.time_reference.to_xml(version)?;
        xml::write_fragment(writer, &time_reference_xml)?;
        xml::write_empty(
            writer,
            "TrajectoryFollowingMode",
            &[(
                "followingMode".to_owned(),
                self.following_mode.wire_name(version)?.0.to_owned(),
            )],
        )?;
        xml::write_end(writer, "FollowTrajectoryAction")?;
        xml::write_end(writer, "RoutingAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["RoutingAction", "FollowTrajectoryAction"])?;
        let time_reference_node = xml::child(action, "TimeReference")?;
        let time_reference = TimeReference::parse_xml(&xml::node_xml(time_reference_node)?)?;
        let following_mode = FollowingMode::parse(required_attribute(
            xml::child(action, "TrajectoryFollowingMode")?,
            "followingMode",
        )?)?;
        let trajectory_scope = match xml::optional_child(action, "TrajectoryRef") {
            Some(scope) => scope,
            None => action,
        };
        let trajectory_ref = parse_trajectory_ref(trajectory_scope, version)?;
        Ok(Self::new(
            trajectory_ref,
            following_mode,
            time_reference,
            action
                .attribute("initialDistanceOffset")
                .map(NumericValue::parse)
                .transpose()?,
        ))
    }
}
impl_action_api!(FollowTrajectoryAction);
