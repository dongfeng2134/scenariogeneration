# Rust migration map

Goal: replace the Python implementation with a shared pure-Rust engine while
preserving the effective OpenSCENARIO, OpenDRIVE, and ScenarioGenerator
behavior and exposing first-class Rust, Python, C/C++, CLI, and agent-facing
entry points.

## Final state: complete

- State: done on 2026-12-30
- All planned waves are implemented in `rust/crates/sg-engine/`.
- The three language front doors are implemented:
  - Rust native API: `sg-engine`
  - Python PyO3 module: `scenariogeneration`
  - Stable C ABI v1.4: `sg-ffi` plus header-only `sg.hpp`
- The deterministic CLI is implemented as `sg-cli`
  (`scenariogeneration`).
- The Agent Skill is included at `skills/scenariogeneration/`; MCP is
  deferred until a remote/non-shell client needs it (ADR-010).
- The Python wheel is built by maturin as a pure native distribution. The
  legacy Python implementation has been removed from this branch; the
  compatibility corpus under `rust/bindings/sg-python/tests/` runs only
  against the compiled Rust extension.
- Windows x86_64, WSL Ubuntu x86_64, macOS arm64, and Linux ARM64 were
  verified with the final workspace; see
  [CROSS_PLATFORM.md](CROSS_PLATFORM.md).

## Completed waves

| Area | State | Primary paths |
| --- | --- | --- |
| Workspace and architecture | done | `rust/Cargo.toml`, `rust/ARCHITECTURE.md` |
| XOSC model, codecs, version rules, actions, triggers, storyboard, reader | done | `rust/crates/sg-engine/src/xosc/` |
| XODR model, geometry, lanes, links, junctions, profiles, objects, generators | done | `rust/crates/sg-engine/src/xodr/` |
| ScenarioGenerator | done | `rust/crates/sg-engine/src/scenario_generator.rs` |
| Embedded XSD validation | done | `rust/crates/sg-engine/schemas/`, `src/xosc/xosc_reader.rs`, `src/xodr/validation.rs` |
| Stable C ABI and C++ wrapper | done | `rust/bindings/sg-ffi/` |
| PyO3 drop-in module and Python compatibility surface | done | `rust/bindings/sg-python/` |
| Python compatibility corpus and regression fixtures | done | `rust/bindings/sg-python/tests/upstream/`, `rust/bindings/sg-python/tests/examples/` |
| Pure-native maturin wheel | done | `pyproject.toml`, `rust/bindings/sg-python/Cargo.toml` |
| CLI validation, batch validation, inspection, formatting, authoring, and JSON output | done | `rust/crates/sg-cli/` |
| Agent Skill with progressive CLI/library references and eval prompts | done | `skills/scenariogeneration/` |
| OpenDRIVE adjustment, XOSC XML, validation, and Python snapshot fast paths | done | `rust/crates/sg-engine/src/`, `rust/bindings/sg-python/src/` |
| Lightweight Rust performance regression benchmark | done | `rust/crates/sg-engine/benches/performance.rs` |
| Versioned release archives, embedded Skill installer, and split CI/release pipeline | done | `rust/scripts/package_release.py`, `rust/RELEASE.md`, `.github/workflows/ci.yml`, `.github/workflows/release.yml` |
| uv-managed Python tooling with Ruff format/lint and ty type checks | done | `pyproject.toml`, `.github/workflows/ci.yml`, `.github/workflows/release.yml` |
| Four-platform verification record | done | `rust/CROSS_PLATFORM.md` |
| Documentation and handoff | done | `rust/*.md`, root `README.md` |

## Verification checkpoint

- `cargo fmt --manifest-path rust/Cargo.toml --all -- --check`: passed.
- `cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings`: passed.
- `cargo test --manifest-path rust/Cargo.toml --workspace`: 202 tests passed
  on Windows x86_64, WSL Ubuntu 22.04 x86_64, macOS arm64, and Kiri Debian
  12 ARM64.
- `cargo package --manifest-path rust/Cargo.toml -p sg-engine --allow-dirty --offline`:
  packaged and verified as a standalone crate.
- Python compatibility suite: 1918 passed, 68 expected deprecation/roadmark
  warnings on all four targets. Kiri ARM64 used one pytest worker after the final
  native-extension run because the upstream suite mutates the process-global
  `VersionBase`.
- Ruff format/lint and ty pass through uv-managed environments on all four
  targets; the `1.0.0` wheels report `Version: 1.0.0` on Windows x86_64,
  Linux x86_64, Linux ARM64, and macOS arm64.
- Native Python smoke: passed.
- C/C++ header syntax checks and runtime smoke executables: exit 0 on all four
  targets.
- CLI integration/functional tests: 16 passed on all four targets; `version`,
  `xodr straight-road`, `validate`, `validate-many`, `skill install`,
  `inspect`, and `format --check` smoke passed.
- maturin wheel inventory on every target: 6 entries, 0 `.py` files, 1 native
  extension (`win_amd64`, `manylinux_2_35_x86_64`,
  `macosx_11_0_arm64`, and `manylinux_2_35_aarch64`).
- Isolated wheel import outside the repository: passed on all four targets.
- `cargo bench -p sg-engine --bench performance`: reports the optimized
  OpenDRIVE construction/adjustment/serialization and XOSC hot paths.
- CLI batch validation (`validate-many`) reuses one process and schema cache;
  Windows release measurements show 16.5x–34.6x for small XOSC batches and
  3.2x–5.7x for 316KB XODR batches versus repeated `validate` processes.
- Release packaging uses the Cargo workspace as the single version source,
  emits per-platform
  CLI/FFI archives, `cp39-abi3` wheels, standalone Skill archives,
  `sg-engine-1.0.0.crate`, and `SHA256SUMS`; `skill install` installs the
  embedded runtime Skill for Codex, Claude, or an explicit destination.
- Python tooling uses uv-managed environments, Ruff formatting/lint, and ty;
  all Python files are format-checked while the preserved upstream
  compatibility fixtures remain exempt from lint/type rewriting.
- Dependency graph uses one `quick-xml` and one `roxmltree` version; the
  `write_xml(prettyprint=True)` contract is covered by formatting/CDATA tests
  and Python smoke.

## Intentional boundaries

- ABI v1.4 is capability-oriented by design. It exposes stable document and
  OpenDRIVE authoring operations rather than mirroring every Python class.
- The CLI intentionally exposes deterministic file operations rather than a
  complete object-graph configuration language. Complex authoring remains in
  the Rust, Python, and C/C++ APIs.
- ADR-010 defers MCP. The shipped Skill works with any shell-capable agent and
  adds no daemon or transport dependency.
- Cross-platform build verification and GitHub Release automation are
  configured; signed installers/notarization and public registry credentials
  remain release-operator decisions.
- No legacy Python implementation exists in this branch. Only Rust product
  code and test fixtures for Rust bindings are retained.

## Open questions

None blocking. Further ABI additions, an MCP adapter for non-shell clients,
and automated release publishing are separate follow-up work.
