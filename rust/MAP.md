# Rust migration map

Goal: replace the Python implementation with a pure Rust core while preserving
supported behavior and exposing first-class Rust, Python, and C/C++ APIs.

## Checkpoint 1: binding architecture and XOSC FileHeader slice

- State: done by `/root` on 2026-12-29 17:58 +08:00
- Scope:
  - create the Rust workspace and binding dependency boundaries;
  - implement OpenSCENARIO `FileHeader`, `License`, `Properties`, and
    `Property` in `sg-engine`;
  - expose the slice through the Rust API, PyO3, stable C ABI, and C++ wrapper;
  - verify all paths against the Python implementation's recorded XML behavior.
- Paths:
  - `rust/Cargo.toml`
  - `rust/crates/sg-engine/`
  - `rust/bindings/sg-ffi/`
  - `rust/bindings/sg-python/`
- Exit criteria:
  - met: `cargo fmt --check` and Clippy with warnings denied pass;
  - met: 7 `sg-engine` tests and 4 `sg-ffi` tests pass;
  - met: C and C++ headers pass Clang syntax checks;
  - met: the dynamic C ABI loads and round-trips a FileHeader;
  - met: the built PyO3 extension passes the recorded `ElementTree` cases.

## Later waves

1. XOSC model/codec/validation, constructed from the public behavior contract.
2. XODR model, geometry, topology, road linking, junctions, elevations, and
   roadmarks.
3. ScenarioGenerator and file-generation workflows.
4. Python drop-in compatibility and full cross-surface conformance.

Compatibility question resolved in ADR-005: `FileHeader.parse` now retains
generated `License`/`Properties`, `date`, and `revMajor` by default. Historical
data loss remains available through `CompatibilityProfile::LegacyPython016`.

The next unit should be `ParameterDeclarations`, because it builds on
`Properties` and will establish the collection/mutation pattern needed by the
rest of XOSC without pulling in the entire Scenario graph yet.

## Checkpoint 2: compatibility profile and ParameterDeclarations

- State: done by `/root` on 2026-12-29 18:50 +08:00
- Scope:
  - correct FileHeader parsing by default and retain legacy behavior behind
    `CompatibilityProfile::LegacyPython016`;
  - implement `ParameterType`, `Rule`, `ValueConstraint`,
    `ValueConstraintGroup`, `Parameter`, and `ParameterDeclarations`;
  - expose structured warnings and errors through Rust, C ABI, and PyO3;
  - emulate Python `VersionBase` state only in the Python adapter.
- Verification:
  - 9 engine unit tests, 7 engine integration tests, and 6 C ABI tests pass;
  - Python smoke tests pass for XML, warnings, exceptions, and compatibility
    profiles;
  - differential checks against the original Python package pass for parameter
    types, warnings, constraints, and declarations;
  - C/C++ headers pass syntax checks and the v1.1 dynamic C ABI passes a
    runtime smoke test.

The next unit should be `VariableDeclarations`, which reuses the collection,
enum, version, warning, and parse/serialize patterns established here.
