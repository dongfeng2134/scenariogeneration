#include <sg/sg.h>

int main(void) {
    const uint8_t xml[] =
        "<FileHeader description=\"smoke\" author=\"tester\" "
        "revMajor=\"1\" revMinor=\"4\" date=\"2026-12-29T12:34:56.789000\"/>";
    sg_document *document = NULL;
    sg_bytes bytes = {NULL, 0};

    if (sg_document_parse_xml(xml, sizeof(xml) - 1, &document) != SG_STATUS_OK) {
        return 1;
    }
    if (sg_document_serialize_xml(document, &bytes) != SG_STATUS_OK) {
        sg_document_release(document);
        return 2;
    }

    sg_bytes_free(&bytes);
    sg_document_release(document);
    return 0;
}
