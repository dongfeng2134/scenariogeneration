use std::sync::atomic::{AtomicI32, Ordering};

use sg_engine::xosc::OpenScenarioVersion;

static VERSION_MAJOR: AtomicI32 = AtomicI32::new(1);
static VERSION_MINOR: AtomicI32 = AtomicI32::new(4);

pub(crate) fn current_version() -> OpenScenarioVersion {
    OpenScenarioVersion::new(
        VERSION_MAJOR.load(Ordering::Relaxed),
        VERSION_MINOR.load(Ordering::Relaxed),
    )
}

pub(crate) fn set_version(major: i32, minor: i32) {
    VERSION_MAJOR.store(major, Ordering::Relaxed);
    VERSION_MINOR.store(minor, Ordering::Relaxed);
}
