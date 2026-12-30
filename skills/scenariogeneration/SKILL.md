---
name: scenariogeneration
description: Use this skill for tasks that create, inspect, format, validate, review, or fix OpenSCENARIO (.xosc) or OpenDRIVE (.xodr) files, and for implementing against scenariogeneration's Rust, Python, or C/C++ APIs. Trigger it even when the user does not name the project if the work needs standards-compliant scenario or road XML, schema validation, road-network generation, or a ScenarioGenerator workflow.
---

# scenariogeneration

Use the shared Rust engine instead of hand-writing XML. The repository provides
three equivalent entry points over the same domain core:

- `scenariogeneration` CLI for deterministic file operations;
- `sg-engine` Rust API for application code;
- Python `scenariogeneration` and C/C++ `sg-ffi` bindings.

The embedded XSD schemas are the validation source of truth. Do not weaken or
replace schema validation with regular expressions or ad-hoc checks.

## Install or update

When the `scenariogeneration` CLI is already installed, install this Skill
with one command:

```powershell
scenariogeneration skill install --agent codex
```

Use `--agent claude`, `--agent all`, or `--dest <DIR>` for another target.
Re-running with `--force` updates the managed Skill files. Codex installs to
`$CODEX_HOME/skills/scenariogeneration` (`~/.codex/skills/...` by default);
Claude installs to `$CLAUDE_CONFIG_DIR/skills/scenariogeneration`
(`~/.claude/skills/...` by default). An installed Skill becomes available on
the next agent turn.

From a repository checkout, install the CLI first:

```powershell
cargo install --path rust/crates/sg-cli --locked
scenariogeneration skill install --agent codex
```

Release archives provide the same Skill separately as
`scenariogeneration-skill-<version>.zip` / `.tar.gz`; extract its
`scenariogeneration/` directory into the agent's skills directory when the CLI
is not installed.

## Choose the right surface

1. **Inspect, validate, or format existing files:** use the CLI.
2. **Create a small straight OpenDRIVE road:** use
   `scenariogeneration xodr straight-road`.
3. **Create or edit complex scenarios, junctions, signals, triggers, or
   ScenarioGenerator workflows:** use the Python or Rust library API. The CLI
   intentionally does not invent a configuration DSL for the full object graph.
4. **Embed in a C/C++ application:** use the stable C ABI v1.4 in
   `rust/bindings/sg-ffi/include/sg/sg.h` or the RAII wrapper `sg.hpp`.

Build the CLI from the repository root when it is not already installed:

```powershell
cargo install --path rust/crates/sg-cli --locked
```

For repository-local testing, the debug executable is
`rust/target/debug/scenariogeneration` (`.exe` on Windows).

## CLI workflow

Set `SCG` to the executable path, then inspect and validate before changing a
file:

```powershell
$SCG inspect input.xosc --json
$SCG validate input.xosc --kind xosc --json
$SCG format input.xosc --check
$SCG format input.xosc --in-place
$SCG validate input.xosc --kind xosc --json
```

For more than one file, validate them in a single process:

```powershell
$SCG validate-many road.xodr scenario.xosc --json
```

Agents and CI should batch file validation with `validate-many` instead of
spawning `validate` in a loop. The batch JSON is an array whose items contain
the normal validation fields plus per-file `exit_code`; the overall process
exit code is the highest item code. Use single-file `validate` for one input
or stdin.

Exit codes are deterministic:

- `0`: all selected inputs are valid, formatted, or the command succeeded;
- `1`: any input is schema-invalid/version-invalid or `--check` found
  formatting differences;
- `2`: any I/O, XML parse, usage, or fatal engine error occurred.

For scripts and agents, prefer `--json` where supported and branch on the
exit code plus the `valid` field (or each batch item's `exit_code`). Read
[references/cli.md](references/cli.md) when exact arguments, JSON fields, or
stdin behavior matter.

## Minimal OpenDRIVE generation

Create a self-contained, schema-valid straight road:

```powershell
$SCG xodr straight-road `
  --name demo --id 1 --length 100 `
  --left-lanes 1 --right-lanes 1 --lane-width 3.0 `
  --output demo.xodr
$SCG validate demo.xodr --kind xodr --json
```

This command is intentionally explicit and bounded. Use the library API for
multiple roads, junctions, lane definitions, signals, objects, or scenario
graphs.

## Library and version guidance

- OpenSCENARIO revisions are selected with `revMinor`: 1.0, 1.1, 1.2, 1.3.1
  (written as revMinor `3`), and 1.4.
- OpenDRIVE supports 1.8 and 1.9.
- Python code imports `scenariogeneration`, including `xodr`, `xosc`, and
  `ScenarioGenerator`.
- Rust code uses `sg_engine::xodr`, `sg_engine::xosc`, and
  `sg_engine::scenario_generator`.
- When authoring with the library, serialize through the engine and then
  validate the resulting XML. Read [references/library.md](references/library.md)
  for concise examples and test commands.

Do not delete, bypass, or rewrite validation failures to make a command exit
zero. Report the failing file and actionable error; if a schema/version gate
rejects a feature, change the model or target standard version explicitly.
