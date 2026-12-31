# Distribution and installation

`rust/Cargo.toml`'s `[workspace.package] version` is the single version source
for every product artifact; `pyproject.toml` uses Maturin's
`dynamic = ["version"]`. A release tag such as `v1.0.0` builds and verifies:

- Python `cp39-abi3` wheels for Windows x64, Linux x64, Linux ARM64, and
  macOS arm64;
- CLI archives for the same four targets;
- C/C++ FFI archives containing the shared library and public headers;
- a source `.crate` for `sg-engine`;
- standalone Agent Skill archives;
- `SHA256SUMS` covering every published file.

Native binaries are not portable across operating systems or CPU
architectures. Download the artifact for the target system. Python wheels are
compatible across CPython 3.9 and newer on one platform, not across platforms.

## Python

If your organization controls the PyPI project or publishes this build to an
internal package index under the `scenariogeneration` name:

```powershell
pip install scenariogeneration
# or, with uv:
uv pip install scenariogeneration
```

Otherwise, distribute the GitHub Release assets directly and install the
matching wheel:

```powershell
pip install scenariogeneration-1.0.0-cp39-abi3-win_amd64.whl
```

Supported wheel tags:

- `win_amd64`
- `manylinux_2_35_x86_64`
- `manylinux_2_35_aarch64`
- `macosx_11_0_arm64`

The Linux wheels require glibc 2.35 or newer. The macOS wheel requires macOS
11 or newer on Apple Silicon. The wheels contain only the native extension and
metadata; no Python implementation files or external XSD files are needed.

## CLI

Extract the CLI archive for the current platform and place its `bin/`
directory on `PATH`:

```text
scenariogeneration-cli-1.0.0-win-x86_64.zip
scenariogeneration-cli-1.0.0-linux-x86_64.tar.gz
scenariogeneration-cli-1.0.0-linux-aarch64.tar.gz
scenariogeneration-cli-1.0.0-macos-arm64.tar.gz
```

On Linux and macOS:

```bash
tar -xzf scenariogeneration-cli-1.0.0-linux-x86_64.tar.gz
export PATH="$PWD/scenariogeneration-cli-1.0.0-linux-x86_64/bin:$PATH"
scenariogeneration version --json
```

On Windows, extract the zip and add the `bin` directory to `PATH`.

## Agent Skill

The Skill is installed in the agent's standard skills directory. The CLI
contains the runtime Skill files and provides the shortest installation path:

```powershell
scenariogeneration skill install --agent codex
```

Other forms:

```powershell
scenariogeneration skill install --agent claude
scenariogeneration skill install --agent all
scenariogeneration skill install --dest C:\path\to\skills\scenariogeneration
scenariogeneration skill install --agent codex --force
```

Default destinations:

- Codex: `$CODEX_HOME/skills/scenariogeneration`, or
  `~/.codex/skills/scenariogeneration` when `CODEX_HOME` is unset.
- Claude: `$CLAUDE_CONFIG_DIR/skills/scenariogeneration`, or
  `~/.claude/skills/scenariogeneration` when `CLAUDE_CONFIG_DIR` is unset.

Without `--force`, an existing installation is left untouched and the command
fails clearly. With `--force`, the managed `SKILL.md` and `references/` files
are updated. An installed or updated Skill is available on the next agent
turn.

The standalone `scenariogeneration-skill-1.0.0.zip` and `.tar.gz` archives
contain a top-level `scenariogeneration/` directory. Extract that directory
into `~/.codex/skills`, `~/.claude/skills`, or the corresponding configured
skills directory when the CLI is not installed.

Codex users who have the built-in `skill-installer` can also install directly
from GitHub:

```powershell
$codexHome = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $env:USERPROFILE ".codex" }
python "$codexHome\skills\.system\skill-installer\scripts\install-skill-from-github.py" `
  --url https://github.com/dongfeng2134/scenariogeneration/tree/Rust/skills/scenariogeneration
```

## C and C++

Each FFI archive contains:

```text
scenariogeneration-ffi-1.0.0-<platform>/
  include/sg/sg.h
  include/sg/sg.hpp
  lib/...
  LICENSE
  README.md
  VERSION
```

Library names by target:

- Windows x64: `lib/sg_ffi.dll` and the import library
  `lib/sg_ffi.dll.lib`
- Linux x64 / ARM64: `lib/libsg_ffi.so`
- macOS arm64: `lib/libsg_ffi.dylib`

On Windows, link `sg_ffi.dll.lib` and place `sg_ffi.dll` beside the application
executable or on `PATH`. On Linux and macOS, compile with `-Iinclude` and link
with `-Llib -lsg_ffi`, using the appropriate runtime library path for
deployment. The public ABI version is `1.4` and is independent of the package
version.

## Rust

`sg-engine-1.0.0.crate` is the self-contained Rust source package with its
embedded XSD files. Use it through a registry, vendored source, or the
repository:

```toml
sg-engine = { git = "https://github.com/dongfeng2134/scenariogeneration", branch = "Rust" }
```

After publication to a Cargo registry, consumers can depend on the matching
`sg-engine = "1.0.0"` release.

## Verification

Every published file is listed in `SHA256SUMS`. Verify downloads before
installing:

```bash
sha256sum -c SHA256SUMS
```

On Windows, compute `Get-FileHash -Algorithm SHA256 <file>` and compare it
with the matching line in `SHA256SUMS`.

The repository CI runs Rust formatting, Clippy, Rust tests, Ruff formatting
and lint, ty type checks, the Python compatibility suite on all four targets,
native CLI smoke tests, archive layout checks, and isolated wheel imports
before publishing.
