# Handoff

Checkpoint 1 is complete. The workspace now proves the intended dependency
direction:

```text
sg-python (PyO3) ----\
                         sg-engine
sg-ffi (C ABI) -------/
```

`sg-python` and `sg-ffi` do not depend on each other, and `sg-engine` has no
Python or C ABI dependency.

## Implemented

- `sg-engine`: typed OpenSCENARIO version, FileHeader, License, Properties, and
  strict structured errors;
- `sg-ffi`: packed ABI version, opaque document handle, XML parse/serialize,
  error status plus thread-local message, and explicit release functions;
- C header and header-only C++ RAII wrapper;
- `sg-python`: native FileHeader, License, and Properties classes with
  `ElementTree` conversion and `OpenSCENARIOVersionError`.

## Verification

- `cargo test --workspace`: 11 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke test: passed against the loaded native module;
- C and C++ smoke sources: passed Clang syntax checks;
- C ABI dynamic library: passed a runtime parse/serialize/free check.

## Open issues

- `FileHeader.parse` intentionally preserves the legacy data-loss behavior
  described in `DECISIONS.md` ADR-004.
- Rust and C APIs currently cover parse/serialize plus explicit construction in
  Rust; generic C document mutation is not implemented yet.
- Python compatibility still lacks legacy mutable attributes, global
  `VersionBase` emulation, and the package/module layout needed for a drop-in
  import.
- Maturin wheel packaging and cross-platform CI are not configured yet.

## Next unit

Implement `ParameterDeclarations` in `sg-engine`, expose it through both
bindings, and record its Python behavior before moving into the Scenario graph.
Do not start the next wave without a checkpoint decision.
