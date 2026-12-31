# Glossary

## Architecture

- **sg-engine**: The shared pure-Rust domain crate. All three front doors call
  it, as does the CLI; it contains no Python or C ABI dependency.
- **sg-cli**: The Rust binary crate named `scenariogeneration`. It provides
  deterministic validation, inspection, formatting, and minimal OpenDRIVE
  authoring over `sg-engine`.
- **sg-ffi**: The stable C ABI crate, including `include/sg/sg.h` and the
  header-only C++ wrapper `include/sg/sg.hpp`.
- **sg-python**: The PyO3 binding crate that builds the native
  `scenariogeneration` extension.
- **Front door / binding**: A language boundary adapter. Front doors translate
  ownership and errors; they do not duplicate domain rules.
- **ABI version**: Packed compatibility version returned by
  `sg_abi_version()`. Current value is v1.4 (`0x00010004`).
- **Capability-oriented C ABI**: Stable operations over opaque handles instead
  of mirrored language classes or exposed Rust structs.
- **Opaque handle**: A C pointer whose layout is private to Rust. Callers must
  use the matching accessor/release function and must not release it twice.
- **Pure-native wheel**: A maturin wheel containing only the compiled
  `scenariogeneration` extension and metadata, with no `.py` implementation
  files.
- **Pretty write contract**: The default `write_xml(prettyprint=True)`
  behavior: an XML declaration followed by four-space indented elements.
  Internal fast paths must preserve it; compact XML requires an explicit
  `prettyprint=False`.
- **OpenDRIVE snapshot cache**: The Python adapter cache keyed by road object
  identity and revision. It avoids rebuilding an unchanged network graph on
  every `get_element()` or `write_xml()` call.

## Standards and engine terms

- **OpenSCENARIO / XOSC**: Dynamic scenario XML. `sg-engine::xosc` implements
  versions 1.0, 1.1, 1.2, 1.3.1, and 1.4.
- **OpenDRIVE / XODR**: Road-network XML. `sg-engine::xodr` implements
  OpenDRIVE 1.8 and 1.9 authoring and validation behavior.
- **OpenSCENARIO document**: A versioned `.xosc` root representing a scenario,
  catalog, or parameter distribution.
- **ScenarioGenerator**: Deterministic generation workflow that expands
  parameter permutations, names cases, reuses roads, and writes scenario/road
  files.
- **ParameterMap / permutation**: Ordered set of parameter bindings used by
  `ScenarioGenerator` to produce one generated case.
- **XSD schema validation**: Real XML Schema validation through the embedded
  schemas and pure-Rust `xsd-schema` engine, exposed as `validate_schema_xml`
  in Rust and as schema-validation functions in C and Python.
- **CompatibilityProfile**: Engine-selected behavior profile. `Current` uses
  corrected semantics; `LegacyPython016` reproduces historical Python lossy
  parsing where explicitly requested.
- **Structured error / status**: An engine error code and message that remain
  typed until a binding maps them to a Rust error, C status, or Python
  exception.
- **Engine warning**: A non-fatal engine diagnostic returned with the result,
  exposed through Python warnings or C handle warning functions.

## OpenSCENARIO models

- **FileHeader**: Standard metadata at the start of an OpenSCENARIO document.
- **License / Properties**: Optional metadata introduced by OpenSCENARIO
  versions and retained by the current profile.
- **ParameterType / ParameterDeclarations**: Version-aware parameter type and
  ordered declaration collection, including deprecation warnings.
- **VariableDeclarations**: Version-gated OpenSCENARIO 1.2+ variable
  declarations.
- **NumericValue**: A finite number, `$`-expression, or compatibility value;
  formatting follows Python behavior.
- **Entity / Entities / ScenarioObject**: Entity selection, scenario wrapping,
  and the ordered entity collection.
- **Axle / Axles**: Steering, wheel, track-width, and position data with
  version-gated front/rear rules.
- **Position / Route / Trajectory**: Position graph, route, navigation, shape,
  and waypoint models.
- **Action / Trigger / Storyboard / Scenario**: Full OpenSCENARIO graph and
  its versioned XML codecs.
- **CatalogFile / CatalogLoader**: Catalog creation, loading, lookup, and
  warning/error behavior.

## OpenDRIVE models

- **Road / PlanView / Geometry**: OpenDRIVE road and plan-view primitives,
  including line, arc, spiral, parametric, and clothoid geometry.
- **Lane / LaneSection / Lanes**: Lane structure, widths, links, roadmarks,
  heights, materials, access, and lane-definition helpers.
- **Links / Connection / Junction**: Road links, junction topology, direct
  junctions, and common junction creators.
- **ElevationProfile / LateralProfile**: Longitudinal elevation and lateral
  superelevation/cross-section profiles.
- **RoadAdjuster / RoadBuilder**: Plan-view, profile, and roadmark adjustment
  pipeline used by OpenDRIVE network adjustment.
- **OpenDrive**: Network-level OpenDRIVE document and adjustment entry point.
- **RoadObject / Signal / Tunnel**: Signals, objects, outlines, markings,
  repeats, and related OpenDRIVE structures.

## Binding and packaging terms

- **PyO3 module**: The native extension registered as `scenariogeneration`,
  with package-like submodules installed in `sys.modules`.
- **CLI contract**: The stable command surface and exit-code meanings of
  `sg-cli`: `0` success, `1` invalid schema or formatting mismatch, and `2`
  I/O, usage, XML parse, or engine failure. `validate-many` reports one exit
  code per input and returns the highest code as its process status.
- **Agent Skill**: A progressively disclosed instruction package at
  `skills/scenariogeneration/` that tells an agent when to call the CLI and
  when to use a library API. It is repository content, not a runtime service;
  `scenariogeneration skill install` copies its embedded runtime files into a
  standard Codex, Claude, or explicit skills directory.
- **Release bundle**: The complete versioned set produced by the Rust CI
  workflow: platform wheels, CLI/FFI archives, Skill archives, `sg-engine`
  crate, and `SHA256SUMS`.
- **MCP**: Model Context Protocol. A possible future adapter for remote or
  non-shell clients; it is deliberately not required by the current local
  CLI plus Skill workflow (ADR-010).
- **VersionBase**: Historical Python global-version compatibility helper; it
  is emulated inside `sg-python` only.
- **Compatibility test corpus**: The 1920 behavior tests and graph fixtures
  under `rust/bindings/sg-python/tests/`. They run only against the compiled
  Rust extension; no legacy Python implementation is shipped or imported.
