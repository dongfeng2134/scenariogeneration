# scenariogeneration Rust architecture

`scenariogeneration` is a Rust workspace with one shared domain engine, three
language bindings, and one deterministic CLI entry point:

```text
CLI caller / agent -> `sg-cli` (`scenariogeneration`)        \
Python caller  -> PyO3 extension (`scenariogeneration`)  \
Rust caller    -> native `sg-engine` API                  > -> shared Rust core
C/C++ caller   -> stable C ABI v1.4 (`sg-ffi`)            /
```

The front doors do not call each other. `sg-cli`, `sg-python`, and `sg-ffi`
all depend directly on `sg-engine`. The core has `#![forbid(unsafe_code)]`;
all FFI pointer handling is isolated in the binding crates.

## Core crates

### `sg-engine`

`sg-engine` owns the behavior of the library:

- `xosc`: OpenSCENARIO models, parsing, XML writing, version rules, actions,
  triggers, storyboards, scenarios, positions, catalog files, reader helpers,
  and warnings. Supported document versions are 1.0, 1.1, 1.2, 1.3.1, and
  1.4.
- `xodr`: OpenDRIVE geometry, roads, lanes, lane definitions, connections,
  road linkers, junctions, elevations, roadmarks, signals, roadside objects,
  generators, and XML writing. Supported schema versions are 1.8 and 1.9.
- `scenario_generator`: deterministic parameter expansion, naming, road reuse,
  and `.xosc`/`.xodr` file generation.
- `format`: Python-compatible numeric formatting, XML helpers, and file
  output.
- `compatibility`: `CompatibilityProfile` for deliberate current fixes versus
  historical Python behavior.

The engine carries explicit OpenSCENARIO/OpenDRIVE versions in documents and
operations. Legacy global `VersionBase` state exists only in the Python
adapter.

### Embedded XSD validation

`sg-engine` validates XML with the pure-Rust `xsd-schema` engine (XSD 1.1):

- `sg_engine::xosc::validate_schema_xml`
- `sg_engine::xodr::validate_schema_xml`
- `sg_engine::inspect_xml_header` / `sg_engine::validate_xml_header` for
  callers that need metadata and validation from one header scan

The official schema files are checked into
`rust/crates/sg-engine/schemas/` and compiled into the crate with
`include_str!`. Validation does not launch Python, use libxml2, read schema
files at runtime, or access the network. Compiled `SchemaSet` instances are
cached per thread because the validator cache is not `Sync`.

### Performance-critical internal paths

The core keeps the public front doors independent while avoiding avoidable
work inside the engine:

- OpenDRIVE adjustment builds a `road_id` index and adjacency list for each
  adjustment pass and checks pose warnings only for actual road links.
- XOSC fragments append already rendered child XML directly instead of parsing
  generated child XML back into a second tree.
- XSD validation inspects root/version metadata in one streaming XML pass,
  feeds the in-memory document directly to `xsd-schema`'s byte driver, and
  creates a schema-sanitized copy only when a `schemaLocation` attribute is
  present. Normal validation no longer builds a `roxmltree` DOM first.
- Python OpenDRIVE snapshots are cached and invalidated by road revisions;
  `write_xml()` writes the OpenDRIVE element tree directly to a four-space
  pretty XML file.

These optimizations do not change the public standards versions or the
`write_xml(prettyprint=True)` formatting contract. The C ABI remains v1.4.

### `sg-ffi`

`sg-ffi` exposes a stable, capability-oriented C ABI, currently version 1.4
(`sg_abi_version() == 0x00010004`). Its contracts are:

- opaque `sg_document` handles for OpenSCENARIO fragments and
  parameter/variable/axle/entity construction;
- opaque `sg_open_drive` handles for OpenDRIVE authoring, linking, profile
  adjustment, roadmark adjustment, warning access, and XML serialization;
- schema validation entry points for OpenSCENARIO and OpenDRIVE;
- explicit status codes, thread-local last-error messages, owned byte buffers,
  and explicit release functions;
- no Rust layouts exposed across the ABI.

`include/sg/sg.hpp` is a header-only RAII convenience layer over the same C
ABI. It owns handles and byte buffers but adds no domain behavior.

### `sg-python`

`sg-python` builds one native extension named `scenariogeneration` and exposes
the Python package layout, including `scenariogeneration.xodr`,
`scenariogeneration.xosc`, and `scenariogeneration.scenario_generator`.
Submodules are installed in `sys.modules` and expose `__path__`, so normal
Python imports work. There is no Python fallback implementation in the built
extension or wheel.

PyO3 performs only boundary work: argument conversion, historical class
shapes, Python `ElementTree` conversion, exception mapping, warnings, and
adapter-local `VersionBase` state. Domain rules stay in `sg-engine`.

The wheel is built with maturin in `extension-layout = "top-level"` mode. It
contains the compiled `scenariogeneration` extension and package metadata, and
no `.py` implementation files.

### `sg-cli`

`sg-cli` builds the `scenariogeneration` executable used by humans, CI, and
shell-capable agents. Its bounded command set covers deterministic file work:

- `validate`: embedded XSD validation for OpenSCENARIO and OpenDRIVE, with
  automatic kind detection, explicit `--kind`, optional `--json`, and stdin;
- `validate-many`: validate multiple file paths in one process, reusing the
  compiled schema cache and reporting one JSON object (with `exit_code`) per
  input;
- `inspect`: structural summary of root, version, revision, size, and
  top-level element counts;
- `format`: four-space pretty or compact XML output, stdout/file/in-place
  modes, and a non-mutating `--check`;
- `xodr straight-road`: generate, adjust, serialize, and schema-validate a
  minimal OpenDRIVE road;
- `skill install`: copy the embedded runtime Agent Skill into Codex, Claude,
  or an explicit directory without requiring the source checkout;
- `version`: CLI/engine version, supported standards, and command inventory.

Exit codes are part of the CLI contract: `0` for success, `1` for a schema
invalid document or formatting check mismatch, and `2` for I/O, usage, XML
parse, or fatal engine failures. `validate-many` returns the highest per-file
code. Complex scenario and road-network authoring stays in the Rust, Python,
and C/C++ APIs rather than becoming a brittle CLI configuration DSL.

### Agent Skill and MCP boundary

The repository ships a progressive-disclosure Skill at
`skills/scenariogeneration/`. It tells shell-capable agents when to use the
CLI, when to move to the Rust/Python/C APIs, and which validation semantics
and exit codes to trust. CLI JSON output gives agents a stable machine
interface without adding a service process.

MCP is deliberately deferred by ADR-010. The current local, file-oriented
workflows do not need a daemon, transport, or additional deployment surface.
If a remote or non-shell client later requires MCP, it can wrap the same
engine or CLI without duplicating domain behavior.

### Release packaging and CI

`rust/scripts/package_release.py` is the single packaging implementation for
CLI archives, C/C++ FFI archives, standalone Agent Skill archives, the
`sg-engine` crate copy, and `SHA256SUMS`. The Cargo workspace version is the
single product version source; `pyproject.toml` declares
`dynamic = ["version"]` and Maturin reads the version from Cargo metadata.
Native CLI and FFI archives are emitted per operating system and CPU
architecture; Python uses standard `cp39-abi3-<platform>` wheels.

`.github/workflows/ci.yml` is the verification workflow for pushes and pull
requests: formatting, Clippy, Rust tests, the Python compatibility suite, and
test-only native-extension builds. It uploads no release artifacts.

`.github/workflows/release.yml` is the artifact/release workflow. It runs only
for `v*` tags or a manual dispatch with `publish_release=true`, builds and
smoke-tests the packaged CLI and wheel on all four native targets, and bundles
Skill archives, the `.crate`, and checksums. The workflow creates/updates the
GitHub Release; PyPI publication is separately gated by repository Trusted
Publishing configuration.

## Compatibility test corpus

The Rust branch contains no legacy Python implementation. The 1920-case
compatibility corpus and its road/scenario graph fixtures live under
`rust/bindings/sg-python/tests/upstream/` and
`rust/bindings/sg-python/tests/examples/`. The runner explicitly loads the
compiled PyO3 extension and never falls back to Python source.

The engine remains self-contained: its XSD assets live under
`rust/crates/sg-engine/schemas/`, and `cargo package -p sg-engine` verifies a
standalone build. Python validation tests read those same Rust-owned schemas.

## Error, warning, and version flow

- Engine errors stay typed in Rust and are mapped only at the boundary:
  `PyErr` in Python, `sg_status` plus a last-error view in C, and
  `sg_engine::Error` in Rust.
- Non-fatal warnings are engine data. Python emits them through `warnings`;
  C exposes them through handle accessors; Rust callers receive them directly.
- XML ordering, required attributes, version gates, and compatibility choices
  are engine behavior, not binding behavior.

## Repository map

- `rust/Cargo.toml`: workspace manifest.
- `rust/crates/sg-engine/`: shared Rust core and embedded schemas.
- `rust/crates/sg-engine/benches/performance.rs`: lightweight regression
  benchmark for OpenDRIVE and XOSC paths.
- `rust/crates/sg-cli/`: deterministic `scenariogeneration` CLI.
- `rust/bindings/sg-ffi/`: C ABI, C/C++ headers, and smoke sources.
- `rust/bindings/sg-python/`: PyO3 extension and Python compatibility tests.
- `rust/scripts/`: release archive, checksum, and packaged CLI smoke scripts.
- `skills/scenariogeneration/`: Agent Skill and CLI/library references.
- `rust/RELEASE.md`: artifact layout and installation guide.
- `rust/TESTING.md`: test layers, regression gates, and UI scope.
- `rust/DECISIONS.md`: accepted architecture decisions.
- `rust/MAP.md`: completed migration map and verification summary.
- `rust/HANDOFF.md`: final status and human acceptance checklist.
- `rust/CROSS_PLATFORM.md`: verified platform matrix and runner details.
- `rust/GLOSSARY.md`: shared domain and architecture vocabulary.
