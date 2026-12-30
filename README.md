![Python](https://github.com/pyoscx/scenariogeneration/actions/workflows/python.yml/badge.svg?branch=main)
[![Code style: black](https://img.shields.io/badge/code%20style-black-000000.svg)](https://github.com/psf/black)

# scenariogeneration

`scenariogeneration` generates OpenSCENARIO (`.xosc`) and OpenDRIVE (`.xodr`)
XML files. The current distribution is backed by one shared pure-Rust engine
with three language front doors and a deterministic CLI:

- Python callers use the drop-in `scenariogeneration` PyO3 extension.
- Rust callers use the native `sg-engine` API.
- C/C++ callers use the stable C ABI v1.4 (`sg-ffi`) and the header-only
  `sg.hpp` wrapper.
- Humans, CI, and shell-capable agents use the `scenariogeneration` CLI.

All four entry points call the same Rust core. The Python wheel contains the
compiled native extension and metadata only; it does not bundle Python
implementation files or fall back to the original package. The original
`scenariogeneration/` Python tree and `tests/` remain in this repository as a
behavioral reference and compatibility-test oracle, but are not imported by
the Rust crates, C ABI, CLI, or built wheel.

The public Python API consists of the `scenario_generator` module and the
`xosc` (OpenSCENARIO), `xodr` (OpenDRIVE), and `esmini` support modules. The
combined API can generate OpenSCENARIO scenarios with interlinked OpenDRIVE
road networks, while either XML format can also be used independently.

## Rust-native implementation

- Core engine and embedded XSD validation: `rust/crates/sg-engine/`
- CLI validation, inspection, formatting, and authoring:
  `rust/crates/sg-cli/`
- Stable C ABI v1.4 and C/C++ headers: `rust/bindings/sg-ffi/`
- PyO3 extension and compatibility tests: `rust/bindings/sg-python/`
- Performance regression benchmark: `rust/crates/sg-engine/benches/performance.rs`
- Agent Skill and references: `skills/scenariogeneration/`
- Release artifacts, installation, and Agent Skill setup: [rust/RELEASE.md](rust/RELEASE.md)
- Architecture: [rust/ARCHITECTURE.md](rust/ARCHITECTURE.md)
- Decisions: [rust/DECISIONS.md](rust/DECISIONS.md)
- Build quickstart: [rust/README.md](rust/README.md)
- Cross-platform verification: [rust/CROSS_PLATFORM.md](rust/CROSS_PLATFORM.md)
- Final verification and human acceptance checklist: [rust/HANDOFF.md](rust/HANDOFF.md)

The optimized internal paths keep `write_xml()` readable by default: Python
`OpenDrive.write_xml()` and `Scenario.write_xml()` use `prettyprint=True` and
emit declaration-bearing, four-space indented XML unless the caller explicitly
requests compact output.

OpenSCENARIO 1.0, 1.1, 1.2, 1.3.1, and 1.4 and OpenDRIVE 1.8 and 1.9 are
validated against XSD schemas compiled into the Rust engine. Validation does
not require Python, libxml2, runtime schema files, or network access.

The user documentation can be found [here](https://pyoscx.github.io/), the API documentation [here](https://pyoscx.github.io/scenariogeneration/index.html) and the change log in [release_notes.md](https://github.com/pyoscx/scenariogeneration/blob/main/release_notes.md)

Please note that this is not an official implementation of either OpenSCENARIO or OpenDRIVE.

## Coverage

The Rust-native implementation preserves the supported upstream Python API
and passes the repository's 1918-test Python compatibility suite. It covers
OpenSCENARIO 1.0, 1.1, 1.2, 1.3.1, and 1.4 plus OpenDRIVE 1.8 and 1.9
authoring and embedded schema validation.

Historical feature notes remain in `xodr_coverage.txt` and
`xosc_missing_features.txt`. Current implementation and verification status is
tracked in [rust/MAP.md](rust/MAP.md).

## Getting Started

This branch ships a native `abi3` Python extension built from Rust. If your
index serves this build under the `scenariogeneration` distribution name
(which requires control of the PyPI project or a private index), install it
directly:

```powershell
pip install scenariogeneration
```

Otherwise, install the wheel asset matching the current platform:

```powershell
pip install scenariogeneration-0.16.7-cp39-abi3-win_amd64.whl
```

The wheel contains only the native extension and package metadata. It does not
install or import the reference Python implementation. GitHub Release assets
also include per-platform CLI and C/C++ archives, a standalone Agent Skill,
the `sg-engine` crate, and `SHA256SUMS`.

### Prerequisites

The pure-Rust engine, CLI, and C/C++ ABI require only a Rust toolchain.
Python callers need Python 3.9 or newer for the `abi3` extension; building the
wheel additionally requires maturin.

### Installing

Install a locally built release wheel:

```powershell
pip install dist/scenariogeneration-0.16.7-cp39-abi3-win_amd64.whl
```

### Building from source

From the repository root:

```powershell
# Rust core, C ABI, and tests
cargo test --manifest-path rust/Cargo.toml --workspace

# CLI
cargo build --manifest-path rust/Cargo.toml -p sg-cli

# Python native extension compatibility suite
cargo build --manifest-path rust/Cargo.toml -p sg-python
uv run --isolated --no-project --python 3.12 --with pytest `
  --with-requirements requirements.txt `
  python rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider

# Pure-native wheel
uv run --isolated --no-project --python 3.12 --with maturin `
  maturin build --profile dist --out dist

# Release packaging helper tests
uv run --isolated --no-project --python 3.12 python rust/scripts/test_package_release.py -v
```

For C/C++ consumers, build with
`cargo build --manifest-path rust/Cargo.toml -p sg-ffi` and include
`rust/bindings/sg-ffi/include/sg/sg.h` or `sg/sg.hpp`.

## CLI and Agent Skill

The CLI provides stable commands for local and agent-driven workflows:

```powershell
$scg = ".\rust\target\debug\scenariogeneration.exe"
& $scg inspect input.xodr --json
& $scg validate input.xodr --kind xodr --json
& $scg validate-many input.xodr other.xosc --json
& $scg format input.xodr --check
& $scg xodr straight-road --name demo --id 1 --length 100 --output demo.xodr
& $scg skill install --agent codex
```

Exit code `0` means success, `1` means schema-invalid or formatting differs,
and `2` means an I/O, usage, XML parse, or engine failure. The repository also
ships an Agent Skill at
[skills/scenariogeneration/SKILL.md](skills/scenariogeneration/SKILL.md). It
uses the CLI for deterministic file work and the Rust/Python/C APIs for
complex authoring. MCP is deferred because these local workflows do not need
an additional daemon or transport layer.

After installing the CLI, `scenariogeneration skill install --agent codex`
installs or updates the Skill in `$CODEX_HOME/skills/scenariogeneration`
(default `~/.codex/skills/scenariogeneration`). Use `--agent claude`,
`--agent all`, or `--dest <DIR>` for other targets. See
[rust/RELEASE.md](rust/RELEASE.md#agent-skill) for standalone archive and
GitHub installer options.

For multiple files, `validate-many` validates them in one process and reuses
the compiled schema cache. Its JSON output is an array with per-file
`exit_code`; the process exit code is the highest item code. Prefer it over
starting `validate` once per file in CI or agent loops. Detailed Windows
measurements are recorded in
[rust/HANDOFF.md](rust/HANDOFF.md#performance-verification).

## Usage

Please see the user guide for more information: https://pyoscx.github.io/

### Running with esmini

Esmini can be used to visualize the generated scenarios. Visit https://github.com/esmini/esmini and follow the "Binaries and demos" section.
Your scenarios can be visualized directly by making use of *esmini* in the following way:

```
from scenariogeneration import esmini

def Scenario(ScenarioGenerator): ...


if __name__ == "__main__":
    s = Scenario()

    esmini(s,esminipath ='path to esmini', index_to_run = 'first')
```
where *index_to_run* can be 'first', 'random', 'middle' or an integer, and esmini will run that scenario/road for you.

## Related work

### esmini

[esmini](https://github.com/esmini/esmini) is a basic OpenSCENARIO player

### clothoids

[pyclothoids](https://github.com/phillipd94/pyclothoids), used for construction and optimization of clothoids geometries

### blender implementation

[blender + scenariogeneration](https://github.com/johschmitz/blender-driving-scenario-creator)

## Authors

See [AUTHORS](https://github.com/pyoscx/scenariogeneration/blob/main/AUTHORS) file

## Data formats

The wrappers is based on the OpenSCENARIO and OpenDRIVE standards.

[OpenDRIVE](https://www.asam.net/standards/detail/opendrive/)

describes the static content of a scenario, like the road, lanes, signs and so on.

[OpenSCENARIO](https://www.asam.net/standards/detail/openscenario/)

describes the dynamic content on top of a road network, e.g. traffic maneuvers, weather conditions, and so on.

