# Testing and regression policy

The `Rust` branch has no Python runtime implementation to use as a fallback.
Every compatibility test loads the compiled PyO3 extension explicitly, and
every CLI test invokes the compiled `scenariogeneration` binary.

## Test layers

| Layer | Location | Scope |
| --- | --- | --- |
| Rust unit tests | `rust/crates/sg-engine/src/**/tests` | Domain rules, XML formatting, validation, version gates |
| Rust integration tests | `rust/crates/sg-engine/tests/` | OpenSCENARIO/OpenDRIVE model, readers, generator, validation |
| CLI functional tests | `rust/crates/sg-cli/tests/` | Commands, stdin/stdout, JSON, exit codes, archive/install behavior |
| Python compatibility tests | `rust/bindings/sg-python/tests/upstream/` | 1920 API/behavior/regression cases against the native extension |
| Python example fixtures | `rust/bindings/sg-python/tests/examples/` | Geometry, junction, roadmark, and scenario regression graphs |
| C ABI tests | `rust/bindings/sg-ffi/src/lib.rs` tests + `tests/header_smoke.*` | ABI status codes, handles, headers, linking |
| Release packaging tests | `rust/scripts/test_package_release.py` + CI `smoke_cli.py` | Archive layout, modes, checksums, packaged CLI behavior |

The Python compatibility suite is intentionally retained as a regression
oracle, but it lives under `rust/` and has no reference Python runtime. It is
not product source code. Ruff format-checks every Python file. Ruff lint and
ty check the maintained scripts and test entrypoints; the upstream
compatibility corpus is excluded from lint/type rules to preserve its original
test selection and side effects.

## Required gates

Run from the repository root:

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

Create the uv-managed Python environment and run the Python quality gates:

```powershell
uv sync --locked --group quality --group test --python 3.12
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
```

Python quality and compatibility dependencies are declared in
`pyproject.toml` dependency groups and locked in `uv.lock`.

Build and run the Python compatibility suite against the Rust extension:

```powershell
cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python `
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
```

`.github/workflows/ci.yml` runs Rust formatting and Clippy, Ruff formatting and
lint, ty, Rust tests, and the Python compatibility suite natively on Windows
x86_64, Linux x86_64, Linux ARM64, and macOS arm64 without uploading release
artifacts. `.github/workflows/release.yml` builds and smoke-tests the packaged
CLI and wheel only for a `v*` tag or a manual dispatch with
`publish_release=true`.

## UI scope

This repository exposes no graphical, web, or desktop UI. There is therefore
no UI test suite to run. The user-visible surface is the CLI, Python API,
C/C++ ABI, Rust API, and Agent Skill installer; these are covered by the
functional and compatibility layers above.

If a UI is added later, it must add component tests plus end-to-end tests for
every user workflow, error state, keyboard/focus path, and supported platform
before release; a “no UI” exception must not silently carry over.
