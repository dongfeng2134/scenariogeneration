use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};

use crate::error::{Error, ErrorCode};

use super::super::license::required_attribute;
use super::super::version::OpenScenarioVersion;

pub(crate) fn finish(writer: Writer<Vec<u8>>) -> Result<String, Error> {
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

pub(crate) fn write_start(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (attribute, value) in attributes {
        element.push_attribute((attribute.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Start(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

pub(crate) fn write_empty(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (attribute, value) in attributes {
        element.push_attribute((attribute.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

pub(crate) fn write_text_element(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
    text: &str,
) -> Result<(), Error> {
    write_start(writer, name, attributes)?;
    writer
        .write_event(Event::Text(BytesText::new(text)))
        .map_err(|error| Error::xml(format!("failed to write {name} text: {error}")))?;
    write_end(writer, name)
}

pub(crate) fn write_end(writer: &mut Writer<Vec<u8>>, name: &str) -> Result<(), Error> {
    writer
        .write_event(Event::End(BytesEnd::new(name)))
        .map_err(|error| Error::xml(format!("failed to write {name} end: {error}")))
}

pub(crate) fn child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

pub(crate) fn path<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tags: &[&str],
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    let mut current = node;
    for tag in tags {
        current = child(current, tag)?;
    }
    Ok(current)
}

pub(crate) fn optional_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
}

pub(crate) fn parse_document(xml: &str) -> Result<roxmltree::Document<'_>, Error> {
    roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))
}

pub(crate) fn node_xml(node: roxmltree::Node<'_, '_>) -> Result<String, Error> {
    fn write_node(
        writer: &mut Writer<Vec<u8>>,
        node: roxmltree::Node<'_, '_>,
    ) -> Result<(), Error> {
        let attributes = node
            .attributes()
            .map(|attribute| (attribute.name().to_owned(), attribute.value().to_owned()))
            .collect::<Vec<_>>();
        let has_text = node.text().is_some_and(|text| !text.is_empty());
        let has_children = node.children().any(|child| child.is_element());
        if !has_text && !has_children {
            return write_empty(writer, node.tag_name().name(), &attributes);
        }
        write_start(writer, node.tag_name().name(), &attributes)?;
        for child in node.children() {
            if child.is_element() {
                write_node(writer, child)?;
            } else if let Some(text) = child.text()
                && !text.is_empty()
            {
                writer
                    .write_event(Event::Text(BytesText::new(text)))
                    .map_err(|error| Error::xml(format!("failed to write XML text: {error}")))?;
            }
        }
        write_end(writer, node.tag_name().name())
    }

    let mut writer = Writer::new(Vec::new());
    write_node(&mut writer, node)?;
    finish(writer)
}

pub(crate) fn write_fragment(writer: &mut Writer<Vec<u8>>, xml: &str) -> Result<(), Error> {
    let document = parse_document(xml)?;
    write_node(writer, document.root_element())
}

fn write_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let attributes = node
        .attributes()
        .map(|attribute| (attribute.name().to_owned(), attribute.value().to_owned()))
        .collect::<Vec<_>>();
    let has_text = node.text().is_some_and(|text| !text.is_empty());
    let has_children = node.children().any(|child| child.is_element());
    if !has_text && !has_children {
        return write_empty(writer, node.tag_name().name(), &attributes);
    }
    write_start(writer, node.tag_name().name(), &attributes)?;
    for child in node.children() {
        if child.is_element() {
            write_node(writer, child)?;
        } else if let Some(text) = child.text()
            && !text.is_empty()
        {
            writer
                .write_event(Event::Text(BytesText::new(text)))
                .map_err(|error| Error::xml(format!("failed to write XML text: {error}")))?;
        }
    }
    write_end(writer, node.tag_name().name())
}

pub(crate) fn bool_attr(node: roxmltree::Node<'_, '_>, name: &str) -> Result<bool, Error> {
    let value = required_attribute(node, name)?;
    parse_bool(value)
}

pub(crate) fn parse_bool(value: &str) -> Result<bool, Error> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "1" => Ok(true),
        "false" | "0" => Ok(false),
        _ => Err(Error::new(
            ErrorCode::InvalidAttribute,
            format!("`{value}` is not a boolean"),
        )),
    }
}

pub(crate) fn optional_bool_attr(
    node: roxmltree::Node<'_, '_>,
    name: &str,
) -> Result<Option<bool>, Error> {
    node.attribute(name)
        .map(|value| match value.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(true),
            "false" | "0" => Ok(false),
            _ => Err(Error::new(
                ErrorCode::InvalidAttribute,
                format!("XML attribute `{name}` with value `{value}` is not a boolean"),
            )),
        })
        .transpose()
}

pub(crate) fn bool_string(value: bool) -> String {
    if value { "true" } else { "false" }.to_owned()
}

pub(crate) fn supported_at_least(version: OpenScenarioVersion, minor: i32) -> bool {
    1 <= version.major() && minor <= version.minor()
}

pub(crate) fn version_error(message: impl Into<String>) -> Error {
    Error::new(ErrorCode::VersionFeature, message)
}
