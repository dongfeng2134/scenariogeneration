use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::Error;

use super::super::diagnostics::Warning;
use super::super::version::OpenScenarioVersion;
pub(crate) use super::super::xml::{append_rendered, render_node};

pub(crate) fn finish(
    writer: Writer<Vec<u8>>,
    warnings: Vec<Warning>,
) -> Result<(String, Vec<Warning>), Error> {
    let xml = String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
    Ok((xml, warnings))
}

pub(crate) fn write_empty(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

pub(crate) fn write_start(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Start(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

pub(crate) fn write_end(writer: &mut Writer<Vec<u8>>, name: &str) -> Result<(), Error> {
    writer
        .write_event(Event::End(BytesEnd::new(name)))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

pub(crate) fn append_position(
    writer: &mut Writer<Vec<u8>>,
    position: &super::super::position_basic::Position,
    version: OpenScenarioVersion,
    warnings: &mut Vec<Warning>,
) -> Result<(), Error> {
    let (xml, mut position_warnings) = position.to_xml_with_warnings("Position", version)?;
    warnings.append(&mut position_warnings);
    append_rendered(writer, &xml)
}

pub(crate) fn element_root(xml: &str) -> Result<roxmltree::Document<'_>, Error> {
    roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))
}

pub(crate) fn find_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

pub(crate) fn find_condition<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    if node.has_tag_name(tag) {
        return Ok(node);
    }
    find_child(node, tag)
}
