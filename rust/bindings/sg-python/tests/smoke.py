import datetime as dt
import importlib.machinery
import importlib.util
import pathlib
import sys
import warnings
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
assert ET.tostring(xosc.Properties().get_element(), encoding="unicode") == (
    "<Properties />"
)
xosc.VersionBase().setVersion(minor=4)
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

xosc.VersionBase().setVersion(minor=4)
with_license_element = with_license.get_element()
parsed = xosc.FileHeader.parse(with_license_element)
assert ET.tostring(parsed.get_element(), encoding="unicode") == (
    ET.tostring(with_license_element, encoding="unicode")
)

legacy = xosc.FileHeader.parse(
    with_license_element, compatibility="legacy"
)
legacy_element = legacy.get_element()
assert legacy_element.attrib["author"] == "Ada"
assert legacy_element.attrib["revMinor"] == "4"
assert legacy_element.find("License") is None

xosc.VersionBase().setVersion(minor=4)
assert xosc.VersionBase().isVersion(minor=4)

bool_parameter = xosc.Parameter(
    "p_bool", xosc.ParameterType.boolean, True
)
assert ET.tostring(bool_parameter.get_element(), encoding="unicode") == (
    '<ParameterDeclaration name="p_bool" '
    'parameterType="boolean" value="true" />'
)

xosc.VersionBase().setVersion(minor=2)
int_parameter = xosc.Parameter("p_int", xosc.ParameterType.int, 7)
assert ET.tostring(int_parameter.get_element(), encoding="unicode") == (
    '<ParameterDeclaration name="p_int" parameterType="int" value="7" />'
)
with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    legacy_integer = xosc.Parameter(
        "p_legacy", xosc.ParameterType.integer, 7
    )
    legacy_element = legacy_integer.get_element()
assert ET.tostring(legacy_element, encoding="unicode") == (
    '<ParameterDeclaration name="p_legacy" '
    'parameterType="integer" value="7" />'
)
assert [str(item.message) for item in caught] == [
    "ParameterType.integer is not part of OpenSCENARIO V1.2, "
    "was deprecated in V1.1 and replaced with: int"
]

xosc.VersionBase().setVersion(minor=1)
try:
    xosc.Parameter("p_int", xosc.ParameterType.int, 7).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "ParameterType.int is not part of OpenSCENARIO V1.1, "
        "was introduced in V1.2"
    )
else:
    raise AssertionError("ParameterType.int was accepted in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=4)
constraint = xosc.ValueConstraint(xosc.Rule.equalTo, "x")
group = xosc.ValueConstraintGroup()
assert group.add_value_constraint(constraint) is group
constrained = xosc.Parameter(
    "p_con", xosc.ParameterType.string, "x"
)
assert constrained.add_value_constraint_group(group) is constrained
assert ET.tostring(constrained.get_element(), encoding="unicode") == (
    '<ParameterDeclaration name="p_con" parameterType="string" value="x">'
    '<ConstraintGroup><ValueConstraint rule="equalTo" value="x" /></ConstraintGroup>'
    "</ParameterDeclaration>"
)
try:
    xosc.ValueConstraintGroup().get_element()
except ValueError as error:
    assert str(error) == "No Value Constraints in the Value Contraint Group"
else:
    raise AssertionError("empty ValueConstraintGroup serialized")

declarations = xosc.ParameterDeclarations()
assert declarations.get_element() is None
assert declarations.add_parameter(bool_parameter) is declarations
declarations_element = declarations.get_element()
assert ET.tostring(declarations_element, encoding="unicode") == (
    "<ParameterDeclarations>"
    '<ParameterDeclaration name="p_bool" '
    'parameterType="boolean" value="true" />'
    "</ParameterDeclarations>"
)
assert xosc.ParameterDeclarations.parse(declarations_element) == declarations

try:
    xosc.Parameter("bad", "dummy", "1")
except ValueError as error:
    assert str(error) == (
        "dummy is not a valid string input for Enumeration type "
        "<class 'scenariogeneration.xosc.enumerations.ParameterType'>"
    )
else:
    raise AssertionError("bad ParameterType was accepted")

try:
    xosc.ParameterDeclarations().add_parameter("bad")
except TypeError as error:
    assert str(error) == "parameter input is not of type Parameter"
else:
    raise AssertionError("non-Parameter was accepted")

try:
    xosc.ParameterDeclarations.parse(
        ET.fromstring(
            "<ParameterDeclarations><ParameterDeclaration "
            'parameterType="string" value="x" />'
            "</ParameterDeclarations>"
        )
    )
except KeyError as error:
    assert error.args == ("name",)
else:
    raise AssertionError("missing ParameterDeclaration name was accepted")

xosc.VersionBase().setVersion(minor=2)
bool_variable = xosc.Variable(
    "v_bool", xosc.ParameterType.boolean, True
)
assert ET.tostring(bool_variable.get_element(), encoding="unicode") == (
    '<VariableDeclaration name="v_bool" '
    'variableType="boolean" value="True" />'
)

with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    legacy_variable = xosc.Variable(
        "v_legacy", xosc.ParameterType.integer, 7
    )
    legacy_variable_element = legacy_variable.get_element()
assert ET.tostring(legacy_variable_element, encoding="unicode") == (
    '<VariableDeclaration name="v_legacy" '
    'variableType="integer" value="7" />'
)
assert [str(item.message) for item in caught] == [
    "ParameterType.integer is not part of OpenSCENARIO V1.2, "
    "was deprecated in V1.1 and replaced with: int"
]

xosc.VersionBase().setVersion(minor=1)
for action in (
    lambda: xosc.Variable(
        "v", xosc.ParameterType.string, "x"
    ).get_element(),
    lambda: xosc.VariableDeclarations().get_element(),
):
    try:
        action()
    except xosc.OpenSCENARIOVersionError as error:
        assert str(error) == "Variables were introduced in OSC 1.2"
    else:
        raise AssertionError("variables were accepted before OpenSCENARIO 1.2")

xosc.VersionBase().setVersion(minor=2)
variable_declarations = xosc.VariableDeclarations()
assert ET.tostring(
    variable_declarations.get_element(), encoding="unicode"
) == "<VariableDeclarations />"
assert variable_declarations.add_variable(bool_variable) is variable_declarations
assert variable_declarations.add_variable(
    xosc.Variable("v_double", xosc.ParameterType.double, 0.01)
) is variable_declarations
variable_declarations_element = variable_declarations.get_element()
assert ET.tostring(variable_declarations_element, encoding="unicode") == (
    "<VariableDeclarations>"
    '<VariableDeclaration name="v_bool" '
    'variableType="boolean" value="True" />'
    '<VariableDeclaration name="v_double" '
    'variableType="double" value="0.01" />'
    "</VariableDeclarations>"
)
assert (
    xosc.VariableDeclarations.parse(variable_declarations_element)
    == variable_declarations
)

try:
    xosc.VariableDeclarations().add_variable("bad")
except TypeError as error:
    assert str(error) == "variable input is not of type Variable"
else:
    raise AssertionError("non-Variable was accepted")

try:
    xosc.VariableDeclarations.parse(
        ET.fromstring(
            "<VariableDeclarations><VariableDeclaration "
            'variableType="string" value="x" />'
            "</VariableDeclarations>"
        )
    )
except KeyError as error:
    assert error.args == ("name",)
else:
    raise AssertionError("missing VariableDeclaration name was accepted")

try:
    xosc.VariableDeclarations.parse(
        ET.fromstring(
            "<VariableDeclarations><VariableDeclaration "
            'name="v" variableType="bad" value="x" />'
            "</VariableDeclarations>"
        )
    )
except ValueError as error:
    assert str(error) == (
        "bad is not a valid string input for Enumeration type "
        "<class 'scenariogeneration.xosc.enumerations.ParameterType'>"
    )
else:
    raise AssertionError("bad Variable parameterType was accepted")

xosc.VersionBase().setVersion(minor=4)
axle = xosc.Axle(1, 1, 2, 1, 1)
assert ET.tostring(axle.get_element(), encoding="unicode") == (
    '<AdditionalAxle maxSteering="1.0" wheelDiameter="1.0" '
    'trackWidth="2.0" positionX="1.0" positionZ="1.0" />'
)
assert ET.tostring(axle.get_element("FrontAxle"), encoding="unicode") == (
    '<FrontAxle maxSteering="1.0" wheelDiameter="1.0" '
    'trackWidth="2.0" positionX="1.0" positionZ="1.0" />'
)
assert xosc.Axle.parse(axle.get_element()) == axle
assert ET.tostring(
    xosc.Axle(None, 1, 1, 1, 1).get_element(), encoding="unicode"
).endswith('maxSteering="None" wheelDiameter="1.0" '
           'trackWidth="1.0" positionX="1.0" positionZ="1.0" />')
try:
    xosc.Axle("bad", 1, 1, 1, 1)
except ValueError as error:
    assert str(error) == (
        "bad is not a valid type of float input to openscenario, "
        "if a string is used as a float value (parameter or expression), "
        "it should have a $ as the first char.."
    )
else:
    raise AssertionError("bad Axle float was accepted")

front_axle = xosc.Axle(0.5, 0.65, 1.6,2.8, 0.35)
rear_axle = xosc.Axle(0.0, 0.65, 1.6, 0.0, 0.35)
additional_axle = xosc.Axle(0.0, 0.7, 1.7, 1.2, 0.35)
axles = xosc.Axles(front_axle, rear_axle)
assert axles.add_axle(additional_axle) is axles
axles_element = axles.get_element()
assert ET.tostring(axles_element, encoding="unicode") == (
    "<Axles>"
    '<FrontAxle maxSteering="0.5" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="2.8" positionZ="0.35" />'
    '<RearAxle maxSteering="0.0" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="0.0" positionZ="0.35" />'
    '<AdditionalAxle maxSteering="0.0" wheelDiameter="0.7" '
    'trackWidth="1.7" positionX="1.2" positionZ="0.35" />'
    "</Axles>"
)
assert xosc.Axles.parse(axles_element) == axles

xosc.VersionBase().setVersion(minor=2)
try:
    xosc.Axles(None, rear_axle).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "A front axle is required for OSC versions up to 1.2."
    )
else:
    raise AssertionError("Axles without front axle passed in OpenSCENARIO 1.2")
xosc.VersionBase().setVersion(minor=3)
assert ET.tostring(
    xosc.Axles(None, rear_axle).get_element(), encoding="unicode"
).startswith("<Axles><RearAxle ")

try:
    xosc.Axles("bad", rear_axle)
except TypeError as error:
    assert str(error) == "frontaxle input is not of type Axle"
else:
    raise AssertionError("bad Axles front axle was accepted")

xosc.VersionBase().setVersion(minor=4)
entity = xosc.Entity("ego", object_type=xosc.ObjectType.vehicle)
assert ET.tostring(entity.get_element(), encoding="unicode") == (
    '<EntitySelection name="ego"><Members>'
    '<ByType objectType="vehicle" />'
    "</Members></EntitySelection>"
)
assert xosc.Entity.parse(entity.get_element()) == entity

entity_refs = xosc.Entity("ego", entityref=["Ego", "Ego2"])
assert ET.tostring(entity_refs.get_element(), encoding="unicode") == (
    '<EntitySelection name="ego"><Members>'
    '<EntityRef entityRef="Ego" />'
    '<EntityRef entityRef="Ego2" />'
    "</Members></EntitySelection>"
)
assert xosc.Entity.parse(entity_refs.get_element()) == entity_refs

for kwargs, message in (
    (
        {"object_type": xosc.ObjectType.vehicle, "entityref": "Ego"},
        "only one of objecttype or entityref are alowed",
    ),
    ({}, "either objecttype or entityref is requiered"),
):
    try:
        xosc.Entity("ego", **kwargs)
    except KeyError as error:
        assert error.args == (message,)
    else:
        raise AssertionError("invalid Entity selection was accepted")

try:
    xosc.Entity("ego", object_type="dummy")
except ValueError as error:
    assert str(error) == (
        "dummy is not a valid string input for Enumeration type "
        "<class 'scenariogeneration.xosc.enumerations.ObjectType'>"
    )
else:
    raise AssertionError("bad ObjectType was accepted")

xosc.VersionBase().setVersion(minor=0)
try:
    xosc.Entity(
        "ego", object_type=xosc.ObjectType.external
    ).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "ObjectType.external is not part of OpenSCENARIO V1.0, "
        "was introduced in V1.1"
    )
else:
    raise AssertionError("ObjectType.external was accepted in OpenSCENARIO 1.0")

xosc.VersionBase().setVersion(minor=4)
try:
    xosc.Entity.parse(ET.fromstring('<EntitySelection name="ego" />'))
except xosc.XMLStructureError as error:
    assert str(error) == (
        "Mandatory field Members not found in EntitySelection"
    )
else:
    raise AssertionError("Entity without Members was accepted")

print("sg_python XOSC smoke tests passed")
