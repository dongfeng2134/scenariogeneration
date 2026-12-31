#ifndef SCENARIOGENERATION_SG_H
#define SCENARIOGENERATION_SG_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum sg_status {
    SG_STATUS_OK = 0,
    SG_STATUS_INVALID_ARGUMENT = 1,
    SG_STATUS_XML = 2,
    SG_STATUS_MISSING_ATTRIBUTE = 3,
    SG_STATUS_INVALID_ATTRIBUTE = 4,
    SG_STATUS_VERSION_FEATURE = 5,
    SG_STATUS_INTERNAL = 6,
    SG_STATUS_INVALID_ENUM = 7,
    SG_STATUS_VALIDATION = 8,
    SG_STATUS_XML_STRUCTURE = 9
} sg_status;

typedef enum sg_compatibility_profile {
    SG_COMPATIBILITY_CURRENT = 0,
    SG_COMPATIBILITY_LEGACY_PYTHON_0_16 = 1
} sg_compatibility_profile;

typedef struct sg_document sg_document;
typedef struct sg_open_drive sg_open_drive;

typedef struct sg_bytes {
    uint8_t *data;
    size_t len;
} sg_bytes;

typedef struct sg_axle {
    double max_steering;
    double wheel_diameter;
    double track_width;
    double position_x;
    double position_z;
} sg_axle;

/* Packed version: major in the high 16 bits, minor in the low 16 bits. */
uint32_t sg_abi_version(void);

sg_status sg_xosc_validate_schema(
    const uint8_t *data,
    size_t len,
    int32_t *out_valid);

sg_status sg_xodr_validate_schema(
    const uint8_t *data,
    size_t len,
    int32_t *out_valid);

sg_status sg_open_drive_new(
    const uint8_t *name,
    size_t name_len,
    sg_open_drive **out_document);

sg_status sg_open_drive_add_straight_road(
    sg_open_drive *document,
    int32_t road_id,
    double length,
    int32_t left_lanes,
    int32_t right_lanes,
    double lane_width);

sg_status sg_open_drive_link_roads(
    sg_open_drive *document,
    int32_t predecessor_road_id,
    int32_t successor_road_id);

sg_status sg_open_drive_set_road_elevation(
    sg_open_drive *document,
    int32_t road_id,
    double s,
    double a,
    double b,
    double c,
    double d);

sg_status sg_open_drive_set_road_superelevation(
    sg_open_drive *document,
    int32_t road_id,
    double s,
    double a,
    double b,
    double c,
    double d);

sg_status sg_open_drive_adjust_roads_and_lanes(sg_open_drive *document);
sg_status sg_open_drive_adjust_elevations(sg_open_drive *document);
sg_status sg_open_drive_adjust_roadmarks(sg_open_drive *document);

sg_status sg_open_drive_serialize_xml(
    const sg_open_drive *document,
    sg_bytes *out_bytes);

size_t sg_open_drive_road_count(const sg_open_drive *document);
size_t sg_open_drive_warning_count(const sg_open_drive *document);

const uint8_t *sg_open_drive_warning_message(
    const sg_open_drive *document,
    size_t index,
    size_t *len);

void sg_open_drive_release(sg_open_drive *document);

sg_status sg_document_parse_xml(
    const uint8_t *data,
    size_t len,
    sg_document **out_document);

sg_status sg_document_parse_xml_with_profile(
    const uint8_t *data,
    size_t len,
    sg_compatibility_profile profile,
    sg_document **out_document);

sg_status sg_document_new_parameter_declarations(
    sg_document **out_document);

sg_status sg_document_set_version(
    sg_document *document,
    int32_t major,
    int32_t minor);

sg_status sg_document_add_parameter_declaration(
    sg_document *document,
    const uint8_t *name,
    size_t name_len,
    const uint8_t *parameter_type,
    size_t parameter_type_len,
    const uint8_t *value,
    size_t value_len);

sg_status sg_document_new_variable_declarations(
    sg_document **out_document);

sg_status sg_document_add_variable_declaration(
    sg_document *document,
    const uint8_t *name,
    size_t name_len,
    const uint8_t *variable_type,
    size_t variable_type_len,
    const uint8_t *value,
    size_t value_len);

sg_status sg_document_new_axles(
    const sg_axle *front_axle,
    const sg_axle *rear_axle,
    sg_document **out_document);

sg_status sg_document_add_additional_axle(
    sg_document *document,
    const sg_axle *axle);

sg_status sg_document_new_entity_by_types(
    const uint8_t *name,
    size_t name_len,
    const uint8_t *const *object_types,
    const size_t *object_type_lens,
    size_t object_type_count,
    sg_document **out_document);

sg_status sg_document_new_entity_by_refs(
    const uint8_t *name,
    size_t name_len,
    const uint8_t *const *entity_refs,
    const size_t *entity_ref_lens,
    size_t entity_ref_count,
    sg_document **out_document);

sg_status sg_document_serialize_xml(
    const sg_document *document,
    sg_bytes *out_bytes);

/*
 * Warnings belong to the document and are replaced by the next serialization
 * or mutation. Message views are borrowed and must not be freed.
 */
size_t sg_document_warning_count(const sg_document *document);

const uint8_t *sg_document_warning_message(
    const sg_document *document,
    size_t index,
    size_t *len);

void sg_document_release(sg_document *document);
void sg_bytes_free(sg_bytes *bytes);

/*
 * The returned view is borrowed, UTF-8 encoded, and valid until the next
 * sg_* call on the same thread. The caller must not free it.
 */
const uint8_t *sg_last_error_message(size_t *len);

#ifdef __cplusplus
}
#endif

#endif
