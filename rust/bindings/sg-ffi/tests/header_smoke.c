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

    sg_document *variables = NULL;
    if (sg_document_new_variable_declarations(&variables) != SG_STATUS_OK) {
        return 8;
    }
    if (sg_document_set_version(variables, 1, 2) != SG_STATUS_OK) {
        sg_document_release(variables);
        return 9;
    }
    const uint8_t variable_name[] = "v";
    const uint8_t variable_type[] = "boolean";
    const uint8_t variable_value[] = "True";
    if (sg_document_add_variable_declaration(
            variables,
            variable_name,
            sizeof(variable_name) - 1,
            variable_type,
            sizeof(variable_type) - 1,
            variable_value,
            sizeof(variable_value) - 1) != SG_STATUS_OK) {
        sg_document_release(variables);
        return 10;
    }
    if (sg_document_serialize_xml(variables, &bytes) != SG_STATUS_OK) {
        sg_document_release(variables);
        return 11;
    }
    sg_bytes_free(&bytes);
    sg_document_release(variables);

    sg_axle front = {0.5, 0.65, 1.6, 2.8, 0.35};
    sg_axle rear = {0.0, 0.65, 1.6, 0.0, 0.35};
    sg_document *axles = NULL;
    if (sg_document_new_axles(&front, &rear, &axles) != SG_STATUS_OK) {
        return 12;
    }
    if (sg_document_add_additional_axle(axles, &rear) != SG_STATUS_OK) {
        sg_document_release(axles);
        return 13;
    }
    sg_document_release(axles);

    const uint8_t entity_name[] = "ego";
    const uint8_t *types[] = {variable_type};
    const size_t type_lens[] = {sizeof(variable_type) - 1};
    sg_document *entity = NULL;
    if (sg_document_new_entity_by_types(
            entity_name,
            sizeof(entity_name) - 1,
            types,
            type_lens,
            1,
            &entity) != SG_STATUS_OK) {
        return 14;
    }
    sg_document_release(entity);
    return 0;
}
