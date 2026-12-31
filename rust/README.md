# Rust workspace quickstart

`rust/` contains the self-contained pure-Rust implementation:

- `sg-engine`: OpenSCENARIO, OpenDRIVE, ScenarioGenerator, formatting, and
  embedded XSD validation.
- `sg-cli`: the `scenariogeneration` command for validation, inspection,
  formatting, and minimal OpenDRIVE authoring.
- `sg-ffi`: stable C ABI v1.4 and C++ RAII wrapper.
- `sg-python`: PyO3 module delivered as `scenariogeneration`.

All commands below run from the repository root.

## Rust checks

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace
```

Expected: formatting and Clippy succeed, and 202 workspace tests pass.

A default `cargo build --manifest-path rust/Cargo.toml` builds only
`sg-engine`, `sg-cli`, and `sg-ffi`; it does not invoke PyO3 or require a
Python installation. The Python extension is optional and built explicitly
with `-p sg-python` or maturin.

The Rust crate owns its XSD files under
`rust/crates/sg-engine/schemas/`. To verify that it is self-contained, build
the package without requiring a Python installation:

```powershell
cargo package --manifest-path rust/Cargo.toml -p sg-engine --allow-dirty --offline
```

Run the lightweight performance benchmark:

```powershell
cargo bench --manifest-path rust/Cargo.toml -p sg-engine --bench performance
```

It reports indexed OpenDRIVE network construction/adjustment/serialization and
in-process validation timings; it is a regression signal, not a cross-machine
benchmark comparison.

## CLI and Agent Skill

Build or install the CLI:

```powershell
cargo build --manifest-path rust/Cargo.toml -p sg-cli
cargo install --path rust/crates/sg-cli --locked
scenariogeneration skill install --agent codex
```

Typical file workflow:

```powershell
$scg = ".\rust\target\debug\scenariogeneration.exe"
& $scg inspect input.xodr --json
& $scg validate input.xodr --kind xodr --json
& $scg validate-many input.xodr other.xosc --json
& $scg format input.xodr --check
& $scg format input.xodr --in-place
& $scg validate input.xodr --kind xodr --json
& $scg skill install --agent codex
```

Generate and validate a minimal straight road:

```powershell
& $scg xodr straight-road --name demo --id 1 --length 100 `
  --left-lanes 1 --right-lanes 1 --lane-width 3.0 `
  --output demo.xodr
& $scg validate demo.xodr --kind xodr --json
```

Exit codes are `0` (success), `1` (schema-invalid or formatting differs), and
`2` (I/O, usage, XML parse, or fatal engine failure). `validate-many` emits a
JSON array when `--json` is used, adds `exit_code` to each item, and returns
the highest per-file code as the process exit code.

Use `validate-many` for CI and agent workflows. A single Windows CLI invocation
spends roughly 0.1 seconds in process creation before doing any work, so
starting `validate` once per file leaves little room for a single-run
speedup. One batched process amortizes startup and the embedded schema
compile: on Windows release builds, 20 x 316KB OpenDRIVE files went from
about 3.08s to 0.54s (`5.7x`), and 50 small XOSC files went from about 6.08s
to 0.18s (`34.6x`). Single `validate` keeps its existing exit/JSON contract
and fast streaming header path.

For agents, use the repository Skill at
`skills/scenariogeneration/SKILL.md`. It routes deterministic file operations
to the CLI and complex object-graph authoring to the library APIs. MCP is
deferred because these local workflows need no daemon or transport; see
ADR-010.

`scenariogeneration skill install` embeds the runtime Skill files in the CLI
and installs them into `$CODEX_HOME/skills/scenariogeneration` by default.
Use `--agent claude`, `--agent all`, `--dest <DIR>`, and `--force` to target
another agent or update an existing installation.

## Python native extension and wheel

Create the uv-managed Python environment and run the quality gates:

```powershell
uv venv .venv --python 3.12
uv pip install --python .venv --exact ruff==0.17.8 ty==1.5.0 pytest
uv pip install --python .venv -r requirements.txt
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
```

Ruff format-checks every Python file. Ruff lint and ty check the maintained
scripts and test entrypoints; the migrated upstream compatibility fixtures are
excluded from lint/type rules because they are preserved behavior oracles.

Build the extension for the Python compatibility suite:

```powershell
cargo build --manifest-path rust/Cargo.toml -p sg-python
uv run --no-sync python `
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
```

Build the wheel with maturin:

```powershell
uv run --isolated --no-project --python 3.12 --with maturin==1.17.3 `
  maturin build --profile dist --out dist
```

The resulting wheel contains only the compiled `scenariogeneration` extension
and distribution metadata, with no Python implementation files and no
external schema files.

Python `OpenDrive.write_xml()` and `Scenario.write_xml()` keep `prettyprint=True`
as their default. The OpenDRIVE writer emits a declaration plus four-space
indented elements directly; callers that explicitly pass `prettyprint=False`
get compact XML.

## Distribution and CI

`rust/Cargo.toml`'s `[workspace.package] version` is the single product
version source. `pyproject.toml` uses `dynamic = ["version"]`, so Maturin
stamps the same version onto Python wheels, CLI archives, C/C++ FFI archives,
and the `sg-engine` crate. The release workflow builds natively on Windows
x86_64, Linux x86_64, Linux ARM64, and macOS arm64, smoke-tests each packaged
CLI, and publishes all release files plus `SHA256SUMS`.

Push and pull-request checks live in `.github/workflows/ci.yml` and do not
package/upload release artifacts. Create a version tag such as `v1.0.0` to
trigger `.github/workflows/release.yml`; a manual dispatch builds only when
`publish_release=true`. Set the repository variable `PUBLISH_PYPI=true` and
configure PyPI Trusted Publishing for the `pypi` environment only when this
repository controls the `scenariogeneration` PyPI project; otherwise publish
wheels to an internal index or use the GitHub Release assets. Full artifact
layouts and installation instructions are in [RELEASE.md](RELEASE.md).

Local release packaging checks:

```powershell
uv run --no-sync python rust/scripts/test_package_release.py -v
```

## C and C++ ABI

Build the shared library:

```powershell
cargo build --manifest-path rust/Cargo.toml -p sg-ffi
```

Public headers:

- `rust/bindings/sg-ffi/include/sg/sg.h`
- `rust/bindings/sg-ffi/include/sg/sg.hpp`

Syntax checks:

```powershell
clang -std=c11 -Wall -Wextra -Werror -fsyntax-only `
  -I rust/bindings/sg-ffi/include rust/bindings/sg-ffi/tests/header_smoke.c
clang++ -std=c++17 -Wall -Wextra -Werror -fsyntax-only `
  -I rust/bindings/sg-ffi/include rust/bindings/sg-ffi/tests/header_smoke.cpp
```

ABI v1.4 is capability-oriented: it exposes stable handles and operations for
OpenSCENARIO fragments, OpenDRIVE authoring, schema validation, serialization,
warnings, and errors. It intentionally does not mirror every Python class.

## Documentation

- [Release and installation](RELEASE.md)
- [Testing and regression policy](TESTING.md)
- [Architecture](ARCHITECTURE.md)
- [Decisions and ADRs](DECISIONS.md)
- [Migration map](MAP.md)
- [Cross-platform verification matrix](CROSS_PLATFORM.md)
- [Final handoff and acceptance checklist](HANDOFF.md)
- [Glossary](GLOSSARY.md)
