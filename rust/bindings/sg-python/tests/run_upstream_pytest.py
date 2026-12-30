"""Run upstream tests against the Rust extension without Python fallback."""

from __future__ import annotations

import importlib.machinery
import importlib.util
import pathlib
import sys
import types

import pytest


def load_extension():
    rust_dir = pathlib.Path(__file__).resolve().parents[3]
    if sys.platform == "win32":
        library = rust_dir / "target" / "debug" / "scenariogeneration.dll"
    elif sys.platform == "darwin":
        library = rust_dir / "target" / "debug" / "libscenariogeneration.dylib"
    else:
        library = rust_dir / "target" / "debug" / "libscenariogeneration.so"

    loader = importlib.machinery.ExtensionFileLoader(
        "scenariogeneration", str(library)
    )
    spec = importlib.util.spec_from_file_location(
        "scenariogeneration", str(library), loader=loader
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules["scenariogeneration"] = module
    loader.exec_module(module)
    return module


def install_compatibility_aliases(extension):
    sys.modules["scenariogeneration"] = extension


if __name__ == "__main__":
    extension = load_extension()
    install_compatibility_aliases(extension)
    workspace = pathlib.Path(__file__).resolve().parents[4]
    sys.path.insert(0, str(workspace))
    pytest_args = list(sys.argv[1:])
    if not any(
        value == "tests" or value.startswith("tests/") for value in pytest_args
    ):
        pytest_args.append("tests")
    raise SystemExit(pytest.main(pytest_args))
