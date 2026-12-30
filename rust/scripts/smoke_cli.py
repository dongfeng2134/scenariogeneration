#!/usr/bin/env python3
"""Smoke-test a packaged scenariogeneration CLI on the current platform."""

from __future__ import annotations

import argparse
import json
import subprocess
import tempfile
from pathlib import Path
from typing import Optional, Sequence

import package_release


def _run(
    cli: Path, args: Sequence[str], expected: int = 0
) -> subprocess.CompletedProcess:
    result = subprocess.run(
        [str(cli), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode != expected:
        raise RuntimeError(
            f"{cli} {' '.join(args)} exited {result.returncode}, expected {expected}\n"
            f"stdout:\n{result.stdout}\nstderr:\n{result.stderr}"
        )
    return result


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--platform", choices=package_release.PLATFORMS, required=True
    )
    parser.add_argument("--build-dir", default="rust/target/dist")
    args = parser.parse_args(argv)
    cli_name, _, _ = package_release._platform_files(args.platform)
    cli = Path(args.build_dir).resolve() / cli_name
    if not cli.is_file():
        raise SystemExit(f"CLI binary is missing: {cli}")

    version = json.loads(_run(cli, ["version", "--json"]).stdout)
    expected_version = package_release.project_version()
    if version["version"] != expected_version:
        raise SystemExit(
            f"CLI version {version['version']} does not match {expected_version}"
        )
    for command in ("validate-many", "skill install"):
        if command not in version["commands"]:
            raise SystemExit(f"CLI command inventory is missing {command!r}")

    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)
        road1 = root / "road1.xodr"
        road2 = root / "road2.xodr"
        for number, road in enumerate((road1, road2), start=1):
            _run(
                cli,
                [
                    "xodr",
                    "straight-road",
                    "--name",
                    f"smoke-{number}",
                    "--id",
                    str(number),
                    "--length",
                    "10",
                    "--output",
                    str(road),
                ],
            )
        batch = json.loads(
            _run(
                cli,
                [
                    "validate-many",
                    str(road1),
                    str(road2),
                    "--kind",
                    "xodr",
                    "--json",
                ],
            ).stdout
        )
        if len(batch) != 2 or not all(
            item["valid"] and item["exit_code"] == 0 for item in batch
        ):
            raise SystemExit(f"unexpected validate-many result: {batch!r}")
        inspected = json.loads(
            _run(cli, ["inspect", str(road1), "--json"]).stdout
        )
        if inspected["kind"] != "xodr":
            raise SystemExit(f"unexpected inspect result: {inspected!r}")
        _run(cli, ["format", str(road1), "--check"])

        skill_dir = root / "skill"
        _run(cli, ["skill", "install", "--dest", str(skill_dir)])
        for relative in (
            "SKILL.md",
            "references/cli.md",
            "references/library.md",
        ):
            if not (skill_dir / relative).is_file():
                raise SystemExit(f"installed skill is missing {relative}")
        _run(cli, ["skill", "install", "--dest", str(skill_dir)], expected=2)
        _run(cli, ["skill", "install", "--dest", str(skill_dir), "--force"])

    print(f"CLI smoke passed: {cli} (version {expected_version})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
