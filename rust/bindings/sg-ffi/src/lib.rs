//! Stable C ABI front door for `sg-engine`.
//!
//! All Rust-specific types remain behind opaque handles. The ABI version is
//! independent from the crate version and from OpenSCENARIO/OpenDRIVE versions.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::str;

use sg_engine::xodr::{
    ContactPoint, ElementType, LaneSide, Line, OpenDrive, create_road, std_roadmark_solid,
    validate_schema_xml as validate_xodr_schema,
};
use sg_engine::xosc::{
    Axle, Axles, Entity, EntityRef, NumericValue, ObjectType, OpenScenarioVersion, Parameter,
    ParameterDeclarations, ParameterType, Variable, VariableDeclarations, XoscFragment,
    parse_xml_fragment, validate_schema_xml as validate_xosc_schema,
};
use sg_engine::{CompatibilityProfile, Error, ErrorCode};

/// Packed ABI version: major in the high 16 bits, minor in the low 16 bits.
pub const SG_ABI_VERSION: u32 = (1 << 16) | 4;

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
    InvalidEnum = 7,
    Validation = 8,
    XmlStructure = 9,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SgCompatibilityProfile {
    Current = 0,
    LegacyPython016 = 1,
}

#[repr(C)]
pub struct SgBytes {
    pub data: *mut u8,
    pub len: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SgAxle {
    pub max_steering: f64,
    pub wheel_diameter: f64,
    pub track_width: f64,
    pub position_x: f64,
    pub position_z: f64,
}

/// Opaque document handle owned by the C caller until
/// [`sg_document_release`] is called.
pub struct SgDocument {
    inner: XoscFragment,
    version: OpenScenarioVersion,
    warnings: RefCell<Vec<Vec<u8>>>,
}

/// Opaque OpenDRIVE authoring handle.
pub struct SgOpenDrive {
    inner: OpenDrive,
    warnings: RefCell<Vec<Vec<u8>>>,
}

thread_local! {
    static LAST_ERROR: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn sg_abi_version() -> u32 {
    SG_ABI_VERSION
}

/// Validate an OpenSCENARIO XML document against the embedded XSD schemas.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `out_valid` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_xosc_validate_schema(
    data: *const u8,
    len: usize,
    out_valid: *mut i32,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_valid.is_null() || len == 0 {
            return invalid_argument("data, a non-zero length, and out_valid are required");
        }
        // SAFETY: The caller guarantees `data` is readable for `len` bytes.
        let xml = match unsafe { borrowed_utf8(data, len, "data") } {
            Ok(xml) => xml,
            Err(message) => return invalid_argument(message),
        };
        match validate_xosc_schema(xml) {
            Ok(valid) => {
                // SAFETY: `out_valid` was checked for null.
                unsafe {
                    out_valid.write(i32::from(valid));
                }
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Validate an OpenDRIVE XML document against the embedded XSD schemas.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `out_valid` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_xodr_validate_schema(
    data: *const u8,
    len: usize,
    out_valid: *mut i32,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_valid.is_null() || len == 0 {
            return invalid_argument("data, a non-zero length, and out_valid are required");
        }
        // SAFETY: The caller guarantees `data` is readable for `len` bytes.
        let xml = match unsafe { borrowed_utf8(data, len, "data") } {
            Ok(xml) => xml,
            Err(message) => return invalid_argument(message),
        };
        match validate_xodr_schema(xml) {
            Ok(valid) => {
                // SAFETY: `out_valid` was checked for null.
                unsafe {
                    out_valid.write(i32::from(valid));
                }
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Create an empty OpenDRIVE authoring handle.
///
/// # Safety
///
/// `name` must be readable for `name_len` bytes and `out_document` must be
/// writable for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_new(
    name: *const u8,
    name_len: usize,
    out_document: *mut *mut SgOpenDrive,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_document.is_null() {
            return invalid_argument("out_document is required");
        }
        // SAFETY: The caller guarantees `name` is readable for `name_len` bytes.
        let name = match unsafe { borrowed_utf8(name, name_len, "name") } {
            Ok(name) => name,
            Err(message) => return invalid_argument(message),
        };
        let document = Box::into_raw(Box::new(SgOpenDrive {
            inner: OpenDrive::new(name, "1", "9", None::<String>),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` was checked for null.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Add a straight road to an OpenDRIVE authoring handle.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_add_straight_road(
    document: *mut SgOpenDrive,
    road_id: i32,
    length: f64,
    left_lanes: i32,
    right_lanes: i32,
    lane_width: f64,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        if length <= 0.0 || lane_width <= 0.0 || left_lanes < 0 || right_lanes < 0 {
            return invalid_argument(
                "length and lane_width must be positive and lane counts non-negative",
            );
        }
        let road = match create_road(
            Line::new(length),
            road_id,
            LaneSide::Constant(left_lanes),
            LaneSide::Constant(right_lanes),
            -1,
            Some(std_roadmark_solid()),
            lane_width,
            None,
        ) {
            Ok(road) => road,
            Err(error) => return status_from_engine_error(&error),
        };
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &mut *document };
        match document.inner.add_road(road) {
            Ok(_) => {
                document.warnings.borrow_mut().clear();
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Link the successor end of one road to the predecessor end of another.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_link_roads(
    document: *mut SgOpenDrive,
    predecessor_road_id: i32,
    successor_road_id: i32,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        if predecessor_road_id == successor_road_id {
            return invalid_argument("linked roads must have different ids");
        }
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &mut *document };
        let Some(mut predecessor) = document.inner.road(predecessor_road_id).cloned() else {
            return invalid_argument(format!("road {predecessor_road_id} does not exist"));
        };
        let Some(mut successor) = document.inner.road(successor_road_id).cloned() else {
            return invalid_argument(format!("road {successor_road_id} does not exist"));
        };
        if let Err(error) = predecessor.add_successor(
            ElementType::Road,
            successor_road_id,
            Some(ContactPoint::Start),
            0,
        ) {
            return status_from_engine_error(&error);
        }
        if let Err(error) = successor.add_predecessor(
            ElementType::Road,
            predecessor_road_id,
            Some(ContactPoint::End),
            0,
        ) {
            return status_from_engine_error(&error);
        }
        let Some(predecessor_slot) = document.inner.road_mut(predecessor_road_id) else {
            return internal_error(format!(
                "road {predecessor_road_id} disappeared while linking"
            ));
        };
        *predecessor_slot = predecessor;
        let Some(successor_slot) = document.inner.road_mut(successor_road_id) else {
            return internal_error(format!(
                "road {successor_road_id} disappeared while linking"
            ));
        };
        *successor_slot = successor;
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Set an elevation polynomial on a road.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_set_road_elevation(
    document: *mut SgOpenDrive,
    road_id: i32,
    s: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &mut *document };
        let Some(road) = document.inner.road_mut(road_id) else {
            return invalid_argument(format!("road {road_id} does not exist"));
        };
        road.add_elevation(s, a, b, c, d);
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Set a superelevation polynomial on a road.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_set_road_superelevation(
    document: *mut SgOpenDrive,
    road_id: i32,
    s: f64,
    a: f64,
    b: f64,
    c: f64,
    d: f64,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &mut *document };
        let Some(road) = document.inner.road_mut(road_id) else {
            return invalid_argument(format!("road {road_id} does not exist"));
        };
        match road.add_superelevation(s, a, b, c, d) {
            Ok(_) => {
                document.warnings.borrow_mut().clear();
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

fn run_open_drive_adjustment(
    document: *mut SgOpenDrive,
    operation: impl FnOnce(&mut OpenDrive) -> Result<(), Error>,
) -> SgStatus {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &mut *document };
        document.warnings.borrow_mut().clear();
        match operation(&mut document.inner) {
            Ok(()) => {
                *document.warnings.borrow_mut() = document
                    .inner
                    .warnings()
                    .iter()
                    .map(|warning| warning.as_bytes().to_vec())
                    .collect();
                SgStatus::Ok
            }
            Err(error) => status_from_engine_error(&error),
        }
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Adjust the road plan views and lanes.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_adjust_roads_and_lanes(
    document: *mut SgOpenDrive,
) -> SgStatus {
    clear_last_error();
    run_open_drive_adjustment(document, OpenDrive::adjust_roads_and_lanes)
}

/// Adjust road longitudinal profiles.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_adjust_elevations(document: *mut SgOpenDrive) -> SgStatus {
    clear_last_error();
    run_open_drive_adjustment(document, OpenDrive::adjust_elevations)
}

/// Adjust roadmark continuations.
///
/// # Safety
///
/// `document` must be a live handle created by [`sg_open_drive_new`] and must
/// not be accessed concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_adjust_roadmarks(document: *mut SgOpenDrive) -> SgStatus {
    clear_last_error();
    run_open_drive_adjustment(document, OpenDrive::adjust_roadmarks)
}

/// Serialize an OpenDRIVE authoring handle to XML.
///
/// # Safety
///
/// `document` must be a live handle and `out_bytes` must be writable for one
/// [`SgBytes`] value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_serialize_xml(
    document: *const SgOpenDrive,
    out_bytes: *mut SgBytes,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() || out_bytes.is_null() {
            return invalid_argument("document and out_bytes are required");
        }
        // SAFETY: `document` is a live handle and not used concurrently.
        let document = unsafe { &*document };
        let element = match document.inner.to_element() {
            Ok(element) => element,
            Err(error) => return status_from_engine_error(&error),
        };
        let xml = match element.to_xml() {
            Ok(xml) => xml,
            Err(error) => return status_from_engine_error(&error),
        };
        // SAFETY: `out_bytes` was checked for null.
        unsafe {
            out_bytes.write(into_sg_bytes(xml.into_bytes()));
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Return the number of roads in a handle, or zero for a null handle.
///
/// # Safety
///
/// `document` must be null or a live handle created by
/// [`sg_open_drive_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_road_count(document: *const SgOpenDrive) -> usize {
    if document.is_null() {
        return 0;
    }
    // SAFETY: `document` was checked for null and is a live handle.
    unsafe { (*document).inner.roads().len() }
}

/// Return the number of warnings on a handle, or zero for a null handle.
///
/// # Safety
///
/// `document` must be null or a live handle created by
/// [`sg_open_drive_new`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_warning_count(document: *const SgOpenDrive) -> usize {
    if document.is_null() {
        return 0;
    }
    // SAFETY: `document` was checked for null and is a live handle.
    unsafe { (*document).warnings.borrow().len() }
}

/// Borrow one warning message from a handle.
///
/// # Safety
///
/// `document` must be null or a live handle, and `len` must be null or writable
/// for one `usize`. The returned view remains valid until the handle changes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_warning_message(
    document: *const SgOpenDrive,
    index: usize,
    len: *mut usize,
) -> *const u8 {
    if !len.is_null() {
        // SAFETY: The caller guarantees `len` is writable for one usize.
        unsafe {
            len.write(0);
        }
    }
    if document.is_null() {
        return b"".as_ptr();
    }
    // SAFETY: `document` is a live handle and not used concurrently.
    let warnings = unsafe { (*document).warnings.borrow() };
    let Some(message) = warnings.get(index) else {
        return b"".as_ptr();
    };
    if !len.is_null() {
        // SAFETY: The caller guarantees `len` is writable for one usize.
        unsafe {
            len.write(message.len());
        }
    }
    message.as_ptr()
}

/// Release an OpenDRIVE authoring handle.
///
/// # Safety
///
/// `document` must be null or a pointer returned by [`sg_open_drive_new`] that
/// has not already been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_open_drive_release(document: *mut SgOpenDrive) {
    if document.is_null() {
        return;
    }
    // SAFETY: The caller guarantees `document` came from Box::into_raw and was
    // not released before.
    unsafe {
        drop(Box::from_raw(document));
    }
}

/// Parse any supported XOSC model root with the current compatibility profile.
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
    // SAFETY: The caller contract is the same as this function's contract.
    unsafe { parse_document_with_profile(data, len, out_document, CompatibilityProfile::Current) }
}

/// Parse an XOSC element with an explicit compatibility profile.
///
/// # Safety
///
/// `data` must point to `len` readable bytes for this call, and `out_document`
/// must be valid writable storage for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_parse_xml_with_profile(
    data: *const u8,
    len: usize,
    profile: SgCompatibilityProfile,
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    let profile = match profile {
        SgCompatibilityProfile::Current => CompatibilityProfile::Current,
        SgCompatibilityProfile::LegacyPython016 => CompatibilityProfile::LegacyPython016,
    };
    // SAFETY: The caller contract is the same as this function's contract.
    unsafe { parse_document_with_profile(data, len, out_document, profile) }
}

/// Create an empty ParameterDeclarations document at OpenSCENARIO 1.4.
///
/// # Safety
///
/// `out_document` must be valid writable storage for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_new_parameter_declarations(
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_document.is_null() {
            return invalid_argument("out_document is required");
        }
        let document = Box::into_raw(Box::new(SgDocument {
            inner: XoscFragment::ParameterDeclarations(ParameterDeclarations::new()),
            version: OpenScenarioVersion::latest(),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` is non-null and is writable for one pointer.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Set the OpenSCENARIO version used by the document.
///
/// # Safety
///
/// `document` must be a live handle returned by this library and must not be
/// released concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_set_version(
    document: *mut SgDocument,
    major: i32,
    minor: i32,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: `document` is a live handle and is not released concurrently.
        let document = unsafe { &mut *document };
        let version = OpenScenarioVersion::new(major, minor);
        match &mut document.inner {
            XoscFragment::FileHeader(header) => header.set_version(version),
            _ => document.version = version,
        }
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Add a parameter declaration to a ParameterDeclarations document.
///
/// # Safety
///
/// `document` must be a live mutable handle. Each non-empty byte slice must
/// remain readable for the duration of this call and contain UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_add_parameter_declaration(
    document: *mut SgDocument,
    name: *const u8,
    name_len: usize,
    parameter_type: *const u8,
    parameter_type_len: usize,
    value: *const u8,
    value_len: usize,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: The caller guarantees each pointer is readable for its length
        // and each slice is valid UTF-8.
        let name = unsafe { borrowed_utf8(name, name_len, "name") };
        let name = match name {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        // SAFETY: Same caller contract as above.
        let parameter_type =
            unsafe { borrowed_utf8(parameter_type, parameter_type_len, "parameter_type") };
        let parameter_type = match parameter_type {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        // SAFETY: Same caller contract as above.
        let value = unsafe { borrowed_utf8(value, value_len, "value") };
        let value = match value {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        let parameter_type = match ParameterType::from_semantic_name(parameter_type) {
            Ok(value) => value,
            Err(error) => return status_from_engine_error(&error),
        };

        // SAFETY: `document` is a live handle and is not released concurrently.
        let document = unsafe { &mut *document };
        let declarations = match &mut document.inner {
            XoscFragment::ParameterDeclarations(declarations) => declarations,
            _ => {
                return invalid_argument("document is not a ParameterDeclarations document");
            }
        };
        declarations.add_parameter(Parameter::new(name, parameter_type, value));
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Create an empty VariableDeclarations document at OpenSCENARIO 1.4.
///
/// # Safety
///
/// `out_document` must be valid writable storage for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_new_variable_declarations(
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_document.is_null() {
            return invalid_argument("out_document is required");
        }
        let document = Box::into_raw(Box::new(SgDocument {
            inner: XoscFragment::VariableDeclarations(VariableDeclarations::new()),
            version: OpenScenarioVersion::latest(),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` is non-null and is writable for one pointer.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Add a variable declaration to a VariableDeclarations document.
///
/// # Safety
///
/// `document` must be a live mutable handle. Each non-empty byte slice must
/// remain readable for the duration of this call and contain UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_add_variable_declaration(
    document: *mut SgDocument,
    name: *const u8,
    name_len: usize,
    variable_type: *const u8,
    variable_type_len: usize,
    value: *const u8,
    value_len: usize,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() {
            return invalid_argument("document is required");
        }
        // SAFETY: The caller guarantees each pointer is readable for its length
        // and each slice is valid UTF-8.
        let name = unsafe { borrowed_utf8(name, name_len, "name") };
        let name = match name {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        // SAFETY: Same caller contract as above.
        let variable_type =
            unsafe { borrowed_utf8(variable_type, variable_type_len, "variable_type") };
        let variable_type = match variable_type {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        // SAFETY: Same caller contract as above.
        let value = unsafe { borrowed_utf8(value, value_len, "value") };
        let value = match value {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        let variable_type = match ParameterType::from_semantic_name(variable_type) {
            Ok(value) => value,
            Err(error) => return status_from_engine_error(&error),
        };

        // SAFETY: `document` is a live handle and is not released concurrently.
        let document = unsafe { &mut *document };
        let declarations = match &mut document.inner {
            XoscFragment::VariableDeclarations(declarations) => declarations,
            _ => {
                return invalid_argument("document is not a VariableDeclarations document");
            }
        };
        declarations.add_variable(Variable::new(name, variable_type, value));
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Create an Axles document from optional front-axle and mandatory rear-axle
/// data.
///
/// # Safety
///
/// `rear_axle` and `out_document` must be non-null and valid. `front_axle` may
/// be null; otherwise it must be valid for one `SgAxle`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_new_axles(
    front_axle: *const SgAxle,
    rear_axle: *const SgAxle,
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if rear_axle.is_null() || out_document.is_null() {
            return invalid_argument("rear_axle and out_document are required");
        }
        // SAFETY: `rear_axle` was checked for null and is valid for one value.
        let rear_axle = axle_from_sg(unsafe { *rear_axle });
        let front_axle = if front_axle.is_null() {
            None
        } else {
            // SAFETY: `front_axle` is non-null and valid for one value.
            Some(axle_from_sg(unsafe { *front_axle }))
        };
        let document = Box::into_raw(Box::new(SgDocument {
            inner: XoscFragment::Axles(Axles::new(front_axle, rear_axle)),
            version: OpenScenarioVersion::latest(),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` is non-null and writable for one pointer.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Add an additional axle to an Axles document.
///
/// # Safety
///
/// `document` must be a live mutable handle and `axle` must be valid for one
/// `SgAxle`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_add_additional_axle(
    document: *mut SgDocument,
    axle: *const SgAxle,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if document.is_null() || axle.is_null() {
            return invalid_argument("document and axle are required");
        }
        // SAFETY: `document` is a live handle and `axle` is valid for one value.
        let document = unsafe { &mut *document };
        // SAFETY: `axle` was checked for null and is valid for one value.
        let axle = axle_from_sg(unsafe { *axle });
        let axles = match &mut document.inner {
            XoscFragment::Axles(axles) => axles,
            _ => return invalid_argument("document is not an Axles document"),
        };
        axles.add_additional_axle(axle);
        document.warnings.borrow_mut().clear();
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Create an EntitySelection from object-type names.
///
/// # Safety
///
/// Every non-null pointer must remain readable and valid for its declared
/// length during this call. `out_document` must be writable for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_new_entity_by_types(
    name: *const u8,
    name_len: usize,
    object_types: *const *const u8,
    object_type_lens: *const usize,
    object_type_count: usize,
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_document.is_null()
            || (object_type_count > 0 && (object_types.is_null() || object_type_lens.is_null()))
        {
            return invalid_argument("out_document and object-type arrays are required");
        }
        // SAFETY: The caller guarantees the name pointer and length are valid.
        let name = match unsafe { borrowed_utf8(name, name_len, "name") } {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        let mut parsed_types = Vec::with_capacity(object_type_count);
        for index in 0..object_type_count {
            // SAFETY: The caller guarantees both arrays have `object_type_count`
            // entries and each referenced byte slice is readable.
            let (type_ptr, type_len) =
                unsafe { (*object_types.add(index), *object_type_lens.add(index)) };
            // SAFETY: The referenced slice follows the same caller contract.
            let value = match unsafe { borrowed_utf8(type_ptr, type_len, "object_type") } {
                Ok(value) => value,
                Err(message) => return invalid_argument(message),
            };
            match ObjectType::from_semantic_name(value) {
                Ok(value) => parsed_types.push(value),
                Err(error) => return status_from_engine_error(&error),
            }
        }
        let document = Box::into_raw(Box::new(SgDocument {
            inner: XoscFragment::Entity(Entity::from_object_types(name, parsed_types)),
            version: OpenScenarioVersion::latest(),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` is non-null and writable for one pointer.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Create an EntitySelection from one or more explicit entity references.
///
/// # Safety
///
/// Every non-null pointer must remain readable and valid for its declared
/// length during this call. `out_document` must be writable for one pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_new_entity_by_refs(
    name: *const u8,
    name_len: usize,
    entity_refs: *const *const u8,
    entity_ref_lens: *const usize,
    entity_ref_count: usize,
    out_document: *mut *mut SgDocument,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_document.is_null()
            || entity_refs.is_null()
            || entity_ref_lens.is_null()
            || entity_ref_count == 0
        {
            return invalid_argument("out_document and at least one entity reference are required");
        }
        // SAFETY: The caller guarantees the name pointer and length are valid.
        let name = match unsafe { borrowed_utf8(name, name_len, "name") } {
            Ok(value) => value,
            Err(message) => return invalid_argument(message),
        };
        let mut parsed_refs = Vec::with_capacity(entity_ref_count);
        for index in 0..entity_ref_count {
            // SAFETY: The caller guarantees both arrays have `entity_ref_count`
            // entries and each referenced byte slice is readable.
            let (ref_ptr, ref_len) =
                unsafe { (*entity_refs.add(index), *entity_ref_lens.add(index)) };
            // SAFETY: The referenced slice follows the same caller contract.
            let value = match unsafe { borrowed_utf8(ref_ptr, ref_len, "entity_ref") } {
                Ok(value) => value,
                Err(message) => return invalid_argument(message),
            };
            parsed_refs.push(EntityRef::new(value));
        }
        let document = Box::into_raw(Box::new(SgDocument {
            inner: XoscFragment::Entity(Entity::from_entity_refs(name, parsed_refs)),
            version: OpenScenarioVersion::latest(),
            warnings: RefCell::new(Vec::new()),
        }));
        // SAFETY: `out_document` is non-null and writable for one pointer.
        unsafe {
            out_document.write(document);
        }
        SgStatus::Ok
    }));
    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Serialize a document to XML.
///
/// An empty ParameterDeclarations document succeeds with an empty byte buffer.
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

        // SAFETY: `document` is a live handle; the C caller must not mutate or
        // release it concurrently with this call.
        let document = unsafe { &*document };
        let (xml, warnings) = match document.inner.to_xml_with_warnings(document.version) {
            Ok((xml, warnings)) => (
                xml,
                warnings
                    .iter()
                    .map(|warning| warning.message().as_bytes().to_vec())
                    .collect(),
            ),
            Err(error) => return status_from_engine_error(&error),
        };
        *document.warnings.borrow_mut() = warnings;
        let buffer = into_sg_bytes(xml.into_bytes());
        // SAFETY: `out_bytes` was checked for null and is writable for one
        // `SgBytes` value by the caller contract.
        unsafe {
            out_bytes.write(buffer);
        }
        SgStatus::Ok
    }));

    result.unwrap_or_else(|_| internal_error("Rust panic was contained at the C ABI boundary"))
}

/// Return the number of warnings produced by the last serialization.
///
/// # Safety
///
/// `document` must be null or a live handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_warning_count(document: *const SgDocument) -> usize {
    if document.is_null() {
        return 0;
    }
    // SAFETY: `document` was checked for null and is a live handle.
    let document = unsafe { &*document };
    document.warnings.borrow().len()
}

/// Return a borrowed warning message from the last serialization.
///
/// The returned pointer is valid until the next mutating or serializing call on
/// the document, or until the document is released.
///
/// # Safety
///
/// `document` must be a live handle. `len` must be null or writable for one
/// `usize`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sg_document_warning_message(
    document: *const SgDocument,
    index: usize,
    len: *mut usize,
) -> *const u8 {
    if !len.is_null() {
        // SAFETY: The caller guarantees `len` is writable for one usize.
        unsafe {
            len.write(0);
        }
    }
    if document.is_null() {
        return b"".as_ptr();
    }
    // SAFETY: `document` was checked for null and is a live handle.
    let document = unsafe { &*document };
    let warnings = document.warnings.borrow();
    let Some(message) = warnings.get(index) else {
        return b"".as_ptr();
    };
    if !len.is_null() {
        // SAFETY: The caller guarantees `len` is writable for one usize.
        unsafe {
            len.write(message.len());
        }
    }
    message.as_ptr()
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

unsafe fn parse_document_with_profile(
    data: *const u8,
    len: usize,
    out_document: *mut *mut SgDocument,
    profile: CompatibilityProfile,
) -> SgStatus {
    clear_last_error();
    let result = catch_unwind(AssertUnwindSafe(|| {
        if data.is_null() || out_document.is_null() || len == 0 {
            return invalid_argument("data, a non-zero length, and out_document are required");
        }

        // SAFETY: The caller guarantees `data` is readable for `len` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(data, len) };
        let xml = match str::from_utf8(bytes) {
            Ok(xml) => xml,
            Err(error) => {
                return invalid_argument(format!("XML input is not valid UTF-8: {error}"));
            }
        };

        match parse_xml_fragment(xml, profile) {
            Ok(fragment) => {
                let version = fragment.document_version();
                let document = Box::into_raw(Box::new(SgDocument {
                    inner: fragment,
                    version,
                    warnings: RefCell::new(Vec::new()),
                }));
                // SAFETY: `out_document` is non-null and writable for one pointer.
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

unsafe fn borrowed_utf8<'a>(
    data: *const u8,
    len: usize,
    field_name: &str,
) -> Result<&'a str, String> {
    if len == 0 {
        return Ok("");
    }
    if data.is_null() {
        return Err(format!(
            "{field_name} pointer is null while length is non-zero"
        ));
    }
    // SAFETY: The caller guarantees `data` is readable for `len` bytes for the
    // duration of the enclosing FFI call.
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    str::from_utf8(bytes).map_err(|error| format!("{field_name} is not valid UTF-8: {error}"))
}

fn axle_from_sg(value: SgAxle) -> Axle {
    Axle::new(
        NumericValue::number(value.max_steering),
        NumericValue::number(value.wheel_diameter),
        NumericValue::number(value.track_width),
        NumericValue::number(value.position_x),
        NumericValue::number(value.position_z),
    )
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
        ErrorCode::InvalidEnum => SgStatus::InvalidEnum,
        ErrorCode::Validation => SgStatus::Validation,
        ErrorCode::XmlStructure => SgStatus::XmlStructure,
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
    fn reports_v1_4_abi_version() {
        assert_eq!(sg_abi_version(), (1 << 16) | 4);
    }

    #[test]
    fn parses_and_serializes_file_header_through_the_document_handle() {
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
        assert_eq!(std::str::from_utf8(serialized).unwrap(), XML);

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn supports_the_legacy_parser_profile() {
        let mut document = std::ptr::null_mut();
        let status = unsafe {
            sg_document_parse_xml_with_profile(
                XML.as_ptr(),
                XML.len(),
                SgCompatibilityProfile::LegacyPython016,
                &mut document,
            )
        };
        assert_eq!(status, SgStatus::Ok);

        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        let serialized = std::str::from_utf8(serialized).unwrap();
        assert!(!serialized.contains("<License"));

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn creates_parameter_declarations_and_exposes_deprecation_warning() {
        let mut document = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_new_parameter_declarations(&mut document) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_set_version(document, 1, 2) },
            SgStatus::Ok
        );
        let name = b"legacy";
        let parameter_type = b"integer";
        let value = b"1";
        assert_eq!(
            unsafe {
                sg_document_add_parameter_declaration(
                    document,
                    name.as_ptr(),
                    name.len(),
                    parameter_type.as_ptr(),
                    parameter_type.len(),
                    value.as_ptr(),
                    value.len(),
                )
            },
            SgStatus::Ok
        );

        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        assert!(
            std::str::from_utf8(serialized)
                .unwrap()
                .contains("parameterType=\"integer\"")
        );
        assert_eq!(unsafe { sg_document_warning_count(document) }, 1);

        let mut warning_len = 0;
        let warning = unsafe { sg_document_warning_message(document, 0, &mut warning_len) };
        let warning = unsafe { std::slice::from_raw_parts(warning, warning_len) };
        assert_eq!(
            std::str::from_utf8(warning).unwrap(),
            concat!(
                "ParameterType.integer is not part of OpenSCENARIO V1.2, ",
                "was deprecated in V1.1 and replaced with: int"
            )
        );

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn creates_variable_declarations_and_exposes_deprecation_warning() {
        let mut document = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_new_variable_declarations(&mut document) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_set_version(document, 1, 2) },
            SgStatus::Ok
        );
        let name = b"v_bool";
        let variable_type = b"boolean";
        let value = b"True";
        assert_eq!(
            unsafe {
                sg_document_add_variable_declaration(
                    document,
                    name.as_ptr(),
                    name.len(),
                    variable_type.as_ptr(),
                    variable_type.len(),
                    value.as_ptr(),
                    value.len(),
                )
            },
            SgStatus::Ok
        );
        let legacy_name = b"v_legacy";
        let legacy_type = b"integer";
        let legacy_value = b"7";
        assert_eq!(
            unsafe {
                sg_document_add_variable_declaration(
                    document,
                    legacy_name.as_ptr(),
                    legacy_name.len(),
                    legacy_type.as_ptr(),
                    legacy_type.len(),
                    legacy_value.as_ptr(),
                    legacy_value.len(),
                )
            },
            SgStatus::Ok
        );

        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        let serialized = std::str::from_utf8(serialized).unwrap();
        assert!(serialized.contains("value=\"True\""));
        assert!(serialized.contains("variableType=\"integer\""));
        assert_eq!(unsafe { sg_document_warning_count(document) }, 1);

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn creates_and_serializes_axles() {
        let front = SgAxle {
            max_steering: 0.5,
            wheel_diameter: 0.65,
            track_width: 1.6,
            position_x: 2.8,
            position_z: 0.35,
        };
        let rear = SgAxle {
            max_steering: 0.0,
            wheel_diameter: 0.65,
            track_width: 1.6,
            position_x: 0.0,
            position_z: 0.35,
        };
        let mut document = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_new_axles(&front, &rear, &mut document) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_add_additional_axle(document, &rear) },
            SgStatus::Ok
        );
        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        let serialized = std::str::from_utf8(serialized).unwrap();
        assert!(serialized.contains("<FrontAxle maxSteering=\"0.5\""));
        assert!(serialized.contains("<RearAxle maxSteering=\"0.0\""));
        assert!(serialized.contains("<AdditionalAxle maxSteering=\"0.0\""));

        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }

        let mut no_front = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_new_axles(std::ptr::null(), &rear, &mut no_front) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_set_version(no_front, 1, 2) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_serialize_xml(no_front, &mut bytes) },
            SgStatus::VersionFeature
        );
        unsafe {
            sg_document_release(no_front);
        }
    }

    #[test]
    fn creates_entities_and_reports_missing_members() {
        let name = b"ego";
        let vehicle = b"vehicle";
        let external = b"external";
        let type_ptrs = [vehicle.as_ptr(), external.as_ptr()];
        let type_lens = [vehicle.len(), external.len()];
        let mut document = std::ptr::null_mut();
        assert_eq!(
            unsafe {
                sg_document_new_entity_by_types(
                    name.as_ptr(),
                    name.len(),
                    type_ptrs.as_ptr(),
                    type_lens.as_ptr(),
                    type_ptrs.len(),
                    &mut document,
                )
            },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_set_version(document, 1, 0) },
            SgStatus::Ok
        );
        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::VersionFeature
        );
        assert_eq!(
            unsafe { sg_document_set_version(document, 1, 1) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        assert!(
            std::str::from_utf8(serialized)
                .unwrap()
                .contains("objectType=\"external\"")
        );
        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }

        let missing = b"<EntitySelection name=\"ego\"/>";
        let mut invalid = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_parse_xml(missing.as_ptr(), missing.len(), &mut invalid) },
            SgStatus::XmlStructure
        );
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

    #[test]
    fn parses_and_serializes_complete_scenario_documents() {
        use sg_engine::xosc::{
            Catalog, Entities, FileHeader, Init, OpenScenarioVersion, ParameterDeclarations,
            RoadNetwork, Scenario, StoryBoard,
        };

        let version = OpenScenarioVersion::latest();
        let scenario = Scenario::new(
            FileHeader::new("Ada", "C ABI", version)
                .with_creation_date("2026-12-29T12:34:56.789000"),
            ParameterDeclarations::new(),
            Entities::new(),
            StoryBoard::new(Init::new(), None).expect("empty storyboard is valid"),
            RoadNetwork::default(),
            Catalog::new(),
            None,
            None,
        )
        .expect("scenario must construct");
        let xml = scenario.to_xml(version).expect("scenario must serialize");

        let mut document = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_document_parse_xml(xml.as_ptr(), xml.len(), &mut document) },
            SgStatus::Ok
        );
        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_document_serialize_xml(document, &mut bytes) },
            SgStatus::Ok
        );
        let serialized = unsafe { std::slice::from_raw_parts(bytes.data, bytes.len) };
        assert_eq!(std::str::from_utf8(serialized).unwrap(), xml);
        unsafe {
            sg_bytes_free(&mut bytes);
            sg_document_release(document);
        }
    }

    #[test]
    fn generates_adjusts_and_validates_opendrive_documents() {
        let name = b"smoke";
        let mut open_drive = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_open_drive_new(name.as_ptr(), name.len(), &mut open_drive) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_add_straight_road(open_drive, 1, 100.0, 1, 1, 3.0) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_add_straight_road(open_drive, 2, 50.0, 1, 1, 3.0) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_link_roads(open_drive, 1, 2) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_adjust_roads_and_lanes(open_drive) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe {
                sg_open_drive_set_road_superelevation(open_drive, 1, 0.0, 0.02, 0.0, 0.0, 0.0)
            },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_adjust_elevations(open_drive) },
            SgStatus::Ok
        );
        assert_eq!(unsafe { sg_open_drive_road_count(open_drive) }, 2);
        assert_eq!(unsafe { sg_open_drive_warning_count(open_drive) }, 0);
        let mut warning_len = 99;
        let warning = unsafe { sg_open_drive_warning_message(open_drive, 0, &mut warning_len) };
        assert!(!warning.is_null());
        assert_eq!(warning_len, 0);
        let mut bytes = SgBytes {
            data: std::ptr::null_mut(),
            len: 0,
        };
        assert_eq!(
            unsafe { sg_open_drive_serialize_xml(open_drive, &mut bytes) },
            SgStatus::Ok
        );
        let mut valid = 0;
        assert_eq!(
            unsafe { sg_xodr_validate_schema(bytes.data, bytes.len, &mut valid) },
            SgStatus::Ok
        );
        assert_eq!(valid, 1);
        unsafe {
            sg_bytes_free(&mut bytes);
            sg_open_drive_release(open_drive);
        }
    }

    #[test]
    fn validates_xosc_documents_against_the_embedded_schema() {
        use sg_engine::xosc::{
            Catalog, Entities, FileHeader, Init, OpenScenarioVersion, ParameterDeclarations,
            RoadNetwork, Scenario, StoryBoard,
        };

        let version = OpenScenarioVersion::latest();
        let scenario = Scenario::new(
            FileHeader::new("Ada", "schema", version)
                .with_creation_date("2026-12-29T12:34:56.789000"),
            ParameterDeclarations::new(),
            Entities::new(),
            StoryBoard::new(Init::new(), None).expect("empty storyboard is valid"),
            RoadNetwork::default(),
            Catalog::new(),
            None,
            None,
        )
        .expect("scenario must construct");
        let xml = scenario.to_xml(version).expect("scenario must serialize");
        let mut valid = 0;
        assert_eq!(
            unsafe { sg_xosc_validate_schema(xml.as_ptr(), xml.len(), &mut valid) },
            SgStatus::Ok
        );
        assert_eq!(valid, 1);

        let invalid = b"<OpenSCENARIO><FileHeader/></OpenSCENARIO>";
        assert_eq!(
            unsafe { sg_xosc_validate_schema(invalid.as_ptr(), invalid.len(), &mut valid) },
            SgStatus::Ok
        );
        assert_eq!(valid, 0);
    }

    #[test]
    fn reports_invalid_opendrive_and_unknown_road_inputs_without_panicking() {
        let invalid = br#"<OpenDRIVE><header revMajor="1" revMinor="9"/><bogus/></OpenDRIVE>"#;
        let mut valid = -1;
        assert_eq!(
            unsafe { sg_xodr_validate_schema(invalid.as_ptr(), invalid.len(), &mut valid) },
            SgStatus::Ok
        );
        assert_eq!(valid, 0);

        let name = b"errors";
        let mut open_drive = std::ptr::null_mut();
        assert_eq!(
            unsafe { sg_open_drive_new(name.as_ptr(), name.len(), &mut open_drive) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_add_straight_road(open_drive, 1, 100.0, 1, 1, 3.0) },
            SgStatus::Ok
        );
        assert_eq!(
            unsafe { sg_open_drive_link_roads(open_drive, 1, 99) },
            SgStatus::InvalidArgument
        );
        let mut len = 0;
        let message = unsafe { sg_last_error_message(&mut len) };
        let message = unsafe { std::slice::from_raw_parts(message, len) };
        assert_eq!(
            std::str::from_utf8(message).unwrap(),
            "road 99 does not exist"
        );
        assert_eq!(unsafe { sg_open_drive_road_count(open_drive) }, 1);
        unsafe { sg_open_drive_release(open_drive) };
    }
}
