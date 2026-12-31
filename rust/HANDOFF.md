# Handoff

Status: ready for human acceptance. Version `1.0.0` release preparation,
distribution, and Python quality tooling updated on 2026-12-31.

The repository now has one pure-Rust engine, three language front doors, and a
deterministic CLI:

- Rust: `sg-engine` native API;
- Python: PyO3 module `scenariogeneration`;
- C/C++: stable C ABI v1.4 (`sg-ffi`) with `sg.h` and header-only `sg.hpp`.
- CLI/CI/agent: `sg-cli`, installed as the `scenariogeneration` executable.

An Agent Skill at `skills/scenariogeneration/` teaches shell-capable agents
when to use the CLI and when to move to the Rust, Python, or C/C++ APIs. MCP
is intentionally deferred by ADR-010 because these local file workflows gain
no capability from a daemon or transport layer.

The Rust core owns OpenSCENARIO 1.0/1.1/1.2/1.3.1/1.4, OpenDRIVE 1.8/1.9,
ScenarioGenerator, XML ordering, version rules, warnings, and embedded XSD
validation. The legacy Python implementation is not part of this branch. The
1918-case compatibility corpus and graph fixtures live under
`rust/bindings/sg-python/tests/` and run only against the compiled Rust
extension.

## Verified results

Final verification covers Windows x86_64, WSL Ubuntu 22.04 x86_64, macOS
arm64, and Kiri Debian 12 aarch64 because Kiri was explicitly selected to verify
Linux ARM64. Tool versions and reproduction commands are recorded in
[CROSS_PLATFORM.md](CROSS_PLATFORM.md).

| Check | Final result |
| --- | --- |
| uv-managed Ruff format, Ruff lint, and ty | passed on all four targets |
| Rust formatting (`cargo fmt --all -- --check`) | passed on all four targets |
| Rust Clippy (`--workspace --all-targets -- -D warnings`) | passed on all four targets |
| `cargo test --manifest-path rust/Cargo.toml --workspace` | 202 passed on all four targets |
| `cargo package -p sg-engine --allow-dirty --offline` | passed as a standalone crate |
| Python compatibility suite (`run_upstream_pytest.py`) | 1918 passed on all four targets |
| Native Python smoke (`smoke.py`) | passed |
| C/C++ header syntax and runtime smoke | C=0, C++=0 on all four targets |
| CLI integration/functional tests | 16 passed on all four targets |
| CLI command smoke (`version`, generate, validate, validate-many, skill install, inspect, format) | passed on all four targets |
| `1.0.0` maturin wheel inventory | 7 entries, 0 `.py`, 1 native extension on every target |
| isolated wheel import outside repository | passed on all four targets |
| Agent Skill content and reference links | present, mutually consistent, and exercised with CLI scenarios |
| OpenDRIVE/XOSC regression benchmark | `cargo bench -p sg-engine --bench performance` reports the optimized hot paths |
| Pretty XML write contract | direct OpenDRIVE writer and Python `write_xml()` smoke assert declaration, indentation, and CDATA |

Python reports 68 expected deprecation/roadmark warnings in a normal
single-process run, and the final Kiri ARM64 run also used one pytest worker
because the compatibility suite mutates the process-global `VersionBase`
(`1918 passed`, 68 warnings); there are no failures.

The `1.0.0` release/tooling pass on 2026-12-31 was rechecked on the same four
targets. Windows x86_64, WSL x86_64, macOS arm64, and Kiri Linux ARM64 each
passed Ruff/ty, Rust tests, Python compatibility, and wheel metadata checks;
the wheel `METADATA` reported `Version: 1.0.0`.

## Performance verification

### OpenDRIVE adjustment

On Windows x86_64 release builds, the indexed OpenDRIVE adjustment path reduced
a 200-road build/adjust/serialize run from the pre-optimization baseline of
about 153ms to about 17ms. The 200-road adjustment stage itself went from about
141ms to about 6ms. The lightweight regression command is:

```powershell
cargo bench --manifest-path rust/Cargo.toml -p sg-engine --bench performance
```

This benchmark is intentionally dependency-free and reports phase timings for
10/100/200-road OpenDRIVE networks plus minimal XOSC serialize/parse timings.

### CLI validation throughput

On the same Windows x86_64 release host, a minimal Rust process took about
98ms, CLI `version --json` took about 108ms, and a single 316KB `validate`
run took about 151ms. Process creation and per-process embedded schema
compilation therefore dominate a one-file invocation; trimming engine work
cannot produce a dramatic single-run result. The engine still removed the
duplicate full `roxmltree` parse by sharing one streaming header scan and
using `drive_quick_xml_bytes`, while `validate-many` amortizes the fixed
process cost across files.

Median of 5 Windows release runs using repeated `validate` processes versus
one `validate-many` process:

| Workload | Repeated `validate` | One `validate-many` | Speedup |
| --- | ---: | ---: | ---: |
| 50 x 317-byte XOSC | 6082.72ms | 175.94ms | 34.6x |
| 20 x 317-byte XOSC | 2403.89ms | 145.40ms | 16.5x |
| 5 x 316KB XODR | 774.53ms | 239.28ms | 3.2x |
| 20 x 316KB XODR | 3077.13ms | 537.70ms | 5.7x |

The single-file JSON shape and exit codes are unchanged. `validate-many`
returns an array with a per-file `exit_code`; its process code is the highest
item code (`0` valid, `1` schema/version-invalid, `2` I/O/XML/engine error).

## Artifacts produced during verification

- PyO3 extension: `rust/target/debug/scenariogeneration.dll`
- release wheel: `dist/scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl`
- macOS wheel: `macosx_11_0_arm64` tag, 7 entries, 0 `.py`, 1 `.so`
- WSL wheel: `manylinux_2_35_x86_64` tag, 7 entries, 0 `.py`, 1 `.so`
- Kiri ARM64 wheel: `manylinux_2_35_aarch64` tag, 7 entries, 0 `.py`, 1 `.so`
- Shared engine library: `rust/target/debug/sg_engine` build outputs
- C ABI library: `rust/target/debug/sg_ffi.dll` (and platform-specific companion files)
- CLI executable: `rust/target/debug/scenariogeneration` (`scenariogeneration.exe`
  on Windows)
- Agent Skill: `skills/scenariogeneration/SKILL.md`
- Standalone Skill archives: `scenariogeneration-skill-1.0.0.zip` and `.tar.gz`
- Standard release bundle (ignored locally, uploaded by CI): `dist/`
- Public headers:
  - `rust/bindings/sg-ffi/include/sg/sg.h`
  - `rust/bindings/sg-ffi/include/sg/sg.hpp`

## Distribution and Skill installation

The distribution design is documented in [RELEASE.md](RELEASE.md).
`.github/workflows/ci.yml` uses `setup-uv` and runs Rust formatting, Clippy,
Ruff format/lint, ty, Rust tests, and the Python compatibility suite on
pushes/PRs without uploading release artifacts.
`.github/workflows/release.yml` builds artifacts only for a pushed `v*` tag or
a manual dispatch with `publish_release=true`: it runs the four-platform
matrix, builds Python wheels with uv/maturin, CLI archives, C/C++ FFI archives,
standalone Skill archives, and the `sg-engine` crate, generates `SHA256SUMS`,
and creates or updates the GitHub Release. `publish_release=false` skips the
entire build. PyPI publishing is optional through Trusted Publishing when
`PUBLISH_PYPI=true` and the repository controls the `scenariogeneration` PyPI
project; otherwise distribute wheels through an internal index or the GitHub
Release assets.

The CLI embeds the runtime Skill files and supports:

```powershell
scenariogeneration skill install --agent codex
scenariogeneration skill install --agent claude
scenariogeneration skill install --agent all
scenariogeneration skill install --dest C:\path\to\scenariogeneration
scenariogeneration skill install --agent codex --force
```

`--agent codex` targets `$CODEX_HOME/skills/scenariogeneration` (default
`~/.codex/skills/scenariogeneration`); Claude uses
`$CLAUDE_CONFIG_DIR/skills/scenariogeneration` (default
`~/.claude/skills/scenariogeneration`). Standalone Skill archives are included
for environments without the CLI. An installed Skill becomes available on the
next agent turn.

## Human acceptance checklist

1. Run the Rust gates from the repository root:

   ```powershell
   cargo fmt --manifest-path rust/Cargo.toml --all -- --check
   cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
   cargo test --manifest-path rust/Cargo.toml --workspace
   ```

   Expected: formatting and Clippy succeed; 202 workspace tests pass.

2. Verify the CLI and the three exit-code classes:

   ```powershell
   cargo build --manifest-path rust/Cargo.toml -p sg-cli
   $scg = ".\rust\target\debug\scenariogeneration.exe"
   & $scg version --json
   & $scg xodr straight-road --name demo --id 1 --length 100 `
     --output "$env:TEMP\demo.xodr"
   & $scg validate "$env:TEMP\demo.xodr" --kind xodr --json
   & $scg validate-many "$env:TEMP\demo.xodr" "$env:TEMP\demo.xodr" --kind xodr --json
   & $scg skill install --dest "$env:TEMP\sg-skill"
   & $scg inspect "$env:TEMP\demo.xodr" --json
   & $scg format "$env:TEMP\demo.xodr" --check
   ```

   Expected: `version` lists the two standards and seven commands; the road is
   generated and reports `"valid": true`; `validate-many` returns a two-item
   array with `"exit_code": 0`; `skill install` writes `SKILL.md` and
   `references/`; the file inspects as OpenDRIVE 1.9 and `format --check`
   exits `0`. Exit `1` means schema-invalid or formatting differs; exit `2`
   means I/O, usage, XML parse, or engine failure.

3. Verify the Agent Skill entry point:

   - Read `skills/scenariogeneration/SKILL.md`, `references/cli.md`, and
     `references/library.md`.
   - Confirm all three prompts in `skills/scenariogeneration/evals/evals.json`
     route to the bounded CLI commands they describe and escalate complex
     authoring to the library APIs.
   - Expected behavior: the agent inspects/validates before editing, branches
     on exit code plus JSON `valid`, and never bypasses embedded XSD checks.

4. Verify the Rust crate is self-contained:

   ```powershell
   cargo package --manifest-path rust/Cargo.toml -p sg-engine --allow-dirty --offline
   ```

   Expected: packaging succeeds and the standalone crate verification builds
   from the packaged files without the Python package tree.

5. Verify Python formatting, lint, types, packaging, and compatibility:

   ```powershell
   uv venv .venv --python 3.12
   uv pip install --python .venv --exact ruff==0.17.8 ty==1.5.0 pytest
   uv pip install --python .venv -r requirements.txt
   uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
   uv run --no-sync ruff check .
   uv run --no-sync ty check
   uv run --no-sync python rust/scripts/test_package_release.py -v
   cargo build --manifest-path rust/Cargo.toml -p sg-python
   uv run --no-sync python `
     rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
   uv run --no-sync python rust/bindings/sg-python/tests/smoke.py
   ```

   Expected: Ruff, ty, and packaging tests pass; the compatibility suite reports
   `1918 passed` with the known 68 upstream warnings; the native smoke passes.
   The smoke also writes an OpenDRIVE file through `write_xml()` and asserts
   that it remains declaration-bearing, four-space indented XML.

6. Build and inspect the pure-native wheel:

   ```powershell
   uv run --isolated --no-project --python 3.12 --with maturin==1.17.3 `
     maturin build --profile dist --out dist
   ```

   Expected: one `scenariogeneration-...whl` is produced. Inspect its entries
   with any ZIP tool: it must contain `scenariogeneration.pyd` and
   `scenariogeneration-*.dist-info/` only; there must be no `.py` source files.

7. Verify the wheel from a clean environment outside the repository:

   ```powershell
   $wheel = (Get-ChildItem dist\scenariogeneration-*.whl |
     Select-Object -First 1).FullName
   Set-Location $env:TEMP
   uv run --isolated --no-project --python 3.12 --with $wheel python -c `
     "import scenariogeneration as sg; from scenariogeneration import xodr, xosc; print(sg.__file__); print(xodr.OpenDrive, xosc.FileHeader)"
   ```

   Expected: import succeeds, `sg.__file__` points into the isolated
   environment's `site-packages`, and it is the native `.pyd` extension.

8. Verify C/C++ headers and runtime smoke:

   ```powershell
   cargo build --manifest-path rust/Cargo.toml -p sg-ffi
   clang -std=c11 -Wall -Wextra -Werror -fsyntax-only `
     -I rust/bindings/sg-ffi/include rust/bindings/sg-ffi/tests/header_smoke.c
   clang++ -std=c++17 -Wall -Wextra -Werror -fsyntax-only `
     -I rust/bindings/sg-ffi/include rust/bindings/sg-ffi/tests/header_smoke.cpp
   ```

   On the verified Windows x64/Clang setup, link and run:

   ```powershell
   clang -std=c11 -I rust/bindings/sg-ffi/include `
     rust/bindings/sg-ffi/tests/header_smoke.c `
     rust/target/debug/sg_ffi.dll.lib -o rust/target/debug/header_smoke_c.exe
   clang++ -std=c++17 -I rust/bindings/sg-ffi/include `
     rust/bindings/sg-ffi/tests/header_smoke.cpp `
     rust/target/debug/sg_ffi.dll.lib -o rust/target/debug/header_smoke_cpp.exe
   Push-Location rust/target/debug
   .\header_smoke_c.exe; $cExit = $LASTEXITCODE
   .\header_smoke_cpp.exe; $cppExit = $LASTEXITCODE
   Pop-Location
   "C=$cExit C++=$cppExit"
   ```

   Expected: `C=0 C++=0`.

## Design boundaries to keep in mind

- C ABI v1.4 is intentionally capability-oriented and does not mirror every
  historical Python class. See ADR-002 and ADR-007.
- The CLI covers deterministic validation, inspection, formatting, and one
  minimal authoring operation. Complex scenario/road graphs stay in the
  Rust, Python, and C/C++ APIs; see ADR-010.
- MCP is deferred because the local file workflows work directly through the
  CLI and Skill. A future MCP adapter should wrap the same engine or CLI.
- Opaque handles must not be mutated concurrently without caller
  synchronization.
- No legacy Python implementation exists in this branch. The compatibility
  tests and graph fixtures under `rust/` are test-only assets and must never
  become a runtime fallback.
- No graphical or web UI exists; the CLI is the user-visible interface and is
  covered by Rust functional tests. See [TESTING.md](TESTING.md) for the UI
  addendum policy.
- Cross-platform build and test verification is complete for Windows x86_64,
  WSL Linux x86_64, macOS arm64, and Linux ARM64. `.github/workflows/ci.yml`
  runs verification and `.github/workflows/release.yml` builds versioned
  releases; publishing to PyPI still requires repository-side Trusted
  Publishing configuration.

## Documentation index

- [Architecture](ARCHITECTURE.md)
- [Architecture decisions](DECISIONS.md)
- [Migration map](MAP.md)
- [Cross-platform verification matrix](CROSS_PLATFORM.md)
- [Release and installation](RELEASE.md)
- [Testing and regression policy](TESTING.md)
- [Glossary](GLOSSARY.md)
- [Rust workspace quickstart](README.md)
- [Agent Skill](../skills/scenariogeneration/SKILL.md)
