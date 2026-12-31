# Embedded validation schemas

This directory is the Rust crate's own copy of the XML Schemas used by
`sg-engine::xosc::validate_schema_xml` and
`sg-engine::xodr::validate_schema_xml`.

- OpenSCENARIO: 1.0, 1.1, 1.2, 1.3.1, and 1.4 core schemas.
- OpenDRIVE: 1.8 and 1.9 core schemas and their referenced include files.

The `.xsd` files are compiled into the Rust libraries with `include_str!`.
Validation therefore requires no Python package, no runtime schema files, and
no network access. Python compatibility tests read these Rust-owned schemas,
but the Rust build reads only files under this directory.
