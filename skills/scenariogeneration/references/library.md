# Library authoring reference

Use the library when a task cannot be expressed by the bounded CLI commands.
The engine owns XML ordering, version gates, warnings, and formatting.

## Python

```python
from scenariogeneration import xodr

road = xodr.create_road(xodr.Line(100.0), 1, 2, 2)
odr = xodr.OpenDrive("demo")
odr.add_road(road)
odr.adjust_roads_and_lanes()
odr.write_xml("demo.xodr")
```

`write_xml()` defaults to `prettyprint=True` and writes four-space indented XML
with an XML declaration so generated files remain readable. Pass
`prettyprint=False` only when compact output is explicitly wanted.

Use `scenariogeneration.xosc` for scenario objects and
`scenariogeneration.ScenarioGenerator` for parametric generation.
The compatibility fixtures under `rust/bindings/sg-python/tests/examples/`
exercise junctions, actions, triggers, catalogs, and generator permutations
against the native extension.

## Rust

```rust
use sg_engine::xodr::{
    LaneSide, Line, OpenDrive, create_road, std_roadmark_solid,
};

let mut odr = OpenDrive::new("demo", "1", "9", None::<String>);
let road = create_road(
    Line::new(100.0),
    1,
    LaneSide::Constant(2),
    LaneSide::Constant(2),
    -1,
    Some(std_roadmark_solid()),
    3.0,
    None,
)?;
odr.add_road(road)?;
odr.adjust_roads_and_lanes()?;
let xml = odr.to_element()?.to_xml()?;
assert!(sg_engine::xodr::validate_schema_xml(&xml)?);
```

Use `sg_engine::xosc` for OpenSCENARIO and
`sg_engine::scenario_generator` for generation workflows. Run:

```powershell
cargo test --manifest-path rust/Cargo.toml -p sg-engine
```

## C and C++

- C: `rust/bindings/sg-ffi/include/sg/sg.h`
- C++: `rust/bindings/sg-ffi/include/sg/sg.hpp`
- ABI version: v1.4 (`SG_STATUS_OK`, opaque handles, explicit release)

The C ABI is intentionally capability-oriented rather than a mirror of every
Python class. Use `sg_xosc_validate_schema` and `sg_xodr_validate_schema` for
validation, and `sg_open_drive_*` for the documented OpenDRIVE authoring
operations.
