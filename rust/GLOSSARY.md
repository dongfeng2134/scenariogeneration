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
- **Document handle**: An opaque C ABI handle owning one engine document. It is
  released through the matching `sg_document_release` function.
