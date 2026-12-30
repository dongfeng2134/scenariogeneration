use std::fs;
use std::path::Path;

use quick_xml::Writer;
use quick_xml::events::{BytesCData, BytesEnd, BytesStart, BytesText, Event};

use crate::error::Error;

/// Render a compact XML document with an optional declaration.
pub fn compact_xml(xml: &str, declaration: bool) -> Result<String, Error> {
    render_xml(xml, false, declaration)
}

/// Render XML with four-space indentation and an optional declaration.
pub fn pretty_xml(xml: &str, declaration: bool) -> Result<String, Error> {
    render_xml(xml, true, declaration)
}

/// Write an XML document to disk, creating parent directories as needed.
pub fn write_xml(
    xml: &str,
    filename: impl AsRef<Path>,
    pretty: bool,
    declaration: bool,
) -> Result<(), Error> {
    let rendered = if pretty {
        pretty_xml(xml, declaration)?
    } else {
        compact_xml(xml, declaration)?
    };
    let filename = filename.as_ref();
    if let Some(parent) = filename.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| Error::validation(format!("failed to create {parent:?}: {error}")))?;
    }
    fs::write(filename, rendered).map_err(|error| {
        Error::validation(format!("failed to write {}: {error}", filename.display()))
    })
}

fn render_xml(xml: &str, pretty: bool, declaration: bool) -> Result<String, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let mut writer = Writer::new(Vec::new());
    write_node(&mut writer, document.root_element(), 0, pretty)?;
    let body = String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))?;
    if declaration {
        if pretty {
            Ok(format!("<?xml version='1.0' encoding='utf-8'?>\n{body}\n"))
        } else {
            Ok(format!("<?xml version='1.0' encoding='utf-8'?>\n{body}"))
        }
    } else {
        Ok(body)
    }
}

pub(crate) fn validation_copy(xml: &str) -> Result<String, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    let mut writer = Writer::new(Vec::new());
    append_validation_node(&mut writer, document.root_element())?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

fn append_validation_node(
    writer: &mut Writer<Vec<u8>>,
    node: roxmltree::Node<'_, '_>,
) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        if attribute.name() == "noNamespaceSchemaLocation" || attribute.name() == "schemaLocation" {
            continue;
        }
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;
        for child in node.children() {
            if child.is_element() {
                append_validation_node(writer, child)?;
            } else if let Some(text) = child.text()
                && !text.is_empty()
            {
                writer
                    .write_event(Event::Text(BytesText::new(text)))
                    .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;
            }
        }
        writer
            .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))
    } else if let Some(text) = node.text()
        && !text.is_empty()
    {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;
        writer
            .write_event(Event::Text(BytesText::new(text)))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))
    } else {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))
    }
}

fn write_node(
    writer: &mut Writer<Vec<u8>>,
    node: roxmltree::Node<'_, '_>,
    depth: usize,
    pretty: bool,
) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }

    let has_children = node.children().any(|child| child.is_element());
    let has_text = node
        .children()
        .any(|child| child.is_text() && !child.text().unwrap_or("").trim().is_empty());

    if !has_children && !has_text {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;
        return Ok(());
    }

    writer
        .write_event(Event::Start(start))
        .map_err(|error| Error::xml(format!("failed to write XML: {error}")))?;

    if !has_children {
        let text = node
            .children()
            .filter_map(|child| child.text())
            .collect::<String>();
        if let Some(cdata) = text
            .strip_prefix("<![CDATA[")
            .and_then(|value| value.strip_suffix("]]>"))
        {
            writer
                .write_event(Event::CData(BytesCData::new(cdata)))
                .map_err(|error| Error::xml(format!("failed to write CDATA: {error}")))?;
        } else {
            writer
                .write_event(Event::Text(BytesText::new(&text)))
                .map_err(|error| Error::xml(format!("failed to write text: {error}")))?;
        }
    } else if has_text {
        for child in node.children() {
            if let Some(text) = child.text() {
                if !text.trim().is_empty() {
                    writer
                        .write_event(Event::Text(BytesText::new(text)))
                        .map_err(|error| Error::xml(format!("failed to write text: {error}")))?;
                }
            } else if child.is_element() {
                write_node(writer, child, depth + 1, false)?;
            }
        }
    } else if pretty {
        for child in node.children().filter(roxmltree::Node::is_element) {
            writer
                .write_event(Event::Text(BytesText::new("\n")))
                .map_err(|error| Error::xml(format!("failed to write indentation: {error}")))?;
            writer
                .write_event(Event::Text(BytesText::new(&"    ".repeat(depth + 1))))
                .map_err(|error| Error::xml(format!("failed to write indentation: {error}")))?;
            write_node(writer, child, depth + 1, true)?;
        }
        writer
            .write_event(Event::Text(BytesText::new("\n")))
            .map_err(|error| Error::xml(format!("failed to write indentation: {error}")))?;
        writer
            .write_event(Event::Text(BytesText::new(&"    ".repeat(depth))))
            .map_err(|error| Error::xml(format!("failed to write indentation: {error}")))?;
    } else {
        for child in node.children().filter(roxmltree::Node::is_element) {
            write_node(writer, child, depth + 1, false)?;
        }
    }

    writer
        .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
        .map_err(|error| Error::xml(format!("failed to write XML: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_prints_with_four_spaces_and_preserves_spaces() {
        let output = pretty_xml(
            "<root><value name=\"double  spaced\">a  b   c</value></root>",
            false,
        )
        .unwrap();
        assert_eq!(
            output,
            "<root>\n    <value name=\"double  spaced\">a  b   c</value>\n</root>"
        );
    }

    #[test]
    fn writes_declaration_and_cdata() {
        let output = pretty_xml(
            "<root><geo>&lt;![CDATA[+proj=utm +zone=32]]&gt;</geo></root>",
            true,
        )
        .unwrap();
        assert!(output.starts_with("<?xml version='1.0' encoding='utf-8'?>\n"));
        assert!(output.contains("<![CDATA[+proj=utm +zone=32]]>"));
    }
}
