"""Run upstream tests against the Rust extension without Python fallback."""

from __future__ import annotations

import importlib.machinery
import importlib.util
import pathlib
import sys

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
    if spec is None:
        raise RuntimeError(f"cannot create module spec for {library}")
    module = importlib.util.module_from_spec(spec)
    sys.modules["scenariogeneration"] = module
    loader.exec_module(module)
    return module


def install_compatibility_aliases(extension):
    sys.modules["scenariogeneration"] = extension


if __name__ == "__main__":
    extension = load_extension()
    install_compatibility_aliases(extension)
    tests_dir = pathlib.Path(__file__).resolve().parent
    workspace = pathlib.Path(__file__).resolve().parents[4]
    sys.path.insert(0, str(workspace))
    sys.path.insert(0, str(tests_dir))
    raise SystemExit(pytest.main([*sys.argv[1:], str(tests_dir / "upstream")]))
