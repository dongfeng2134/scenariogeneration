# Architecture decisions

## ADR-001: Three independent front doors

Status: accepted (2026-12-29)

Context: Python, Rust, and C/C++ callers are all supported consumers.

Decision: Python uses PyO3, Rust uses the native `sg-engine` API, and C/C++
uses a stable C ABI. Each front door calls `sg-engine` directly. Bindings do
not call one another.

Consequences: The Python wheel links the Rust core into its extension, while
the C SDK ships the C ABI library separately. Cross-binding dependencies are
forbidden.

## ADR-002: Capability-oriented stable C ABI

Status: accepted (2026-12-29)

Context: Mirroring all historical Python classes in the stable ABI would make
the Python object model permanent and create an unmanageable compatibility
surface.

Decision: Expose versioned, capability-oriented operations with opaque handles.
Rich C++ ergonomics belong in a header-only wrapper over the same C ABI.

Consequences: Python keeps responsibility for its historical class hierarchy.
C callers get stable document/operation functions rather than Rust layouts.

## ADR-003: Explicit document versions

Status: accepted (2026-12-29)

Context: The Python implementation stores OpenSCENARIO version state on
`VersionBase`, so changing one object can affect unrelated objects.

Decision: Store the standard version in each Rust document/model and pass it
explicitly to operations. Compatibility adapters may emulate legacy global
state without changing the core.

Consequences: New core operations have no process-global mutable version.

## ADR-004: Preserve legacy behavior until a change is approved

Status: superseded by ADR-005 (2026-12-29)

Context: The existing `FileHeader.parse` reads `revMinor`, ignores `revMajor`
and `date`, does not retain a generated `License` or `Properties` child, and
only recognizes a lower-case `license` child. Retaining that behavior is
lossy, but changing it during a compatibility port would hide a behavior
difference.

Decision: Preserve the current parser behavior in the initial Rust slice and
record the data loss as an open compatibility question. A correction requires
an explicit user decision and a separate behavior record.

Consequences: The core remains behaviorally comparable now. A future ADR can
add a corrected parsing profile without changing the three front doors.

## ADR-005: Correct FileHeader parsing behind an explicit profile

Status: accepted (2026-12-29)

Context: The user approved correcting the data-loss defect documented in
ADR-004 while retaining a way for callers to opt into historical behavior.

Decision: Add `CompatibilityProfile`. `Current`, the default, parses and
retains `revMajor`, `date`, `License`, and `Properties`. `LegacyPython016`
preserves the previous lossy behavior.

Consequences: The default Rust, C ABI, and Python behavior fixes the defect.
Compatibility tests exercise both profiles against recorded behavior.
