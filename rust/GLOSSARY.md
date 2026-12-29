# Glossary

- **OpenSCENARIO document**: A versioned `.xosc` model whose root can represent
  a scenario, catalog, or parameter distribution.
- **FileHeader**: Metadata at the beginning of an OpenSCENARIO document.
  Rust type: `sg_engine::xosc::FileHeader`.
- **License**: Optional FileHeader metadata introduced in OpenSCENARIO 1.1.
  Rust type: `sg_engine::xosc::License`.
- **Properties**: Ordered name/value pairs and property file references.
  Rust types: `sg_engine::xosc::Properties` and
  `sg_engine::xosc::Property`.
- **CompatibilityProfile**: Engine-selected behavior profile. `Current` uses
  corrected semantics; `LegacyPython016` reproduces historical Python behavior.
- **ParameterType**: Version-aware OpenSCENARIO parameter type, including the
  `integer` to `int` transition at V1.2 and deprecation warning.
- **Rule**: Version-aware comparison operator used by `ValueConstraint`.
- **ValueConstraint**: One comparison rule/value pair for a parameter.
- **ValueConstraintGroup**: A non-empty group of `ValueConstraint` entries,
  introduced in OpenSCENARIO 1.1.
- **Parameter**: A named, typed parameter declaration with optional constraint
  groups.
- **ParameterDeclarations**: Ordered collection of `Parameter` declarations.
- **Variable**: A named, typed OpenSCENARIO variable introduced in V1.2.
- **VariableDeclarations**: Ordered collection of `Variable` declarations,
  introduced in OpenSCENARIO 1.2.
- **NumericValue**: A finite floating-point value, a `$`-expression, or the
  compatibility-only Python `None` representation.
- **ObjectType**: Version-aware entity selection type; `external` starts in
  OpenSCENARIO 1.1.
- **Axle**: Steering, wheel, track-width, and position attributes for one axle.
- **Axles**: Optional front axle, mandatory rear axle, and optional additional
  axles; a front axle is mandatory through OpenSCENARIO 1.2.
- **EntityRef**: Named reference to an entity.
- **Entity**: OpenSCENARIO `EntitySelection`, containing either `ByType`
  entries or `EntityRef` entries.
- **XMLStructureError**: Binding-facing exception for a missing mandatory XML
  child such as `Members` or `RearAxle`.
- **Document handle**: An opaque C ABI handle owning one engine document. It is
  released through the matching `sg_document_release` function.
