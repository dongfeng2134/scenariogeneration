# Handoff

Checkpoints 1–5 are complete. Python, Rust, and C/C++ remain independent front
doors over one Rust engine.

## Implemented

- compatibility profiles, structured errors and warnings;
- XOSC FileHeader/Properties/License;
- Parameter/Variable declarations and constraints;
- entity foundations: NumericValue, Axle/Axles, ObjectType, EntityRef, Entity;
- geometry and catalog entities:
  - Center/Dimensions/BoundingBox;
  - Pedestrian, MiscObject, Vehicle;
  - DynamicsConstraints, HitchCoupler;
  - CatalogReference, ParameterAssignment, Controller, ControllerType;
  - ExternalObjectReference, ScenarioObject, Entities;
- C ABI v1.3 can parse/serialize the new fragments and retains explicit handle,
  byte, warning, and error ownership;
- PyO3 compatibility classes cover all implemented models, ElementTree
  conversion, exception mapping, and binding-local VersionBase state.

## Verification

- `cargo test --workspace`: 52 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke tests: passed;
- Python differential checks against the original package: passed for entity
  models and Entities;
- C/C++ smoke sources: passed Clang syntax checks;
- C ABI v1.3 dynamic library: passed runtime checks.

## Open issues

- C ABI can parse/serialize the newest entity fragments but does not yet expose
  direct authoring functions for every model.
- Python still lacks direct legacy mutation of every public attribute and
  class-level `VersionBase.version_*` attribute emulation.
- Maturin wheel packaging and cross-platform CI are not configured yet.
- Catalog file I/O and the full Scenario/Storyboard/action/trigger/position
  graph remain to be migrated.

## Next wave

Implement `Catalog`, `RoadNetwork`, and the remaining core Scenario container
types, then proceed through Storyboard, Actions, Triggers, and Positions until
the XOSC graph can round-trip complete `.xosc` documents.
