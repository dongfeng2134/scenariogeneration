use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::Error;

/// Append an already rendered XML fragment without parsing it again.
pub(crate) fn append_rendered(writer: &mut Writer<Vec<u8>>, xml: &str) -> Result<(), Error> {
    writer.get_mut().extend_from_slice(xml.as_bytes());
    Ok(())
}

/// Render a parsed XML node back to its compact XML representation.
pub(crate) fn render_node(node: roxmltree::Node<'_, '_>) -> Result<String, Error> {
    let mut writer = Writer::new(Vec::new());
    append_node(&mut writer, node)?;
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

fn append_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in node.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}
