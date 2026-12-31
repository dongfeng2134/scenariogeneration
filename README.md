# scenariogeneration

This branch is the Rust implementation of OpenSCENARIO and OpenDRIVE
generation, validation, formatting, and road-network authoring. It has one
shared engine and independent Python, Rust, C/C++, CLI, and Agent Skill
front doors.

The legacy Python implementation is not part of this branch. The Python
extension is built from Rust with PyO3 and the compatibility regression
fixtures live under `rust/bindings/sg-python/tests/`.

## Repository layout

- `rust/crates/sg-engine/`: shared Rust domain engine, embedded XSD schemas,
  ScenarioGenerator, formatting, and validation
- `rust/crates/sg-cli/`: `scenariogeneration` CLI and functional tests
- `rust/bindings/sg-python/`: PyO3 extension and compatibility tests
- `rust/bindings/sg-ffi/`: stable C ABI v1.4 and C/C++ headers
- `rust/scripts/`: release archive and packaged-CLI smoke helpers
- `skills/scenariogeneration/`: Agent Skill and CLI/library references
- `rust/TESTING.md`: test layers and regression gates
- `rust/RELEASE.md`: artifact layout and installation guide
- `rust/CROSS_PLATFORM.md`: platform matrix and verification history

## Common commands

From the repository root:

```powershell
# Rust engine, CLI, C ABI, and release tests
cargo test --manifest-path rust/Cargo.toml --workspace --locked
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings

# Build the CLI
cargo build --manifest-path rust/Cargo.toml -p sg-cli

# Python formatting, lint, type checks, packaging tests, and compatibility tests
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
```

The Python compatibility suite is the 1918-case behavioral corpus. It loads
the compiled Rust extension explicitly; there is no Python fallback
implementation. Ruff format-checks every Python file. Ruff lint and ty check
the maintained scripts and test entrypoints; the upstream compatibility
corpus is excluded from those rules so its regression behavior is not rewritten
for style.

## CLI

```powershell
$scg = ".\rust\target\debug\scenariogeneration.exe"
& $scg inspect input.xodr --json
& $scg validate input.xodr --kind xodr --json
& $scg validate-many input.xodr other.xosc --json
& $scg format input.xodr --check
& $scg xodr straight-road --name demo --id 1 --length 100 --output demo.xodr
```

Exit codes are `0` for success, `1` for schema/version-invalid input or a
formatting difference, and `2` for I/O, usage, XML parse, or fatal engine
errors. `validate-many` reuses one process and schema cache and returns the
highest per-file exit code.

## Python, C/C++, and Rust

The Python wheel is a native `cp39-abi3` extension. The C/C++ ABI is v1.4 and
is exposed through `rust/bindings/sg-ffi/include/sg/sg.h` and `sg/sg.hpp`.
The Rust crate is `sg-engine`.

Release artifacts, platform requirements, checksums, and installation
commands are documented in [rust/RELEASE.md](rust/RELEASE.md).

## Agent Skill

Install or update the bundled Skill after installing the CLI:

```powershell
scenariogeneration skill install --agent codex
```

Use `--agent claude`, `--agent all`, `--dest <DIR>`, or `--force` as needed.
See [skills/scenariogeneration/SKILL.md](skills/scenariogeneration/SKILL.md)
and [rust/RELEASE.md](rust/RELEASE.md#agent-skill).

## Release

Pushing a `v*` tag runs the native Windows x86_64, Linux x86_64, Linux ARM64,
and macOS arm64 matrix, builds Python wheels, CLI/FFI archives, Skill
archives, and the `sg-engine` crate, generates `SHA256SUMS`, and publishes a
GitHub Release. See [rust/RELEASE.md](rust/RELEASE.md).

## License

The project is distributed under MPL-2.0. See [LICENSE](LICENSE) and
[AUTHORS](AUTHORS).
