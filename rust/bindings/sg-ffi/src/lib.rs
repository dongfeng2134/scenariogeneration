//! Stable C ABI front door for `sg-engine`.
//!
//! All Rust-specific types remain behind opaque handles. The ABI version is
//! independent from the crate version and from OpenSCENARIO/OpenDRIVE versions.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::str;

use sg_engine::xosc::FileHeader;
use sg_engine::{Error, ErrorCode};

/// Packed ABI version: major in the high 16 bits, minor in the low 16 bits.
pub const SG_ABI_VERSION: u32 = 1 << 16;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SgStatus {
    Ok = 0,
    InvalidArgument = 1,
    Xml = 2,
    MissingAttribute = 3,
    InvalidAttribute = 4,
    VersionFeature = 5,
    Internal = 6,
}

#[repr(C)]
pub struct SgBytes {
    pub data: *mut u8,
    pub len: usize,
}

/// Opaque document handle owned by the C caller until
/// [`sg_document_release`] is called.
pub struct SgDocument {
    inner: FileHeader,
}

thread_local! {
    static LAST_ERROR: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn sg_abi_version() -> u32 {
    SG_ABI_VERSION
}

/// Parse an OpenSCENARIO FileHeader document.
///
/// # Safety
///
/// `data` must point to `len` readable bytes for this call, and `out_document`
/// must be valid writable storage for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_parse_xml(
    data: *const u8,
    len: usize,
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if data.is_null() || out_document.is_null() || len == 0 {
            return invalid_argument("data, a non-zero length, and out_document are required");
        }

        // SAFETY: The caller guarantees that `data` is readable for `len` bytes
        // for the duration of this call.
        let bytes = unsafe { std::slice::from_raw_parts(data, len) };
        let xml = match str::from_utf8(bytes) {
            Ok(xml) => xml,
            Err(error) => {
                return invalid_argument(format!("XML input is not valid UTF-8: {error}"));
            }
        };

        match FileHeader::parse_xml(xml) {
            Ok(header) => {
                let document = Box::into_raw(Box::new(SgDocument { inner: header }));
                // SAFETY: `out_document` was checked for null above and the
                // caller guarantees it is writable for one pointer.
                unsafe {
                    out_document.write(document);
                }
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));

    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Serialize a document to XML.
///
/// # Safety
///
/// `document` must be a live handle returned by this library, and `out_bytes`
/// must be valid writable storage for one [`SgBytes`] value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_serialize_xml(
    document: *const SgDocument,
    out_bytes: *mut SgBytes,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() || out_bytes.is_null() {
            return invalid_argument("document and out_bytes are required");
        }

        // SAFETY: `document` is a live handle created by this library; the C
        // caller must not release it concurrently with this call.
        let document = unsafe { &*document };
        match document.inner.to_xml() {
            Ok(xml) => {
                let buffer = into_sg_bytes(xml.into_bytes());
                // SAFETY: `out_bytes` was checked for null and is writable for
                // one `SgBytes` value by the caller contract.
                unsafe {
                    out_bytes.write(buffer);
                }
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));

    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Release a document handle.
///
/// # Safety
///
/// `document` must be null or a live handle returned by this library that has
/// not already been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_release(document: *mut SgDocument) {
    if document.is_null() {
        return;
    }
    // SAFETY: The caller guarantees that `document` came from Box::into_raw in
    // this library and has not already been released.
    unsafe {
        drop(Box::from_raw(document));
    }
}

/// Release bytes returned by this library.
///
/// # Safety
///
/// `bytes` must be valid writable storage containing either a null data
/// pointer or a buffer returned by this library that has not already been
/// released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_bytes_free(bytes: *mut SgBytes) {
    if bytes.is_null() {
        return;
    }

    // SAFETY: The caller guarantees `bytes` is writable storage and the data
    // pointer came from `Box<[u8]>` produced by this library.
    unsafe {
        let bytes = &mut *bytes;
        if !bytes.data.is_null() {
            let slice = std::ptr::slice_from_raw_parts_mut(bytes.data, bytes.len);
            drop(Box::from_raw(slice));
        }
        bytes.data = std::ptr::null_mut();
        bytes.len = 0;
    }
}

/// Copy the current thread's last error into a borrowed view.
///
/// The returned pointer is valid until the next `sg_*` call on the same thread
/// or until the caller copies the bytes. It is never owned by the caller.
///
/// # Safety
///
/// `len` must be null or valid writable storage for one `size_t`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_last_error_message(len: *mut usize) -> *const u8 {
    LAST_ERROR.with(|last_error| {
        let last_error = last_error.borrow();
        if !len.is_null() {
            // SAFETY: The caller contract says `len` is writable for one usize.
            unsafe {
                len.write(last_error.len());
            }
        }
        if last_error.is_empty() {
            b"".as_ptr()
        } else {
            last_error.as_ptr()
        }
    })
}

fn into_sg_bytes(bytes: Vec<u8>) -> SgBytes {
    if bytes.is_empty() {
        return SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
    }
    let mut bytes = bytes.into_boxed_slice();
    let len = bytes.len();
    let data = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    SgBytes { data, len }
}

fn status_from_engine_error(error: &Error) -> SgStatus {
    set_last_error(error.message());
    match error.code() {
        ErrorCode::Xml => SgStatus::Xml,
        ErrorCode::MissingAttribute => SgStatus::MissingAttribute,
        ErrorCode::InvalidAttribute => SgStatus::InvalidAttribute,
        ErrorCode::VersionFeature => SgStatus::VersionFeature,
    }
}

fn invalid_argument(message: impl Into<String>) -> SgStatus {
    set_last_error(message);
    SgStatus::InvalidArgument
}

fn internal_error(message: impl Into<String>) -> SgStatus {
    set_last_error(message);
    SgStatus::Internal
}

fn clear_last_error() {
    LAST_ERROR.with(|last_error| last_error.borrow_mut().clear());
}

fn set_last_error(message: impl Into<String>) {
    LAST_ERROR.with(|last_error| {
        let mut last_error = last_error.borrow_mut();
        last_error.clear();
        last_error.extend_from_slice(message.into().as_bytes());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = concat!(
        "<FileHeader description=\"License\" author=\"Ada\" revMajor=\"1\" ",
        "revMinor=\"1\" date=\"2026-12-29T12:34:56.789000\">",
        "<License name=\"MPL-2.0\" spdxId=\"MPL-2.0\"/></FileHeader>"
    );

    #[test]
    fn reports_v1_abi_version() {
        assert_eq!(sg_abi_version(), (1 << 16));
    }

    #[test]
    fn parses_and_serializes_through_the_document_handle() {
        let mut document = std::ptr::null_mut();
        let status = unsafe { sg_document_parse_xml(XML.as_ptr(), XML.len(), &mut document) };
        assert_eq!(status, SgStatus::Ok);
        assert!(!document.is_null());

        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        let status = unsafe { sg_document_serialize_xml(document, &mut bytes) };
        assert_eq!(status, SgStatus::Ok);
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        let serialized = std::str::from_utf8(serialized).unwrap();
        assert!(serialized.starts_with(concat!(
            "<FileHeader description=\"License\" author=\"Ada\" revMajor=\"1\" ",
            "revMinor=\"1\" date=\""
        )));
        assert!(serialized.ends_with("\"></FileHeader>"));

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn exposes_engine_errors_as_status_and_last_error() {
        let invalid = b"<FileHeader author=\"Ada\" revMinor=\"4\"/>";
        let mut document = std::ptr::null_mut();
        let status =
            unsafe { sg_document_parse_xml(invalid.as_ptr(), invalid.len(), &mut document) };
        assert_eq!(status, SgStatus::MissingAttribute);
        assert!(document.is_null());

        let mut len = 0;
        let message = unsafe { sg_last_error_message(&mut len) };
        let message = unsafe { std::slice::from_raw_parts(message, len) };
        assert_eq!(
            std::str::from_utf8(message).unwrap(),
            "required XML attribute `description` is missing"
        );
    }

    #[test]
    fn rejects_null_arguments_without_panicking() {
        let status = unsafe { sg_document_parse_xml(std::ptr::null(), 0, std::ptr::null_mut()) };
        assert_eq!(status, SgStatus::InvalidArgument);
    }
}
