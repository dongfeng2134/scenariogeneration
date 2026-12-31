/// Selects behavior where the historical Python implementation and the
/// corrected engine semantics differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompatibilityProfile {
    /// Preserve and round-trip valid OpenSCENARIO data.
    #[default]
    Current,
    /// Match the historical `scenariogeneration` 0.16 Python behavior,
    /// including known data-loss defects.
    LegacyPython016,
}
