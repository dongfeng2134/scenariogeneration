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
    SG_STATUS_INTERNAL = 6
} sg_status;

typedef struct sg_document sg_document;

typedef struct sg_bytes {
    uint8_t *data;
    size_t len;
} sg_bytes;

/* Packed version: major in the high 16 bits, minor in the low 16 bits. */
uint32_t sg_abi_version(void);

sg_status sg_document_parse_xml(
    const uint8_t *data,
    size_t len,
    sg_document **out_document);

sg_status sg_document_serialize_xml(
    const sg_document *document,
    sg_bytes *out_bytes);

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
