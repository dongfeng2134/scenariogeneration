# Handoff

Checkpoints 1–6 are complete. Python, Rust, and C/C++ remain independent front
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
- catalog, timing, traffic and motion primitives:
  - Catalog, Orientation, TransitionDynamics, TimeReference;
  - TrafficSignalState, Phase, TrafficSignalController, TrafficDefinition;
  - every Position variant, Route/Trajectory references and shapes;
- C ABI v1.3 can parse/serialize the new fragments and retains explicit handle,
  byte, warning, and error ownership;
- PyO3 compatibility classes cover all implemented models, ElementTree
  conversion, exception mapping, and binding-local VersionBase state.

## Verification

- `cargo test --workspace`: 61 tests passed;
- `cargo clippy --workspace --all-targets -- -D warnings`: passed;
- `cargo fmt --all -- --check`: passed;
- Python smoke tests: passed;
- Python differential checks against the original package: passed for entity
  models, Entities, traffic models and the complete Position graph;
- C/C++ smoke sources: passed Clang syntax checks;
- C ABI v1.3 dynamic library: passed runtime checks.

## Open issues

- C ABI can parse/serialize the newest entity fragments but does not yet expose
  direct authoring functions for every model.
- Python still lacks direct legacy mutation of every public attribute and
  class-level `VersionBase.version_*` attribute emulation.
- Maturin wheel packaging and cross-platform CI are not configured yet.
- Catalog file I/O and the Scenario/Storyboard/action/trigger graph remain to
  be migrated.

## Next wave

Complete the XOSC actions/triggers/storyboard/scenario waves, remaining XOSC
utility and file-I/O types, then the OpenDRIVE engine and ScenarioGenerator.
