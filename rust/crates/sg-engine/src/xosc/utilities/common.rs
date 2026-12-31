use std::fmt::Debug;

use quick_xml::Writer;

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
use super::xml;

pub trait UtilityCodec: Sized + Clone + PartialEq + Debug {
    fn write_xml(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
        warnings: &mut Vec<Warning>,
    ) -> Result<(), Error>;

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error>;

    fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        self.to_xml_with_warnings(version).map(|(xml, _)| xml)
    }

    fn to_xml_with_warnings(
        &self,
        version: OpenScenarioVersion,
    ) -> Result<(String, Vec<Warning>), Error> {
        let mut writer = Writer::new(Vec::new());
        let mut warnings = Vec::new();
        self.write_xml(&mut writer, version, &mut warnings)?;
        Ok((xml::finish(writer)?, warnings))
    }

    fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = xml::parse_document(xml)?;
        Self::parse_node(document.root_element(), version)
    }
}

macro_rules! impl_utility_api {
    ($($utility:ty),+ $(,)?) => {
        $(
            impl $utility {
                pub fn to_xml(
                    &self,
                    version: OpenScenarioVersion,
                ) -> Result<String, Error> {
                    crate::xosc::utilities::common::UtilityCodec::to_xml(
                        self,
                        version,
                    )
                }

                pub fn to_xml_with_warnings(
                    &self,
                    version: OpenScenarioVersion,
                ) -> Result<(String, Vec<Warning>), Error> {
                    crate::xosc::utilities::common::UtilityCodec::to_xml_with_warnings(
                        self,
                        version,
                    )
                }

                pub fn parse_xml(
                    xml: &str,
                    version: OpenScenarioVersion,
                ) -> Result<Self, Error> {
                    crate::xosc::utilities::common::UtilityCodec::parse_xml(
                        xml,
                        version,
                    )
                }
            }
        )+
    };
}

pub(crate) use impl_utility_api;
