# CLI reference

Run commands from the repository root after:

```powershell
cargo build --manifest-path rust/Cargo.toml -p sg-cli
```

The binary is `rust/target/debug/scenariogeneration` (add `.exe` on Windows).

## `validate`

```text
scenariogeneration validate <INPUT> [--kind auto|xosc|xodr] [--json]
```

- `<INPUT>` may be a path or `-` for stdin.
- `--kind auto` detects `OpenSCENARIO` or `OpenDRIVE` from the root element.
- Schema validation uses the embedded OpenSCENARIO 1.0/1.1/1.2/1.3.1/1.4
  and OpenDRIVE 1.8/1.9 schemas.
- Exit `0` means valid, `1` means schema-invalid, and `2` means an I/O, XML
  parse, usage, or engine failure.

JSON success shape:

```json
{
  "kind": "xosc",
  "standard": "OpenSCENARIO",
  "version": "1.4",
  "revision": { "major": "1", "minor": "4" },
  "valid": true,
  "error": null
}
```

`path` is also included. An invalid document sets `valid` to `false` and
provides a non-null `error`. Single-file JSON does not include `exit_code`;
use the process exit status or `validate-many` when per-file codes are needed.

## `validate-many`

```text
scenariogeneration validate-many <INPUT>... [--kind auto|xosc|xodr] [--json]
```

- Validates every file path in one process, reusing the process and compiled
  schema cache.
- Continues after per-file failures instead of stopping at the first error.
- `--json` prints one array. Each item has the same fields as `validate` plus
  an integer `exit_code`.
- The process exit code is the highest per-file code: `0` when every file is
  valid, `1` when any file is schema/version/root invalid, and `2` when any
  file has an I/O, XML parse, usage, or fatal engine failure.
- Use `validate` for one file or stdin; use `validate-many` for CI and agent
  workflows that validate multiple files. Launching `validate` once per file
  pays OS process startup and schema initialization on every invocation.

Example:

```powershell
scenariogeneration validate-many road.xodr scenario.xosc --json
```

## `inspect`

```text
scenariogeneration inspect <INPUT> [--json]
```

`inspect` parses XML and reports the root, format, revision, byte size, and
counts of direct top-level child elements. It is fast and does not run the
XSD validator; use `validate` for conformance.

JSON fields:

- `kind`: `xosc`, `xodr`, or `unknown`;
- `standard`: `OpenSCENARIO`, `OpenDRIVE`, or `null`;
- `version`, `revision`;
- `root`, `size_bytes`;
- `top_level`: ordered `{ "name", "count" }` entries.

## `format`

```text
scenariogeneration format <INPUT>
  [--output <PATH> | --in-place]
  [--compact] [--no-declaration] [--check]
```

- Default output is four-space pretty XML with an XML declaration.
- `--compact` emits compact XML.
- `--no-declaration` omits the declaration.
- `--output -` prints to stdout.
- `--check` writes nothing and exits `1` when formatting would change the file.
- `--in-place` and stdin (`-`) are not compatible.

`format` changes XML presentation only. Run `validate` after formatting if the
file is being prepared for release or review.

## `xodr straight-road`

```text
scenariogeneration xodr straight-road
  --name <NAME> --id <INT> --length <FLOAT>
  [--left-lanes <INT>] [--right-lanes <INT>]
  [--lane-width <FLOAT>] [--output <PATH>] [--compact]
```

Creates one adjustable straight road, adjusts its plan view/lane layout,
serializes OpenDRIVE 1.9, and validates the result against the embedded
OpenDRIVE schema before writing. If `--output` is omitted, XML goes to stdout.

## `version`

```text
scenariogeneration version [--json]
```

Reports CLI/engine version, supported standards, and top-level commands.

## `skill install`

```text
scenariogeneration skill install
  [--agent codex|claude|all] [--dest <DIR>] [--force]
```

- Installs or updates the bundled `scenariogeneration` Agent Skill.
- Default `--agent codex` writes to `$CODEX_HOME/skills/scenariogeneration`,
  or `~/.codex/skills/scenariogeneration` when `CODEX_HOME` is unset.
- `--agent claude` writes to `$CLAUDE_CONFIG_DIR/skills/scenariogeneration`,
  or `~/.claude/skills/scenariogeneration` when `CLAUDE_CONFIG_DIR` is unset.
- `--agent all` installs for both agents; `--dest <DIR>` installs the managed
  files into an explicit skill directory.
- Existing installations are not overwritten unless `--force` is passed.
- An installed or updated Skill becomes available on the next agent turn.
