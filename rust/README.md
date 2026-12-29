# Rust workspace

Build and test the pure Rust engine and C ABI:

```sh
cargo test -p sg-engine -p sg-ffi
cargo build -p sg-python
```

Run all non-Python checks:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

Run the language-boundary smoke checks after building the native artifacts:

```sh
cargo test -p sg-engine -p sg-ffi
cargo build -p sg-python
python bindings/sg-python/tests/smoke.py
clang -fsyntax-only -I bindings/sg-ffi/include bindings/sg-ffi/tests/header_smoke.c
clang++ -std=c++17 -fsyntax-only -I bindings/sg-ffi/include bindings/sg-ffi/tests/header_smoke.cpp
```

The Python extension is a native module. It is built as a `cdylib` and links
`sg-engine` directly; it does not load the C ABI.
