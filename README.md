# scenariogeneration

English | [简体中文](README_CN.md)

`scenariogeneration` is a pure-Rust engine for creating, parsing, validating,
and formatting OpenSCENARIO and OpenDRIVE content. One shared Rust core powers
Rust, Python, C/C++, CLI, and agent-facing interfaces. No Python runtime is
required to build or run the native engine.

## Capabilities

- OpenSCENARIO 1.0, 1.1, 1.2, 1.3.1, and 1.4 models and XML codecs
- OpenDRIVE 1.8 and 1.9 roads, lanes, junctions, objects, signals, and profiles
- ScenarioGenerator compatibility
- Ordered XML serialization, stable pretty-printing, parsing, and embedded XSD
  validation
- Version-aware warnings and errors that preserve the established Python API
  behavior
- Native interfaces for Rust, Python, C, and C++
- Deterministic CLI for validation, inspection, formatting, and road authoring
- Installable Agent Skill with CLI and library usage guidance

The released Python wheels, CLI archives, and C ABI libraries are native
artifacts for each operating system and CPU architecture. The Python wheel
contains only the compiled extension and distribution metadata; it has no
Python implementation files and no external XSD files.

## Interfaces

| Consumer | Entry point | Delivery |
| --- | --- | --- |
| Rust | `sg-engine` crate | Native Rust API |
| Python | `scenariogeneration` module | `cp39-abi3` native wheel |
| C | `sg-ffi` shared library and `sg/sg.h` | Stable C ABI v1.4 |
| C++ | `sg/sg.hpp` RAII wrapper | Header-only wrapper over the C ABI |
| CLI and CI | `scenariogeneration` executable | Platform archive or local Cargo build |
| Agents | `skills/scenariogeneration/` | CLI installer or standalone Skill archive |

## Installation

### Python

Install the wheel matching your operating system and architecture:

```powershell
uv pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
# or
pip install .\scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

Supported wheel tags are `win_amd64`, `manylinux_2_35_x86_64`,
`manylinux_2_35_aarch64`, and `macosx_11_0_arm64`. Python 3.9 or newer is
required.

### CLI

Download the archive for your platform from the GitHub Release, extract it,
and add its `bin/` directory to `PATH`.

To build from source:

```powershell
cargo build --manifest-path rust/Cargo.toml --profile dist -p sg-cli
```

### C and C++

Extract the FFI archive for your platform and use:

- `include/sg/sg.h` for C11
- `include/sg/sg.hpp` for C++17
- the platform library from `lib/`

The public C ABI version is `1.4`.

### Rust

Use the packaged `sg-engine-1.0.0.crate`, or depend on the workspace source:

```toml
[dependencies]
sg-engine = { path = "rust/crates/sg-engine" }
```

## Quick start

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

CLI exit codes are:

- `0`: success
- `1`: schema/version-invalid input or formatting differs
- `2`: I/O, usage, XML parsing, or fatal engine error

### Python

```python
from scenariogeneration import xodr

road = xodr.create_road(xodr.Line(100.0), 1, 1, 1)
network = xodr.OpenDrive("demo")
network.add_road(road)
network.adjust_roads_and_lanes()
network.write_xml("demo.xodr")
```

The `xosc` module exposes the OpenSCENARIO model and readers. `write_xml()`
keeps pretty-printed, declaration-bearing XML as its default output.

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

### Agent Skill

Install the bundled Skill after installing the CLI:

```powershell
scenariogeneration skill install --agent codex
```

Use `--agent claude`, `--agent all`, `--dest <DIR>`, or `--force` as needed.
The standalone Skill archives provide the same files for environments without
the CLI.

## Development

Requirements:

- Current stable Rust toolchain
- Python 3.12 for Python tests and quality tooling
- uv

Run all Rust gates:

```powershell
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace --locked
```

Create the uv-managed Python environment and run Python and release checks:

```powershell
uv sync --locked --group quality --group test --python 3.12
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v

cargo build --manifest-path rust/Cargo.toml --locked -p sg-python
uv run --no-sync python `
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
```

Python quality and compatibility dependencies are declared in
`pyproject.toml` dependency groups and locked in `uv.lock`.

The Python compatibility suite contains 1918 behavior cases migrated from the
historical Python implementation. It runs only against the compiled Rust
extension and verifies the Python-facing API, XML output, warnings, errors,
parsing, generation, and validation behavior.

## Repository layout

- `rust/crates/sg-engine/`: shared engine and embedded XSD schemas
- `rust/crates/sg-cli/`: CLI, CLI integration tests, and functional tests
- `rust/bindings/sg-python/`: PyO3 module and Python compatibility suite
- `rust/bindings/sg-ffi/`: C ABI v1.4 and C/C++ headers
- `rust/scripts/`: release packaging and packaged-CLI smoke helpers
- `skills/scenariogeneration/`: Agent Skill, references, and eval fixtures

## Release

The single product version is defined once in `rust/Cargo.toml`; Python
metadata is dynamic through Maturin, and `Cargo.lock` is kept in sync.

Pushing a `v*` tag or manually running the release workflow with
`publish_release=true` builds:

- native Python wheels
- CLI archives
- C/C++ FFI archives
- standalone Agent Skill archives
- the `sg-engine` source crate
- `SHA256SUMS`

The release workflow publishes these files to the matching GitHub Release.
Normal branch pushes and pull requests run verification only and upload no
release artifacts.

## Documentation

- [Release and installation](rust/RELEASE.md)
- [Architecture](rust/ARCHITECTURE.md)
- [Testing and regression policy](rust/TESTING.md)
- [Architecture decisions](rust/DECISIONS.md)
- [Migration map](rust/MAP.md)
- [Cross-platform verification](rust/CROSS_PLATFORM.md)
- [Handoff and acceptance checklist](rust/HANDOFF.md)
- [Agent Skill](skills/scenariogeneration/SKILL.md)

## License

This project is licensed under MPL-2.0. See [LICENSE](LICENSE).
