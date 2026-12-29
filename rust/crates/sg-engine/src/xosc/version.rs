/// An explicit OpenSCENARIO document version.
///
/// The core does not use process-global version state. Bindings may emulate
/// the legacy Python global setter, but each Rust document owns its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OpenScenarioVersion {
    major: i32,
    minor: i32,
}

impl OpenScenarioVersion {
    pub const fn new(major: i32, minor: i32) -> Self {
        Self { major, minor }
    }

    pub const fn latest() -> Self {
        Self::new(1, 4)
    }

    pub const fn major(self) -> i32 {
        self.major
    }

    pub const fn minor(self) -> i32 {
        self.minor
    }

    pub(crate) const fn supports_at_least(self, major: i32, minor: i32) -> bool {
        self.major == major && self.minor >= minor
    }
}
