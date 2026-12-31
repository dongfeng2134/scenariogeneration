# Cross-platform verification

Verification date: 2026-12-31.

The final Rust workspace, native bindings, wheel layout, and CLI were checked
on four targets:

| Target | OS and runner | Toolchain | Python test host |
| --- | --- | --- | --- |
| Windows x86_64 | Native Windows | Rust 1.100.1, Clang 19.1.3, uv 0.11.16 | CPython 3.12 |
| WSL Linux x86_64 | WSL Ubuntu 22.04.5 LTS | Rust 1.99.1, GCC/G++ 11.4.0 | CPython 3.12 |
| macOS arm64 | macOS 27.0.1 on Apple silicon | Rust 1.100.1, Apple Clang 21.0.0, uv 0.11.16 | CPython 3.12 |
| Linux ARM64 | Kiri Debian 12 (bookworm) aarch64 via QEMU binfmt | Rust 1.101.0, GCC/G++ 12.2.0, uv 0.14.0 | CPython 3.12.16 |

Kiri was selected because the user explicitly requested Linux ARM64
verification; OrbStack was not required for the accepted result.

## Result matrix

| Check | Windows x64 | WSL x64 | macOS arm64 | Kiri ARM64 |
| --- | --- | --- | --- | --- |
| `cargo fmt --all -- --check` | pass | pass | pass | pass |
| Clippy, all targets, warnings denied | pass | pass | pass | pass |
| uv-managed Ruff format, Ruff lint, and ty | pass | pass | pass | pass |
| `cargo test --workspace` | 202 passed | 202 passed | 202 passed | 202 passed |
| C and C++ ABI smoke | C=0, C++=0 | C=0, C++=0 | C=0, C++=0 | C=0, C++=0 |
| Python compatibility suite | 1918 passed | 1918 passed | 1918 passed | 1918 passed |
| CLI integration/functional tests | 16 passed | 16 passed | 16 passed | 16 passed |
| CLI command smoke | pass | pass | pass | pass |
| 1.0.0 wheel tag | `win_amd64` | `manylinux_2_35_x86_64` | `macosx_11_0_arm64` | `manylinux_2_35_aarch64` |
| 1.0.0 wheel contents | 7 entries, 0 `.py`, 1 `.pyd` | 7 entries, 0 `.py`, 1 `.so` | 7 entries, 0 `.py`, 1 `.so` | 7 entries, 0 `.py`, 1 `.so` |
| isolated wheel import | pass | pass | pass | pass |

Python warnings are expected upstream deprecation and roadmark-loop warnings:
68 in a normal single-process run, including the final Kiri run. Kiri used a
single pytest worker for the final native compatibility run because the
compatibility tests mutate the process-global `VersionBase`; higher xdist worker
counts can cause cross-test state coupling. There were no failures.

The `1.0.0` release/tooling pass on 2026-12-31 revalidated Ruff/ty, Rust tests,
Python compatibility, and wheel metadata on all four targets. Kiri also built
a `manylinux_2_35_aarch64` wheel from the `77f925c` tree; the Windows, WSL, and
macOS checks ran on the same commit.

The WSL `cargo package -p sg-engine --allow-dirty --offline` check also passed,
confirming that the core package builds from its own Rust files and embedded
XSD assets without any Python implementation tree.

## CLI smoke covered on every target

Each target built `scenariogeneration` and exercised:

```text
scenariogeneration version --json
scenariogeneration xodr straight-road ... --output <file>
scenariogeneration validate <file> --kind xodr --json
scenariogeneration validate-many <file> <file> --kind xodr --json
scenariogeneration skill install --dest <directory>
scenariogeneration inspect <file> --json
scenariogeneration format <file> --check
```

The generated document reported OpenDRIVE 1.9, passed embedded XSD
validation, inspected with `road` and `header` top-level counts, and was
already stable under `format --check`. The CLI test suite also verifies:

- schema-invalid XML exits `1`;
- malformed XML exits `2`;
- `validate-many` returns one array with per-file `exit_code` and the highest
  overall exit code;
- `skill install` writes `SKILL.md` and its `references/` files, requires
  `--force` to update an existing installation, and honors `CODEX_HOME`;
- `format --check` detects a mismatch and `--in-place` makes it stable;
- `version --json` publishes supported standards and commands.

## Reproduction commands

Run these from the repository root on each native target:

```bash
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path rust/Cargo.toml --workspace
cargo build --manifest-path rust/Cargo.toml -p sg-cli
```

Python compatibility and wheel checks:

```bash
uv venv .venv --python 3.12
uv pip install --python .venv --exact ruff==0.17.8 ty==1.5.0 pytest
uv pip install --python .venv -r requirements.txt
uv run --no-sync ruff format --check rust/scripts rust/bindings/sg-python/tests
uv run --no-sync ruff check .
uv run --no-sync ty check
uv run --no-sync python rust/scripts/test_package_release.py -v
cargo build --manifest-path rust/Cargo.toml -p sg-python
uv run --no-sync python \
  rust/bindings/sg-python/tests/run_upstream_pytest.py -q -p no:cacheprovider
uv run --isolated --no-project --python 3.12 --with maturin==1.17.3 \
  maturin build --profile dist --out dist
```

On WSL, run the same commands inside the Ubuntu distribution. On macOS, run
them in an arm64 terminal. For Kiri ARM64, register ARM64 binfmt support once,
start a disposable Debian 12 aarch64 container, copy the repository into it,
and run the same commands inside the container. The verification container
used for this record was removed after verification and is not part of the
product.

The C/C++ verification compiles `header_smoke.c` as C11 and
`header_smoke.cpp` as C++17 against the public headers, links the built
`sg-ffi` library, and expects both processes to exit `0`.

The optimization pass was verified on the same matrix. The OpenDRIVE fast path
uses indexed road adjacency, XOSC fragments no longer parse rendered children,
validation avoids unnecessary sanitization copies, Python snapshots are
revision-cached, and `write_xml(prettyprint=True)` is covered by a native
four-space-formatting and CDATA smoke. CLI validation shares one streaming
header pass with the engine, feeds the validator from memory, and adds
`validate-many` to amortize process startup and the compiled schema cache.
`cargo bench -p sg-engine --bench performance` is the lightweight regression
command.

## Automated CI and release boundary

`.github/workflows/ci.yml` uses `setup-uv` and runs Rust formatting, Clippy,
Ruff format/lint, ty, Rust tests, and the Python compatibility suite natively
on Windows x86_64, Linux x86_64, Linux ARM64, and macOS arm64 without uploading
release artifacts. `.github/workflows/release.yml` runs only for a `v*` tag or
manual `publish_release=true`, uses uv for Python/maturin steps, builds
versioned wheels and CLI/FFI archives, smoke-tests the packaged CLI, and
assembles the Skill archives, `sg-engine` crate, and `SHA256SUMS`. A `v*` tag
creates or updates the GitHub Release. This record plus CI proves local
artifacts and the release layout; PyPI publication remains opt-in through
repository-side Trusted Publishing configuration, and signed
installers/notarization are not claimed.
