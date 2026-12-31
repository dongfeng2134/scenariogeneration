#!/usr/bin/env python3
"""Build platform release archives and checksums for scenariogeneration."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import os
import re
import shutil
import sys
import tarfile
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import List, Optional, Sequence, Tuple

REPO_ROOT = Path(__file__).resolve().parents[2]
RUST_ROOT = REPO_ROOT / "rust"
SKILL_ROOT = REPO_ROOT / "skills" / "scenariogeneration"
RELEASE_README = RUST_ROOT / "RELEASE.md"
LICENSE = REPO_ROOT / "LICENSE"
PLATFORMS = ("win-x86_64", "linux-x86_64", "linux-aarch64", "macos-arm64")


@dataclass(frozen=True)
class ArchiveEntry:
    name: str
    source: Optional[Path] = None
    content: Optional[bytes] = None
    mode: int = 0o644


def _section_value(path: Path, section: str, key: str) -> str:
    in_section = False
    pattern = re.compile(rf"^{re.escape(key)}\s*=\s*\"([^\"]+)\"\s*$")
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if line.startswith("[") and line.endswith("]"):
            in_section = line == f"[{section}]"
            continue
        if not in_section:
            continue
        match = pattern.match(line)
        if match:
            return match.group(1)
    raise ValueError(f"{path}: missing [{section}] {key}")


def _validate_dynamic_pyproject_version(path: Path) -> None:
    in_project = False
    has_dynamic_version = False
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if line.startswith("[") and line.endswith("]"):
            in_project = line == "[project]"
            continue
        if not in_project:
            continue
        if re.match(r"^version\s*=", line):
            raise ValueError(
                f"{path}: [project] must not declare a static version; "
                'use dynamic = ["version"]'
            )
        if re.match(r"^dynamic\s*=\s*\[\s*[\"']version[\"']\s*\]\s*$", line):
            has_dynamic_version = True
    if not has_dynamic_version:
        raise ValueError(
            f'{path}: [project] must declare dynamic = ["version"]'
        )


def project_version() -> str:
    _validate_dynamic_pyproject_version(REPO_ROOT / "pyproject.toml")
    return _section_value(
        RUST_ROOT / "Cargo.toml", "workspace.package", "version"
    )


def _entry_bytes(entry: ArchiveEntry) -> bytes:
    if entry.content is not None:
        return entry.content
    if entry.source is None:
        raise ValueError(f"archive entry {entry.name!r} has no source")
    if not entry.source.is_file():
        raise ValueError(f"required file is missing: {entry.source}")
    return entry.source.read_bytes()


def _write_zip(path: Path, entries: Sequence[ArchiveEntry]) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    try:
        with zipfile.ZipFile(
            temporary, "w", compression=zipfile.ZIP_DEFLATED
        ) as archive:
            for entry in entries:
                info = zipfile.ZipInfo(
                    entry.name, date_time=(1980, 1, 1, 0, 0, 0)
                )
                info.compress_type = zipfile.ZIP_DEFLATED
                info.create_system = 3
                info.external_attr = (entry.mode & 0xFFFF) << 16
                archive.writestr(
                    info,
                    _entry_bytes(entry),
                    compress_type=zipfile.ZIP_DEFLATED,
                    compresslevel=9,
                )
        os.replace(temporary, path)
    finally:
        if temporary.exists():
            temporary.unlink()


def _write_tar_gz(path: Path, entries: Sequence[ArchiveEntry]) -> None:
    temporary = path.with_name(f".{path.name}.tmp")
    try:
        with temporary.open("wb") as raw:
            with gzip.GzipFile(
                filename="", mode="wb", fileobj=raw, mtime=0
            ) as compressed:
                with tarfile.open(fileobj=compressed, mode="w") as archive:
                    for entry in entries:
                        data = _entry_bytes(entry)
                        info = tarfile.TarInfo(entry.name)
                        info.size = len(data)
                        info.mode = entry.mode
                        info.mtime = 0
                        info.uid = 0
                        info.gid = 0
                        info.uname = ""
                        info.gname = ""
                        archive.addfile(info, io.BytesIO(data))
        os.replace(temporary, path)
    finally:
        if temporary.exists():
            temporary.unlink()


def _write_archive(path: Path, entries: Sequence[ArchiveEntry]) -> None:
    if path.suffix == ".zip":
        _write_zip(path, entries)
    else:
        _write_tar_gz(path, entries)


def _platform_files(platform: str) -> Tuple[str, str, List[str]]:
    if platform == "win-x86_64":
        return (
            "scenariogeneration.exe",
            ".zip",
            ["sg_ffi.dll", "sg_ffi.dll.lib"],
        )
    if platform in ("linux-x86_64", "linux-aarch64"):
        return "scenariogeneration", ".tar.gz", ["libsg_ffi.so"]
    if platform == "macos-arm64":
        return "scenariogeneration", ".tar.gz", ["libsg_ffi.dylib"]
    raise ValueError(f"unsupported platform: {platform}")


def package_platform(
    platform: str,
    build_dir: Path,
    output_dir: Path,
    version: str,
) -> List[Path]:
    cli_name, suffix, ffi_libraries = _platform_files(platform)
    cli_source = build_dir / cli_name
    version_file = f"{version}\n".encode("utf-8")
    output_dir.mkdir(parents=True, exist_ok=True)

    cli_stem = f"scenariogeneration-cli-{version}-{platform}"
    cli_archive = output_dir / f"{cli_stem}{suffix}"
    cli_entries = [
        ArchiveEntry(
            f"{cli_stem}/bin/{cli_name}", source=cli_source, mode=0o755
        ),
        ArchiveEntry(f"{cli_stem}/README.md", source=RELEASE_README),
        ArchiveEntry(f"{cli_stem}/LICENSE", source=LICENSE),
        ArchiveEntry(f"{cli_stem}/VERSION", content=version_file),
    ]
    _write_archive(cli_archive, cli_entries)

    ffi_stem = f"scenariogeneration-ffi-{version}-{platform}"
    ffi_archive = output_dir / f"{ffi_stem}{suffix}"
    ffi_entries = [
        ArchiveEntry(
            f"{ffi_stem}/include/sg/sg.h",
            source=RUST_ROOT
            / "bindings"
            / "sg-ffi"
            / "include"
            / "sg"
            / "sg.h",
        ),
        ArchiveEntry(
            f"{ffi_stem}/include/sg/sg.hpp",
            source=RUST_ROOT
            / "bindings"
            / "sg-ffi"
            / "include"
            / "sg"
            / "sg.hpp",
        ),
    ]
    ffi_entries.extend(
        ArchiveEntry(f"{ffi_stem}/lib/{name}", source=build_dir / name)
        for name in ffi_libraries
    )
    ffi_entries.extend(
        [
            ArchiveEntry(f"{ffi_stem}/README.md", source=RELEASE_README),
            ArchiveEntry(f"{ffi_stem}/LICENSE", source=LICENSE),
            ArchiveEntry(f"{ffi_stem}/VERSION", content=version_file),
        ]
    )
    _write_archive(ffi_archive, ffi_entries)
    return [cli_archive, ffi_archive]


def package_skill(output_dir: Path, version: str) -> List[Path]:
    if not (SKILL_ROOT / "SKILL.md").is_file():
        raise ValueError(f"skill source is missing: {SKILL_ROOT / 'SKILL.md'}")
    output_dir.mkdir(parents=True, exist_ok=True)
    entries = []
    for path in sorted(SKILL_ROOT.rglob("*")):
        if path.is_file():
            relative = path.relative_to(SKILL_ROOT).as_posix()
            entries.append(
                ArchiveEntry(f"scenariogeneration/{relative}", source=path)
            )
    if not entries:
        raise ValueError(f"skill source is empty: {SKILL_ROOT}")
    zip_path = output_dir / f"scenariogeneration-skill-{version}.zip"
    tar_path = output_dir / f"scenariogeneration-skill-{version}.tar.gz"
    _write_zip(zip_path, entries)
    _write_tar_gz(tar_path, entries)
    return [zip_path, tar_path]


def copy_crate(source: Path, output_dir: Path, version: str) -> Path:
    if not source.is_file():
        raise ValueError(f"required crate package is missing: {source}")
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / f"sg-engine-{version}.crate"
    shutil.copy2(source, destination)
    return destination


def write_checksums(output_dir: Path) -> Path:
    files = sorted(
        (
            path
            for path in output_dir.rglob("*")
            if path.is_file() and path.name != "SHA256SUMS"
        ),
        key=lambda path: path.relative_to(output_dir).as_posix(),
    )
    if not files:
        raise ValueError(f"no release files found in {output_dir}")
    checksum_path = output_dir / "SHA256SUMS"
    lines = []
    for path in files:
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        lines.append(f"{digest}  {path.relative_to(output_dir).as_posix()}")
    checksum_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return checksum_path


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Package scenariogeneration release artifacts."
    )
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser(
        "version", help="print and verify the shared project version"
    )

    package = commands.add_parser(
        "package", help="create CLI and FFI archives"
    )
    package.add_argument("--platform", choices=PLATFORMS, required=True)
    package.add_argument("--build-dir", default="rust/target/dist")
    package.add_argument("--output", default="dist")

    skill = commands.add_parser(
        "skill", help="create standalone skill archives"
    )
    skill.add_argument("--output", default="dist")

    crate = commands.add_parser(
        "crate", help="copy the packaged sg-engine crate"
    )
    crate.add_argument("--source", default=None)
    crate.add_argument("--output", default="dist")

    checksums = commands.add_parser("checksums", help="write SHA256SUMS")
    checksums.add_argument("--output", default="dist")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = _parser().parse_args(argv)
    try:
        version = project_version()
        if args.command == "version":
            print(version)
            return 0
        output_dir = Path(args.output).resolve()
        if args.command == "package":
            artifacts = package_platform(
                args.platform,
                Path(args.build_dir).resolve(),
                output_dir,
                version,
            )
        elif args.command == "skill":
            artifacts = package_skill(output_dir, version)
        elif args.command == "crate":
            source = (
                Path(args.source).resolve()
                if args.source
                else (
                    RUST_ROOT
                    / "target"
                    / "package"
                    / f"sg-engine-{version}.crate"
                ).resolve()
            )
            artifacts = [copy_crate(source, output_dir, version)]
        else:
            artifacts = [write_checksums(output_dir)]
        for artifact in artifacts:
            print(artifact)
        return 0
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
