#![forbid(unsafe_code)]

//! Pure Rust domain engine shared by the native, Python, and C ABI front doors.

pub mod compatibility;
pub mod error;
pub mod xodr;
pub mod xosc;

pub use compatibility::CompatibilityProfile;
pub use error::{Error, ErrorCode, ErrorDetail};
