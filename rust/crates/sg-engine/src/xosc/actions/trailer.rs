use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;
use super::common::{ActionCodec, impl_action_api};
use super::xml;

/// Connects a trailer entity to the reference entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectTrailerAction {
    trailer_ref: String,
}

impl ConnectTrailerAction {
    pub fn new(trailer_ref: impl Into<String>) -> Self {
        Self {
            trailer_ref: trailer_ref.into(),
        }
    }

    pub fn trailer_ref(&self) -> &str {
        &self.trailer_ref
    }
}

impl ActionCodec for ConnectTrailerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 3) {
            return Err(xml::version_error(
                "ConnectTrailerAction was added in OSC V1.3",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "TrailerAction", &[])?;
        xml::write_empty(
            writer,
            "ConnectTrailerAction",
            &[("trailerRef".to_owned(), self.trailer_ref.clone())],
        )?;
        xml::write_end(writer, "TrailerAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let action = xml::path(node, &["TrailerAction", "ConnectTrailerAction"])?;
        Ok(Self::new(required_attribute(action, "trailerRef")?))
    }
}
impl_action_api!(ConnectTrailerAction);

/// Disconnects the currently connected trailer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DisconnectTrailerAction;

impl ActionCodec for DisconnectTrailerAction {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        _warnings: &mut Vec<Warning>,
    ) -> Result<(), Error> {
        if !xml::supported_at_least(version, 3) {
            return Err(xml::version_error(
                "DisconnectTrailerAction was added in OSC V1.3",
            ));
        }
        xml::write_start(writer, "PrivateAction", &[])?;
        xml::write_start(writer, "TrailerAction", &[])?;
        xml::write_empty(writer, "DisconnectTrailerAction", &[])?;
        xml::write_end(writer, "TrailerAction")?;
        xml::write_end(writer, "PrivateAction")
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        _version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        xml::path(node, &["TrailerAction", "DisconnectTrailerAction"])?;
        Ok(Self)
    }
}
impl_action_api!(DisconnectTrailerAction);
