# scenariogeneration

English | [简体中文](README_CN.md)

# 1. Overview

`scenariogeneration` is a pure-Rust OpenSCENARIO and OpenDRIVE engine for
creating, parsing, validating, formatting, and authoring traffic scenarios and
road networks. One shared Rust core provides native interfaces for Rust,
Python, C, and C++, plus a deterministic CLI and an installable Agent Skill.

The native engine does not require a Python runtime. The Python distribution is
a compiled PyO3 extension that preserves the established Python-facing API and
behavior.

Main capabilities:

- OpenSCENARIO 1.0, 1.1, 1.2, 1.3.1, and 1.4 models and XML codecs
- OpenDRIVE 1.8 and 1.9 roads, lanes, junctions, objects, signals, and profiles
- ScenarioGenerator compatibility
- Stable XML ordering, pretty-printing, parsing, and embedded XSD validation
- Version-aware warnings and errors
- Rust, Python, C, C++, CLI, and Agent interfaces
- Native release artifacts for Windows x86_64, Linux x86_64, Linux ARM64, and
  macOS arm64

# 2. Architecture

```text
Python callers ── PyO3 ─┐
Rust callers ─── native ├──> sg-engine ──> OpenSCENARIO / OpenDRIVE
C/C++ callers ── C ABI ─┤                    models, XML, XSD validation
CLI / agents ─── CLI ───┘                    ScenarioGenerator, formatting
```

The engine is organized into the following layers:

| Layer | Location | Responsibility |
| --- | --- | --- |
| Core engine | `rust/crates/sg-engine/` | Domain models, XML codecs, validation, formatting, ScenarioGenerator |
| Python binding | `rust/bindings/sg-python/` | PyO3 extension and behavioral compatibility suite |
| C ABI | `rust/bindings/sg-ffi/` | Stable C ABI v1.4 and header-only C++ RAII wrapper |
| CLI | `rust/crates/sg-cli/` | Validation, inspection, formatting, road authoring, Skill installation |
| Agent guidance | `skills/scenariogeneration/` | Agent Skill and CLI/library references |
| Release tooling | `rust/scripts/` | Platform archives, checksums, packaged-CLI smoke tests |

The released Python wheel contains only the compiled extension and distribution
metadata. It contains no Python implementation files and no external XSD files.

# 3. Getting Started

## 3.1 Directory structure

```text
.
├── .github/workflows/          CI verification and release workflows
├── rust/
│   ├── crates/
│   │   ├── sg-engine/          Shared pure-Rust engine and embedded XSD schemas
│   │   └── sg-cli/             CLI, integration tests, and functional tests
│   ├── bindings/
│   │   ├── sg-python/          PyO3 extension and compatibility regression suite
│   │   └── sg-ffi/             Stable C ABI v1.4 and public C/C++ headers
│   ├── scripts/                Release packaging and smoke-test helpers
│   └── *.md                    Architecture, testing, release, and audit docs
├── skills/scenariogeneration/  Agent Skill, references, and eval fixtures
├── pyproject.toml              Maturin metadata and Ruff/ty/uv configuration
├── uv.lock                     Locked Python quality and test dependencies
├── AGENTS.md                   Development guide for agents and contributors
├── README.md                   English documentation
└── README_CN.md                Chinese documentation
```

## 3.2 Environment preparation

General requirements:

- Git
- Current stable Rust toolchain
- Python 3.12 for tests, quality checks, and wheel builds
- uv
- C11/C++17 compiler when building or testing the C ABI headers

From the repository root, create the locked Python environment:

```powershell
uv sync --locked --group quality --group test --python 3.12
```

The `quality` group provides pytest, Ruff, and ty. The `test` group provides
pytest and the compatibility-suite dependencies. Both are declared in
`pyproject.toml` and locked in `uv.lock`.

## 3.3 Windows application development

### 3.3.1 CLI, C ABI, and Rust crate

Prepare the environment:

```powershell
rustc --version
cargo --version
uv --version
```

Format and check the Rust workspace:

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

Build the release CLI and C ABI library:

```powershell
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-ffi
```

Artifacts are written under `rust/target/dist`:

- `scenariogeneration.exe`
- `sg_ffi.dll` and `sg_ffi.dll.lib`

Build and verify the standalone Rust crate:

```powershell
cargo package --manifest-path rust/Cargo.toml -p sg-engine --locked
```

### 3.3.2 Python native extension

Build the development extension used by the compatibility suite:

```powershell
uv sync --locked --group quality --group test --python 3.12
cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

Run Python quality checks:

```powershell
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
```

Build the release wheel:

```powershell
uv run --isolated --no-project --python 3.12 `
  --with maturin==1.17.3 `
  maturin build --profile dist --locked --out dist
```

Expected wheel name:

```text
scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

## 3.4 Linux and macOS application development

### 3.4.1 CLI, C ABI, and Rust crate

Use the same Rust checks and builds as Windows:

```bash
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked

cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-ffi
cargo package --manifest-path rust/Cargo.toml -p sg-engine --locked
```

Outputs under `rust/target/dist`:

- Linux: `scenariogeneration`, `libsg_ffi.so`
- macOS: `scenariogeneration`, `libsg_ffi.dylib`

The supported release targets are Linux x86_64, Linux ARM64, and macOS arm64.
Use WSL for Linux x86_64 verification if a native Linux host is not available.

### 3.4.2 Python native extension

Run the same Python environment setup:

```bash
uv sync --locked --group quality --group test --python 3.12
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check

cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

Build the release wheel:

```bash
uv run --isolated --no-project --python 3.12 \
  --with maturin==1.17.3 \
  maturin build --profile dist --locked --out dist
```

Supported wheel tags:

- `manylinux_2_35_x86_64`
- `manylinux_2_35_aarch64`
- `macosx_11_0_arm64`

Linux wheels require glibc 2.35 or newer. macOS wheels require macOS 11 or
newer on Apple Silicon.

## 3.5 Installation and deployment

### Python wheel

Install the wheel matching the target platform:

```powershell
uv pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
# or
pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

Python 3.9 or newer is required.

### CLI archive

Download the archive for the current platform from the GitHub Release, extract
it, and add its `bin/` directory to `PATH`.

### C/C++ FFI archive

Each FFI archive contains:

```text
scenariogeneration-ffi-1.0.0-<platform>/
├── include/sg/sg.h
├── include/sg/sg.hpp
├── lib/
├── LICENSE
├── README.md
└── VERSION
```

### Rust crate

Use the published `sg-engine-1.0.0.crate`, or depend on the repository source:

```toml
[dependencies]
sg-engine = { path = "rust/crates/sg-engine" }
```

### Agent Skill

Install or update the Skill through the CLI:

```powershell
scenariogeneration skill install --agent codex
scenariogeneration skill install --agent claude
scenariogeneration skill install --agent all
scenariogeneration skill install --dest C:\path\to\scenariogeneration
scenariogeneration skill install --agent codex --force
```

Standalone `scenariogeneration-skill-1.0.0.zip` and `.tar.gz` archives are also
included in the release for environments without the CLI.

## 3.6 Usage

### CLI

```powershell
$scg = ".\rust\target\dist\scenariogeneration.exe"

& $scg xodr straight-road --name demo --id 1 --length 100 `
  --left-lanes 1 --right-lanes 1 --lane-width 3.0 `
  --output demo.xodr

& $scg validate demo.xodr --kind xodr --json
& $scg validate-many demo.xodr other.xosc --json
& $scg inspect demo.xodr --json
& $scg format demo.xodr --check
```

Exit codes:

- `0`: success
- `1`: schema/version-invalid input or formatting differs
- `2`: I/O, usage, XML parsing, or fatal engine error

Use `validate-many` for multi-file CI and agent workflows because it reuses one
process and compiled schema cache.

### Python

```python
from scenariogeneration import xodr

road = xodr.create_road(xodr.Line(100.0), 1, 1, 1)
network = xodr.OpenDrive("demo")
network.add_road(road)
network.adjust_roads_and_lanes()
network.write_xml("demo.xodr")
```

The `xosc` module exposes OpenSCENARIO models and readers. `write_xml()` keeps
pretty-printed, declaration-bearing XML as its default output.

### Rust

```rust
use std::path::Path;

use sg_engine::xodr::{OpenDrive, create_straight_road};

fn main() -> Result<(), sg_engine::Error> {
    let mut network = OpenDrive::new("demo", "1", "9", None::<String>);
    network.add_road(create_straight_road(1, 100.0, -1, 1, 3.0))?;
    network.adjust_roads_and_lanes()?;
    network.write_xml(Some(Path::new("demo.xodr")), true, "UTF-8")
}
```

### C ABI

Parse and serialize a document by including `sg/sg.h`, passing UTF-8 buffers
and lengths, and releasing returned bytes and handle objects with the matching
`sg_*_free` / `sg_*_release` functions.

## 3.7 Engineering records

The repository keeps its engineering decisions and verification records next to
the Rust workspace:

- [Architecture](rust/ARCHITECTURE.md)
- [Architecture decisions](rust/DECISIONS.md)
- [Migration map](rust/MAP.md)
- [Testing and regression policy](rust/TESTING.md)
- [Cross-platform verification](rust/CROSS_PLATFORM.md)
- [Handoff and acceptance checklist](rust/HANDOFF.md)
- [Release and installation](rust/RELEASE.md)

## 3.8 Troubleshooting and records

| Symptom | Cause | Resolution |
| --- | --- | --- |
| Release tag check reports a version mismatch | `vX.Y.Z` does not match `[workspace.package].version` | Update the single version in `rust/Cargo.toml`, refresh `rust/Cargo.lock`, and use the matching tag |
| Python cannot import the development extension | The PyO3 extension has not been built | Run `cargo build --manifest-path rust/Cargo.toml --locked -p sg-python` |
| Python compatibility tests cannot find dependencies | The uv environment is missing or stale | Run `uv sync --locked --group test --python 3.12` |
| Ruff and ty packages conflict | Packages were installed manually into the project environment | Remove `.venv` and rerun `uv sync --locked --group quality --python 3.12` |
| Linux wheel will not install | Host uses an older glibc or wrong CPU architecture | Use a matching `manylinux_2_35_*` artifact and the correct x86_64/aarch64 wheel |
| macOS wheel will not install | Intel Mac or macOS older than 11 | Use an arm64 macOS 11+ environment or build from source |
| XSD validation fails unexpectedly | Input is not valid for the selected standard or revision | Run `scenariogeneration validate <file> --kind xosc/xodr --json` and inspect the reported schema/version error |
| Build cache behaves unexpectedly after switching platforms | Mixed target artifacts | Run `cargo clean --manifest-path rust/Cargo.toml` and rebuild |

Historical issue analysis and verification details are recorded in
`rust/DECISIONS.md`, `rust/CROSS_PLATFORM.md`, and `rust/HANDOFF.md`.

# 4. Contributing

Before changing code, read [AGENTS.md](AGENTS.md). It defines the repository
invariants, required validation gates, Python dependency policy, compatibility
test rules, and cleanup requirements for automated development agents and human
contributors.

Core contribution rules:

- Keep `rust/Cargo.toml` as the single product version source.
- Do not reintroduce a Python runtime implementation or Python fallback.
- Preserve the 1918-case Python compatibility corpus as a behavioral oracle.
- Declare Python tools and test dependencies in `pyproject.toml` dependency
  groups and lock them with `uv.lock`.
- Run Rust, Python, release-script, and wheel validation before merging.
- Update the relevant documents when behavior, interfaces, packaging, or
  release rules change.

Normal pushes and pull requests run verification only. Release artifacts are
built only for a `v*` tag or a manual release workflow invocation with
`publish_release=true`.

# 5. License

This project is licensed under MPL-2.0. See [LICENSE](LICENSE).
