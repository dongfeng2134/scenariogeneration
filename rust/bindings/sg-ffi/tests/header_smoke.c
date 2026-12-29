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

    sg_document *parameters = NULL;
    if (sg_document_new_parameter_declarations(&parameters) != SG_STATUS_OK) {
        return 3;
    }
    if (sg_document_set_version(parameters, 1, 2) != SG_STATUS_OK) {
        sg_document_release(parameters);
        return 4;
    }
    const uint8_t name[] = "p";
    const uint8_t type[] = "integer";
    const uint8_t value[] = "1";
    if (sg_document_add_parameter_declaration(
            parameters,
            name,
            sizeof(name) - 1,
            type,
            sizeof(type) - 1,
            value,
            sizeof(value) - 1) != SG_STATUS_OK) {
        sg_document_release(parameters);
        return 5;
    }
    if (sg_document_serialize_xml(parameters, &bytes) != SG_STATUS_OK) {
        sg_document_release(parameters);
        return 6;
    }
    if (sg_document_warning_count(parameters) != 1) {
        sg_bytes_free(&bytes);
        sg_document_release(parameters);
        return 7;
    }
    sg_bytes_free(&bytes);
    sg_document_release(parameters);
    return 0;
}
