#![forbid(unsafe_code)]

//! Pure Rust domain engine shared by the native, Python, and C ABI front doors.

pub mod compatibility;
pub mod error;
pub mod format;
pub mod scenario_generator;
mod validation;
pub mod xodr;
pub mod xosc;

pub use compatibility::CompatibilityProfile;
pub use error::{Error, ErrorCode, ErrorDetail};
pub use validation::{XmlHeader, inspect_xml_header, validate_xml_header};
