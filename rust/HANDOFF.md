# Handoff

Checkpoints 1 and 2 are complete. The three front doors continue to call one
Rust engine directly:

```text
sg-python (PyO3) ----\
                         sg-engine
sg-ffi (C ABI) -------/
```

## Implemented

- Engine-provided `CompatibilityProfile`, with corrected FileHeader parsing by
  default and exact legacy behavior available explicitly;
- structured errors with binding-relevant details and structured warnings
  returned alongside XML/attributes;
- `ParameterType`, `Rule`, `ValueConstraint`, `ValueConstraintGroup`,
  `Parameter`, and `ParameterDeclarations`;
- C ABI v1.1:
  - parse FileHeader/ParameterDeclarations with a selected profile;
  - create ParameterDeclarations, set the standard version, add parameters,
    serialize, and query serialization warnings;
  - opaque handles with explicit byte/handle release;
- C++ RAII wrappers for the v1.1 C ABI;
- PyO3 compatibility classes for the new XOSC types, `ElementTree` conversion,
  warning emission, exception mapping, and binding-local `VersionBase` state.

## Verification

- `cargo test --workspace`: 22 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke test: passed against the loaded native module;
- Python differential checks against the original package: passed;
- C and C++ smoke sources: passed Clang syntax checks;
- C ABI v1.1 dynamic library: passed a parameter and warning runtime check.

## Open issues

- C can author parameters and constraints can be parsed/round-tripped, but a
  stable generic node-mutation API for authoring constraints is not implemented.
- Python still lacks direct legacy mutation of every public attribute and
  class-level `VersionBase.version_*` attribute emulation.
- Maturin wheel packaging and cross-platform CI are not configured yet.
- The Rust core now contains only a small fraction of the full XOSC/XODR model;
  no whole-application parity claim is possible yet.

## Next unit

Implement `VariableDeclarations` and `Variable`, reusing the declaration,
versioned-enum, warning, and parser patterns. Stop after its gate and report
before moving to the Scenario graph.
