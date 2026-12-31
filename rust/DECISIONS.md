# Architecture decisions

## ADR-001: Three independent front doors

Status: accepted (2026-12-29)

Context: Python, Rust, and C/C++ callers are all supported consumers.

Decision: Python uses PyO3, Rust uses the native `sg-engine` API, and C/C++
uses a stable C ABI. Each front door calls `sg-engine` directly. Bindings do
not call one another.

Consequences: The Python wheel links the Rust core into its extension, while
the C SDK ships the C ABI library separately. Cross-binding dependencies are
forbidden.

## ADR-002: Capability-oriented stable C ABI

Status: accepted (2026-12-29)

Context: Mirroring all historical Python classes in the stable ABI would make
the Python object model permanent and create an unmanageable compatibility
surface.

Decision: Expose versioned, capability-oriented operations with opaque
handles. Rich C++ ergonomics belong in a header-only wrapper over the same C
ABI.

Consequences: Python keeps its historical class surface at the adaptor
boundary. C callers get stable document/operation functions rather than Rust
layouts.

## ADR-003: Explicit document versions

Status: accepted (2026-12-29)

Context: The Python implementation stores OpenSCENARIO version state on
`VersionBase`, so changing one object can affect unrelated objects.

Decision: Store the standard version in each Rust document/model and pass it
explicitly to operations. Compatibility adapters may emulate legacy global
state without changing the core.

Consequences: New core operations have no process-global mutable version.

## ADR-004: Preserve legacy behavior until a change is approved

Status: superseded by ADR-005 (2026-12-29)

Context: The existing `FileHeader.parse` reads `revMinor`, ignores `revMajor`
and `date`, does not retain a generated `License` or `Properties` child, and
only recognizes a lower-case `license` child. Retaining that behavior is
lossy, but changing it during a compatibility port would hide a behavior
difference.

Decision: Preserve the current parser behavior in the initial Rust slice and
record the data loss as an open compatibility question. A correction requires
an explicit user decision and a separate behavior record.

Consequences: The core remains behaviorally comparable now. A future ADR can
add a corrected parsing profile without changing the three front doors.

## ADR-005: Correct FileHeader parsing behind an explicit profile

Status: accepted (2026-12-29)

Context: The user approved correcting the data-loss defect documented in
ADR-004 while retaining a way for callers to opt into historical behavior.

Decision: Add `CompatibilityProfile`. `Current`, the default, parses and
retains `revMajor`, `date`, `License`, and `Properties`. `LegacyPython016`
preserves the previous lossy behavior.

Consequences: The default Rust, C ABI, and Python behavior fixes the defect.
Compatibility tests exercise both profiles against recorded behavior.

## ADR-006: Embed and execute XSD validation in Rust

Status: accepted (2026-12-30)

Context: Python previously used an external schema-validation path. A final
Rust build and runtime must not require Python, libxml2, network access, or
files beside an installed binary, and validation must still be real XSD
validation rather than a permissive syntax approximation.

Decision: Compile embedded OpenSCENARIO and OpenDRIVE XSD files with
`xsd-schema` 0.4.1 using XSD 1.1 support. Vendor the schemas under
`rust/crates/sg-engine/schemas/`, load them with `include_str!`, strip
`xsi:schemaLocation` hints only from a validation copy, and cache compiled
schemas in thread-local storage.

Consequences: `sg-engine`, `sg-ffi`, and the Python wheel validate without a
Python package tree or runtime schema files. The Rust crate package is
standalone, and both valid and invalid XML are reported through the normal
structured API.

## ADR-007: Stable C ABI v1.4 is capability-oriented

Status: accepted (2026-12-30)

Context: C/C++ callers need a stable binary boundary without inheriting the
historical Python class hierarchy or Rust memory layout.

Decision: Keep opaque `sg_document` and `sg_open_drive` handles. ABI v1.4 adds
embedded schema validation plus OpenDRIVE authoring for straight roads, road
linking, elevation/superelevation, adjustment, serialization, road counts, and
warnings. C++ convenience stays in the header-only `sg.hpp` wrapper.

Consequences: The C ABI remains small and versioned. It intentionally does not
mirror every Python class; callers that need the full object graph use the
Rust API or the Python compatibility surface.

## ADR-008: One native drop-in Python module

Status: accepted (2026-12-30)

Context: Python callers import `scenariogeneration`, including nested
submodules, and the migration must remove Python fallback paths rather than
keep two implementations alive.

Decision: Build the extension with the Rust library name
`scenariogeneration`, register all compatibility submodules in `sys.modules`,
set `__path__` on package-like submodules, and expose only the PyO3 extension
under the distribution package name. Keep historical `VersionBase` state in
the adapter, not in the core.

Consequences: `import scenariogeneration` and nested imports resolve to the
native extension with no Python implementation fallback. A single wheel
serves the Python compatibility surface.

## ADR-009: Ship a pure-native maturin wheel

Status: accepted (2026-12-30); the empty `python-source` placeholder was
removed by ADR-017 while retaining `extension-layout = "top-level"` and the
pure-native wheel requirement.

Context: Installing the package must not copy the original Python source tree
or its schema files into the wheel, and the wheel must work from a clean
environment outside the repository.

Decision: Use maturin with `extension-layout = "top-level"` and an empty
`rust/python` placeholder as `python-source`. Build an `abi3` wheel containing
only `scenariogeneration` (the compiled extension) and distribution metadata.
Keep the original Python package only as a reference and compatibility test
oracle.

Consequences: The resulting wheel contains zero `.py` implementation files and
one native extension. Rust build verification uses only files inside the Rust
workspace.

## ADR-010: CLI plus repository Skill; defer MCP

Status: accepted (2026-12-30)

Context: Humans, CI jobs, and coding agents need a low-friction way to
validate, inspect, format, and minimally generate OpenSCENARIO/OpenDRIVE
files. These operations are local, deterministic, and file-based. A
long-lived MCP server would add process lifecycle, transport configuration,
and an extra deployment surface without unlocking capabilities that a shell
CLI lacks.

Decision: Ship the `sg-cli` Rust binary named `scenariogeneration` with
`validate`, `inspect`, `format`, `xodr straight-road`, and `version`
subcommands (ADR-012 later adds `validate-many`). Provide stable JSON output
where useful and exit codes `0`
(success), `1` (invalid/check mismatch), and `2` (I/O/usage/engine error).
Place the agent workflow in `skills/scenariogeneration/` with progressive
references and evaluation prompts. Do not add an MCP server in this change.

Consequences: Any shell-capable agent or CI runner can use the same CLI and
Skill without a daemon. Complex authoring stays in the Rust/Python APIs rather
than becoming a brittle CLI configuration DSL. An MCP adapter can later wrap
the engine or CLI if remote or non-shell clients require one.

## ADR-011: Preserve behavior while removing avoidable internal passes

Status: accepted (2026-12-30)

Context: Correctness migration left several performance and maintenance costs:
OpenDRIVE placement scanned all roads and deep-cloned whole `Road` values,
XOSC parent serializers reparsed rendered child XML, validation parsed large
documents multiple times, and Python OpenDRIVE snapshots rebuilt the complete
network on every read/write.

Decision: Keep the shared-core and independent-front-door architecture, but
use indexed/adjoining-road traversal for adjustment, append already rendered
XOSC fragments directly, share the validation runner and skip sanitization
copies when no `schemaLocation` attribute exists, cache Python snapshots by
road identity/revision, and write `XmlElement` trees directly. The
`write_xml(prettyprint=True)` contract remains four-space formatted XML with a
declaration; compact output requires an explicit `prettyprint=False`.

Consequences: Large OpenDRIVE networks avoid quadratic road scans; XOSC and
Python file writes avoid redundant XML round trips; repeated Python reads do
not rebuild unchanged networks. Public standards versions, C ABI v1.4, and
Python compatibility behavior stay unchanged and continue to be guarded by
the four-platform test matrix.

## ADR-012: Batch CLI validation and one-pass header inspection

Status: accepted (2026-12-30)

Context: A Windows CLI invocation spends about 0.1 seconds in OS process
creation before parsing arguments, and each short-lived process must also
compile the selected embedded XSD into an `xsd-schema` runtime cache. That
fixed cost dominates a single `validate` run, so internal engine improvements
cannot make the one-file command dramatically faster. Agents and CI loops that
launch `validate` once per file pay the full fixed cost on every file.
Separately, normal validation still used `roxmltree` only to read the root and
header revision before `xsd-schema` streamed the same document again.

Decision: Keep the single-file `validate` JSON shape and exit codes unchanged,
but have the CLI and engine share `inspect_xml_header` / `validate_xml_header`
so root/version metadata is read in one streaming pass. Feed the original
in-memory XML to `drive_quick_xml_bytes`, retaining the `roxmltree` sanitized
copy only when a `schemaLocation` attribute may be present. Add
`validate-many <INPUT>...` to validate multiple paths in one process, reuse
the process and compiled schema cache, emit per-item `exit_code` in array JSON,
and return the highest item code as the overall exit code.

Consequences: On Windows release builds, 20 x 316KB OpenDRIVE files dropped
from about 3.08s of repeated CLI calls to 0.54s (`5.7x`), and 50 small XOSC
files dropped from about 6.08s to 0.18s (`34.6x`). Single `validate` remains
bounded by the roughly 0.1s process-creation floor plus schema compilation;
it is not advertised as a large single-run speedup. The CLI, Agent Skill, and
docs direct multi-file workflows to `validate-many`, while stdin and one-file
workflows retain `validate`.

## ADR-013: Versioned native artifacts, release CI, and installable Skill

Status: accepted (2026-12-30)

Context: The verified outputs were still scattered under `target/`:
Python wheels used the project version `0.16.7`, Rust crates and the CLI
reported `0.1.0`, wheels were built with the debug profile, CLI and FFI outputs
had no platform archive layout, and the repository only carried the Skill
directory without an installation command. The existing CI workflow was
oriented to the upstream Python source tree and did not build or publish the
Rust artifacts.

Decision: Use one product version (`0.16.7`) in `pyproject.toml` and the Cargo
workspace, add a stripped `dist` release profile, and centralize archive
generation in `rust/scripts/package_release.py`. Build Python wheels, CLI
archives, and C/C++ FFI archives natively on Windows x86_64, Linux x86_64,
Linux ARM64, and macOS arm64. Bundle those with standalone Skill archives,
the `sg-engine` crate, and `SHA256SUMS`. A `v*` tag publishes one GitHub
Release; PyPI publishing is optional and uses Trusted Publishing.

Embed the runtime Skill files in `sg-cli` and expose
`scenariogeneration skill install` with Codex, Claude, combined, explicit
destination, and update modes. Also publish standalone Skill archives for
users who do not install the CLI.

Consequences: Release artifacts have consistent names, versions, archive
layouts, checksums, and repeatable CI builds. Skill installation no longer
depends on locating a repository directory or manually copying files.
Native executables and libraries remain per-platform artifacts, and the
supported platform matrix stays Windows x64, Linux x64/ARM64, and macOS arm64.
PyPI publication requires repository-side Trusted Publishing configuration;
the release workflow does not store a long-lived PyPI token.

## ADR-014: Remove the legacy Python implementation from the Rust branch

Status: accepted (2026-12-31); supersedes the ADR-009 clause that retained the
original Python package as a reference tree.

Context: Retaining the master Python implementation, old documentation, and
the old Python CI workflow on the Rust branch creates ambiguity about the
runtime source of truth and allows tests or examples to accidentally depend on
the legacy package.

Decision: Remove the `scenariogeneration/` Python implementation, upstream
documentation/TODO trees, and `.github/workflows/python.yml`. Move the
behavioral compatibility tests and graph fixtures under
`rust/bindings/sg-python/tests/` so they explicitly load only the compiled
PyO3 extension. Keep Rust product code, bindings, Agent Skill, release
configuration, legal files, and test-only compatibility assets. Add detailed
CLI functional tests and a `rust/TESTING.md` policy. Do not add UI tests
because the repository has no UI surface; future UI work must add them.

Consequences: The branch contains no executable legacy Python architecture.
The 1918 compatibility cases still pass against the Rust extension with the
legacy tree deleted, and CLI functional coverage expands from 7 to 16 cases.

## ADR-015: Single Cargo version source and split CI/release workflows

Status: accepted (2026-12-31)

Context: Versioning was duplicated between `pyproject.toml` and
`rust/Cargo.toml`, and the single workflow ran both verification and release
artifact production for ordinary pushes. That made branch pushes upload
release bundles and made manual `publish_release=false` runs still perform
unnecessary packaging.

Decision: Use `rust/Cargo.toml`'s `[workspace.package].version` as the sole
version source and set `pyproject.toml` to `dynamic = ["version"]`. Validate
that no static Python version is reintroduced. Split GitHub Actions into
`.github/workflows/ci.yml` for push/PR style checks, Rust tests, and Python
compatibility tests, and `.github/workflows/release.yml` for `v*` tags or
manual `publish_release=true` builds/releases. `publish_release=false` skips
all release jobs, and ordinary pushes upload no release artifacts.

Consequences: Version bumps update one Cargo value (and `Cargo.lock`), while
Maturin derives the wheel version from the same metadata. Verification stays
fast and side-effect free; a release tag is the explicit production trigger.

## ADR-016: 1.0.0 release and uv/Ruff/ty Python tooling

Status: accepted (2026-12-31)

Context: The pure-Rust product has completed migration and cross-platform
verification, while Python authoring tools were still checked with Black and
installed through pip. That left the Python tooling inconsistent with the
project's uv-based workflows and left type checking unenforced.

Decision: Advance the single Cargo workspace version, and therefore every
Python/CLI/C ABI/crate artifact, from `0.16.7` to `1.0.0`. Remove the Black
configuration, use uv-managed environments in CI and documentation, format all
Python files with Ruff, and enforce Ruff lint plus ty type checks on maintained
scripts and test entrypoints. Preserve the migrated upstream compatibility
fixtures as a regression oracle: they are format-checked but exempt from
Ruff lint and ty so duplicate test names, imports, and legacy patterns continue
to express the original behavior corpus.

Consequences: Version tags such as `v1.0.0` build the full release matrix from
the same single version source. Python quality checks no longer depend on
Black or pip, and CI/release scripts run through the same uv toolchain used by
contributors. The upstream corpus remains stable while maintained Python code
is linted and type-checked.

## ADR-017: uv dependency groups and repository cleanup

Status: accepted (2026-12-31)

Context: `requirements.txt` still carried compatibility-test dependencies
outside the uv-managed project declaration. The empty `rust/python`
placeholder existed only for a Maturin `python-source` setting that is not
needed by a pure-native wheel, and the historical `AUTHORS` file no longer
matched the project's maintenance model.

Decision: Declare Python quality and compatibility dependencies in
`pyproject.toml` dependency groups, mark the project with
`[tool.uv] package = false`, and commit `uv.lock`. Remove `requirements.txt`,
`AUTHORS`, and the empty `rust/python` placeholder together with Maturin's
unused `python-source` setting, while retaining `extension-layout = "top-level"`
for a single top-level native module. Keep compatibility tests and their
dependencies because they remain the behavioral oracle for the Python
binding. Maintain equivalent English and Chinese root README files.

Consequences: uv is the single source for Python test and quality
environments. The wheel remains pure native without placeholder Python source
layout, CI uses `uv sync --locked`, and the repository no longer contains
unreferenced contributor or requirements files.
