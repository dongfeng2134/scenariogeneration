# AGENTS.md

This file is the development guide for automated coding agents and human
contributors working on `scenariogeneration`.

## Project goal

Maintain a pure-Rust implementation of OpenSCENARIO and OpenDRIVE generation,
parsing, validation, formatting, and road-network authoring while preserving
the established Python-facing behavior and exposing first-class Rust, Python,
C, C++, CLI, and Agent interfaces.

## Non-negotiable invariants

1. `rust/Cargo.toml` is the single product version source.
   - `pyproject.toml` uses `dynamic = ["version"]`.
   - Bump the version in `rust/Cargo.toml`, refresh `rust/Cargo.lock`, and
     verify wheel/CLI metadata before tagging.
2. The Rust engine must not require Python at runtime.
   - Do not reintroduce the legacy Python implementation.
   - Do not add a Python fallback path for tests or production use.
3. Preserve observable behavior.
   - XML ordering, indentation, declarations, CDATA handling, version gates,
     warnings, exception types, and error text are part of the contract unless
     the task explicitly changes them.
4. Keep the Python compatibility corpus as a regression oracle.
   - Tests under `rust/bindings/sg-python/tests/upstream/` and `examples/` are
     migrated behavior fixtures.
   - Ruff format-checks every Python file, but those two directories are
     exempt from Ruff lint/ty. Do not rewrite duplicate tests, imports, or
     assertions merely to satisfy style rules.
5. Preserve the C ABI contract.
   - ABI v1.4 is capability-oriented and intentionally does not mirror every
     Python class.
   - Do not change exported symbol signatures or status semantics without a
     deliberate ABI version decision and matching C/C++ header updates.
6. Keep Python dependencies in uv.
   - Declare development and compatibility dependencies in `pyproject.toml`
     dependency groups and commit `uv.lock`.
   - Do not reintroduce `requirements.txt`, `pip install` as the repository
     workflow, or Black.
7. Keep the Python wheel pure native.
   - It must contain one top-level compiled extension and no `.py` files.
   - Do not remove `extension-layout = "top-level"` from `[tool.maturin]`.
8. Keep final distribution content intentional.
   - `dist/` is the only intentionally retained ignored directory after a
     release build.
   - Clean temporary compilers, virtual environments, caches, containers, and
     remote verification directories before handoff.

## Repository map

| Path | Purpose |
| --- | --- |
| `rust/crates/sg-engine/` | Shared domain engine and embedded XSD schemas |
| `rust/crates/sg-cli/` | CLI implementation, integration tests, functional tests |
| `rust/bindings/sg-python/` | PyO3 extension and Python compatibility suite |
| `rust/bindings/sg-ffi/` | Stable C ABI v1.4 and public C/C++ headers |
| `rust/scripts/` | Release archive, checksum, and CLI smoke helpers |
| `skills/scenariogeneration/` | Agent Skill, references, and eval fixtures |
| `.github/workflows/ci.yml` | Pull-request and branch verification |
| `.github/workflows/release.yml` | Tag/manual release build and publication |
| `rust/DECISIONS.md` | Architecture decisions and compatibility boundaries |
| `rust/TESTING.md` | Test layers and required gates |
| `rust/RELEASE.md` | Artifact layout and installation instructions |
| `rust/CROSS_PLATFORM.md` | Platform verification matrix |
| `rust/HANDOFF.md` | Release and acceptance checklist |
| `README.md` / `README_CN.md` | User-facing overview and quickstarts |

## Required workflow

1. Read this file, the user request, and the relevant documents before editing.
2. Check `git status --short --branch` and preserve unrelated user changes.
3. Make the smallest change that satisfies the request.
4. Add or update focused tests for behavior changes and edge cases.
5. Update all user-facing documentation affected by the change.
6. Run the validation gates below, including the packaging checks when
   `pyproject.toml`, Cargo manifests, bindings, or release scripts change.
7. Remove generated caches and build trees unless final `dist/` artifacts are
   intentionally part of the task.
8. Commit and push only when the user asks for repository delivery.

## Validation gates

### Rust

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

When packaging or public Rust APIs change:

```powershell
cargo package --manifest-path rust/Cargo.toml -p sg-engine --locked --offline
```

### Python tooling and compatibility

Create the locked environment:

```powershell
uv sync --locked --group quality --group test --python 3.12
```

Run quality gates:

```powershell
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
```

Build and test the native extension:

```powershell
cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python `
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

Expected compatibility result: `1918 passed` with 68 known warnings.

### Wheel and release artifacts

```powershell
uv run --isolated --no-project --python 3.12 `
  --with maturin==1.17.3 `
  maturin build --profile dist --locked --out dist
```

Inspect the wheel with Python `zipfile`:

- exactly one native extension such as `scenariogeneration.pyd` or
  `scenariogeneration.abi3.so`
- no `.py` files
- no `AUTHORS` file
- metadata version matching `rust/Cargo.toml`

### Workflow syntax

When changing `.github/workflows`:

```powershell
$env:GOTOOLCHAIN = "go1.26.12"
go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.12 `
  .github/workflows/ci.yml .github/workflows/release.yml
```

## CI and release boundaries

- Pushes to `Rust`/`main` and pull requests run verification only.
- Verification must not upload release artifacts.
- `v*` tags, or manual `workflow_dispatch` with `publish_release=true`, build
  release artifacts.
- `publish_release=false` must skip every build and release job.
- Release builds use `astral-sh/setup-uv`, `uv run`, `uvx`, and `maturin`.
- A release tag must match the Cargo workspace version exactly, for example
  `v1.0.0`.
- The release workflow produces Python wheels, CLI archives, C/C++ FFI
  archives, standalone Skill archives, `sg-engine` crate, and `SHA256SUMS`.

## Platform expectations

Release-capable platforms are:

- Windows x86_64
- Linux x86_64
- Linux ARM64
- macOS arm64

Validation expectations:

- Windows: native execution.
- Linux x86_64: native Linux or WSL Ubuntu.
- Linux ARM64: native ARM64 runner, Kiri/QEMU, or CI ARM64 runner.
- macOS arm64: native Apple Silicon or remote macOS host.

Update `rust/CROSS_PLATFORM.md`, `rust/HANDOFF.md`, and `rust/MAP.md` only with
results actually observed on the named platform.

## Dependency and formatting rules

- Python 3.9+ is supported by the wheel; Python 3.12 is the test and quality
  environment.
- Ruff line length is 79 and target syntax is Python 3.9.
- Compatibility fixture directories are intentionally ignored by Ruff lint and
  ty, but not by Ruff format.
- Keep `uv.lock` in sync with `pyproject.toml`.
- Rust code must remain `#![forbid(unsafe_code)]` in `sg-engine`.
- Match existing Rust naming, module layout, XML helpers, and error types.

## Agent Skill rules

- Keep `skills/scenariogeneration/SKILL.md` and `references/` aligned with the
  actual CLI command inventory.
- Update eval fixtures when command routing or output contracts change.
- Install the Skill through `scenariogeneration skill install`; do not
  reintroduce an MCP server unless a concrete remote/client requirement appears.

## Cleanup and safety

- Do not run `codegraph init -i`. `.codegraph/` is ignored and is not part of
  the repository.
- Do not delete or rewrite unrelated user changes.
- Avoid destructive git commands such as `git reset --hard` or
  `git checkout --`.
- Before recursive cleanup, verify the resolved target stays inside the
  workspace or a disposable temporary directory.
- At handoff, run:

```powershell
cargo clean --manifest-path rust/Cargo.toml
git clean -fdX -- .venv .ruff_cache .pytest_cache rust/scripts rust/bindings/sg-python/tests
```

Do not include `dist/` in that cleanup when final artifacts are required.
