# Handoff

Checkpoints 1–4 are complete. Python, Rust, and C/C++ remain independent front
doors over one Rust engine:

```text
sg-python (PyO3) ----\
                         sg-engine
sg-ffi (C ABI) -------/
```

## Implemented

- engine-level compatibility profiles, structured errors, and warnings;
- XOSC declaration primitives and the shared entity foundation:
  - FileHeader/License/Properties;
  - ParameterType/Rule/ValueConstraint/ValueConstraintGroup;
  - Parameter/ParameterDeclarations;
  - Variable/VariableDeclarations;
  - NumericValue/Axle/Axles;
  - ObjectType/EntityRef/Entity;
- C ABI v1.3:
  - parse all fragments above;
  - create/mutate declaration, axles, and entity documents;
  - set standard version, serialize, and query warnings;
  - opaque handles and explicit releases;
- C++ RAII wrappers for the v1.3 C ABI;
- PyO3 classes, `ElementTree` conversion, warnings/exceptions, and
  binding-local `VersionBase` state.

## Verification

- `cargo test --workspace`: 41 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke test: passed;
- Python differential checks against the original package: passed for
  parameters, variables, axles, and entity selection;
- C/C++ smoke sources: passed Clang syntax checks;
- C ABI v1.3 dynamic library: passed axles/entity runtime checks.

## Open issues

- C cannot yet author value-constraint groups through the stable ABI.
- Python still lacks direct legacy mutation of many public attributes and
  class-level `VersionBase.version_*` attribute emulation.
- Maturin wheel packaging and cross-platform CI are not configured yet.
- Vehicle, Pedestrian, and MiscObject models are not implemented; the current
  entity work is only their shared foundation.

## Next unit

Implement `BoundingBox`, `Center`, and `Dimensions`, preserving Python float
formatting and required-field parsing. That will unblock Vehicle, Pedestrian,
and MiscObject while keeping each model in a separate checkpoint.
