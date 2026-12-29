import datetime as dt
import importlib.machinery
import importlib.util
import pathlib
import sys
import xml.etree.ElementTree as ET


def load_extension():
    rust_dir = pathlib.Path(__file__).resolve().parents[3]
    if sys.platform == "win32":
        library = rust_dir / "target" / "debug" / "sg_python.dll"
    elif sys.platform == "darwin":
        library = rust_dir / "target" / "debug" / "libsg_python.dylib"
    else:
        library = rust_dir / "target" / "debug" / "libsg_python.so"

    loader = importlib.machinery.ExtensionFileLoader("sg_python", str(library))
    spec = importlib.util.spec_from_file_location(
        "sg_python", str(library), loader=loader
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules["sg_python"] = module
    loader.exec_module(module)
    return module


module = load_extension()
xosc = module.xosc
date = dt.datetime(2026, 12, 29, 12, 34, 56, 789000)

basic = xosc.FileHeader(
    "Ada & Bob", "A <test>", revMinor=4, creation_date=date
)
same_but_different_date = xosc.FileHeader(
    "Ada & Bob",
    "A <test>",
    revMinor=4,
    creation_date=dt.datetime(2026, 1, 1),
)
assert basic == same_but_different_date
assert ET.tostring(basic.get_element(), encoding="unicode") == (
    '<FileHeader description="A &lt;test&gt;" author="Ada &amp; Bob" '
    'revMajor="1" revMinor="4" '
    'date="2026-12-29T12:34:56.789000" />'
)
assert basic.get_attributes() == {
    "description": "A <test>",
    "author": "Ada & Bob",
    "revMajor": "1",
    "revMinor": "4",
    "date": "2026-12-29T12:34:56.789000",
}

license_ = xosc.License(
    "MPL-2.0", "https://example.com/license", "MPL-2.0"
)
assert license_.spdxId == "MPL-2.0"
with_license = xosc.FileHeader(
    "Ada", "License", revMinor=1, license=license_, creation_date=date
)
assert ET.tostring(with_license.get_element(), encoding="unicode") == (
    '<FileHeader description="License" author="Ada" revMajor="1" '
    'revMinor="1" date="2026-12-29T12:34:56.789000">'
    '<License name="MPL-2.0" resource="https://example.com/license" '
    'spdxId="MPL-2.0" /></FileHeader>'
)

properties = xosc.Properties()
assert properties.add_file("defs.xml") is properties
assert properties.add_property("k", "v") is properties
with_properties = xosc.FileHeader(
    "Ada",
    "Props",
    revMinor=2,
    properties=properties,
    creation_date=date,
)
assert ET.tostring(with_properties.get_element(), encoding="unicode") == (
    '<FileHeader description="Props" author="Ada" revMajor="1" '
    'revMinor="2" date="2026-12-29T12:34:56.789000">'
    "<Properties>"
    '<Property name="k" value="v" />'
    '<File filepath="defs.xml" />'
    "</Properties></FileHeader>"
)
assert xosc.Properties().get_element() is None

try:
    xosc.FileHeader(
        "Ada",
        "License",
        revMinor=0,
        license=license_,
        creation_date=date,
    ).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "License in FileHeader was introduced in OSC 1.1"
else:
    raise AssertionError("OpenSCENARIO 1.0 accepted a License")

# Preserve the legacy parser behavior during the compatibility phase.
parsed = xosc.FileHeader.parse(with_license.get_element())
element = parsed.get_element()
assert element.attrib["author"] == "Ada"
assert element.attrib["revMinor"] == "1"
assert element.find("License") is None

print("sg_python FileHeader smoke tests passed")
