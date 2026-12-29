# Handoff

Checkpoints 1–3 are complete. Python, Rust, and C/C++ remain independent front
doors over one Rust engine:

```text
sg-python (PyO3) ----\
                         sg-engine
sg-ffi (C ABI) -------/
```

## Implemented

- `CompatibilityProfile` and corrected FileHeader parsing;
- structured errors, binding-relevant error details, and XML warnings;
- XOSC declaration primitives:
  - FileHeader/License/Properties;
  - ParameterType/Rule/ValueConstraint/ValueConstraintGroup;
  - Parameter/ParameterDeclarations;
  - Variable/VariableDeclarations;
- C ABI v1.2:
  - parse FileHeader, ParameterDeclarations, and VariableDeclarations;
  - create/mutate declaration documents, set standard version, serialize, and
    query warnings;
  - opaque handles with explicit releases;
- C++ RAII wrappers for the v1.2 C ABI;
- PyO3 compatibility classes, `ElementTree` conversion, exception/warning
  mapping, and binding-local `VersionBase` state.

## Verification

- `cargo test --workspace`: 29 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke tests: passed;
- Python differential checks against the original package: passed for
  parameters and variables;
- C/C++ smoke sources: passed Clang syntax checks;
- C ABI v1.2 dynamic library: passed parameter and variable runtime checks.

## Open issues

- C cannot yet author value-constraint groups through the stable ABI; those can
  be parsed and round-tripped.
- Python still lacks direct legacy mutation of many public attributes and
  class-level `VersionBase.version_*` attribute emulation.
- Maturin wheel packaging and cross-platform CI are not configured yet.
- Only the declaration layer and small XOSC fragments are migrated; no
  whole-application parity claim is possible.

## Next unit

Start the OpenSCENARIO entity graph with `Axle`, `Axles`, and `Entity`, then
expand to Vehicles/Pedestrians only after the shared entity invariants pass
their gate. Stop and report before adding the full Entities collection.
