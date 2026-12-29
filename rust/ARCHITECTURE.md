# scenariogeneration Rust architecture

The Rust implementation is a library workspace. Python, Rust, and C/C++ are
independent callers of the same Rust engine:

```text
Rust caller   -> sg-engine (Rust API)
Python caller -> sg-python (PyO3) -> sg-engine
C/C++ caller  -> sg-ffi (stable C ABI) -> sg-engine
```

`sg-python` must not depend on `sg-ffi`. `sg-ffi` must not depend on Python.
Binding crates translate ownership, errors, callbacks, and language-native
representations. Domain rules, defaults that affect output, XML ordering, and
standard-version checks belong in `sg-engine`.

## Core boundaries

- The core document model is independent of XML DOM types and Python objects.
- Every document and operation carries its OpenSCENARIO or OpenDRIVE version.
- XML parsing and serialization are engine responsibilities.
- Structured errors stay structured until a binding maps them to a Rust error,
  a C status code, or a Python exception.
- Behavior differences between historical Python compatibility and corrected
  semantics are represented by `CompatibilityProfile` in the engine. Bindings
  pass the chosen profile instead of reimplementing parsing rules.
- Non-fatal engine warnings are returned with rendered XML or attributes.
  Python surfaces them through `warnings`, C exposes them on the document
  handle, and Rust callers receive them directly.
- The C ABI exposes versioned operations over opaque document handles. It does
  not mirror every historical Python class or expose Rust layout.
- PyO3 may expose historical Python class shapes and
  `xml.etree.ElementTree.Element`, but those representations stay at the
  boundary.

Internal crates will be introduced when a capability needs an independent
boundary. The initial workspace intentionally keeps the first vertical slice in
`sg-engine` instead of creating empty placeholder crates.
