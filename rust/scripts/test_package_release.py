#!/usr/bin/env python3
"""Tests for the release packaging helper."""

from __future__ import annotations

import hashlib
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

import package_release


class PackageReleaseTests(unittest.TestCase):
    def test_project_version_uses_cargo_single_source(self) -> None:
        self.assertRegex(package_release.project_version(), r"^\d+\.\d+\.\d+$")

    def test_windows_archives(self) -> None:
        version = package_release.project_version()
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            build = root / "build"
            output = root / "dist"
            build.mkdir()
            (build / "scenariogeneration.exe").write_bytes(b"cli")
            (build / "sg_ffi.dll").write_bytes(b"dll")
            (build / "sg_ffi.dll.lib").write_bytes(b"lib")

            cli_archive, ffi_archive = package_release.package_platform(
                "win-x86_64", build, output, version
            )
            with zipfile.ZipFile(cli_archive) as archive:
                names = set(archive.namelist())
                stem = f"scenariogeneration-cli-{version}-win-x86_64"
                self.assertIn(f"{stem}/bin/scenariogeneration.exe", names)
                self.assertIn(f"{stem}/README.md", names)
                self.assertEqual(
                    archive.read(f"{stem}/VERSION"), f"{version}\n".encode()
                )
            with zipfile.ZipFile(ffi_archive) as archive:
                names = set(archive.namelist())
                stem = f"scenariogeneration-ffi-{version}-win-x86_64"
                self.assertIn(f"{stem}/include/sg/sg.h", names)
                self.assertIn(f"{stem}/lib/sg_ffi.dll", names)
                self.assertIn(f"{stem}/lib/sg_ffi.dll.lib", names)

    def test_linux_archive_preserves_executable_mode(self) -> None:
        version = package_release.project_version()
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            build = root / "build"
            output = root / "dist"
            build.mkdir()
            (build / "scenariogeneration").write_bytes(b"cli")
            (build / "libsg_ffi.so").write_bytes(b"so")

            cli_archive, ffi_archive = package_release.package_platform(
                "linux-aarch64", build, output, version
            )
            with tarfile.open(cli_archive, "r:gz") as archive:
                member = archive.getmember(
                    f"scenariogeneration-cli-{version}-linux-aarch64/bin/scenariogeneration"
                )
                self.assertEqual(member.mode & 0o777, 0o755)
            with tarfile.open(ffi_archive, "r:gz") as archive:
                names = set(archive.getnames())
                stem = f"scenariogeneration-ffi-{version}-linux-aarch64"
                self.assertIn(f"{stem}/include/sg/sg.hpp", names)
                self.assertIn(f"{stem}/lib/libsg_ffi.so", names)

    def test_skill_archives_and_checksums(self) -> None:
        version = package_release.project_version()
        with tempfile.TemporaryDirectory() as temporary:
            output = Path(temporary) / "dist"
            zip_path, tar_path = package_release.package_skill(output, version)
            with zipfile.ZipFile(zip_path) as archive:
                names = set(archive.namelist())
                self.assertIn("scenariogeneration/SKILL.md", names)
                self.assertIn("scenariogeneration/references/cli.md", names)
            with tarfile.open(tar_path, "r:gz") as archive:
                names = set(archive.getnames())
                self.assertIn("scenariogeneration/SKILL.md", names)
                self.assertIn(
                    "scenariogeneration/references/library.md", names
                )

            checksum_path = package_release.write_checksums(output)
            lines = checksum_path.read_text(encoding="utf-8").splitlines()
            names = {line.split("  ", 1)[1] for line in lines}
            self.assertEqual(
                names,
                {
                    f"scenariogeneration-skill-{version}.tar.gz",
                    f"scenariogeneration-skill-{version}.zip",
                },
            )
            digest = hashlib.sha256(zip_path.read_bytes()).hexdigest()
            self.assertIn(f"{digest}  {zip_path.name}", lines)


if __name__ == "__main__":
    unittest.main()
