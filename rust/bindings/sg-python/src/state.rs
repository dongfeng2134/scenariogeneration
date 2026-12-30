use std::sync::atomic::{AtomicI32, Ordering};

use pyo3::Python;
use pyo3::types::PyAnyMethods;
use sg_engine::xosc::OpenScenarioVersion;

static VERSION_MAJOR: AtomicI32 = AtomicI32::new(1);
static VERSION_MINOR: AtomicI32 = AtomicI32::new(4);

pub(crate) fn current_version() -> OpenScenarioVersion {
    let (major, minor) = Python::attach(|py| {
        let class = py.get_type::<crate::xosc_parameters::PyVersionBase>();
        let major = class
            .getattr("version_major")
            .and_then(|value| value.extract::<i32>())
            .unwrap_or_else(|_| VERSION_MAJOR.load(Ordering::Relaxed));
        let minor = class
            .getattr("version_minor")
            .and_then(|value| value.extract::<i32>())
            .unwrap_or_else(|_| VERSION_MINOR.load(Ordering::Relaxed));
        VERSION_MAJOR.store(major, Ordering::Relaxed);
        VERSION_MINOR.store(minor, Ordering::Relaxed);
        (major, minor)
    });
    OpenScenarioVersion::new(major, minor)
}

pub(crate) fn set_version(major: i32, minor: i32) {
    VERSION_MAJOR.store(major, Ordering::Relaxed);
    VERSION_MINOR.store(minor, Ordering::Relaxed);
    Python::attach(|py| {
        let class = py.get_type::<crate::xosc_parameters::PyVersionBase>();
        let _ = class.setattr("version_major", major);
        let _ = class.setattr("version_minor", minor);
    });
}
