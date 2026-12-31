import datetime as dt
import importlib.machinery
import importlib.util
import pathlib
import sys
import tempfile
import warnings
import xml.etree.ElementTree as ET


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


module = load_extension()
xodr = module.xodr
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

license_ = xosc.License("MPL-2.0", "https://example.com/license", "MPL-2.0")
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

legacy = xosc.FileHeader.parse(with_license_element, compatibility="legacy")
legacy_element = legacy.get_element()
assert legacy_element.attrib["author"] == "Ada"
assert legacy_element.attrib["revMinor"] == "4"
assert legacy_element.find("License") is None

xosc.VersionBase().setVersion(minor=4)
assert xosc.VersionBase().isVersion(minor=4)

bool_parameter = xosc.Parameter("p_bool", xosc.ParameterType.boolean, True)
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
    legacy_integer = xosc.Parameter("p_legacy", xosc.ParameterType.integer, 7)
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
constrained = xosc.Parameter("p_con", xosc.ParameterType.string, "x")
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
bool_variable = xosc.Variable("v_bool", xosc.ParameterType.boolean, True)
assert ET.tostring(bool_variable.get_element(), encoding="unicode") == (
    '<VariableDeclaration name="v_bool" variableType="boolean" value="True" />'
)

with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    legacy_variable = xosc.Variable("v_legacy", xosc.ParameterType.integer, 7)
    legacy_variable_element = legacy_variable.get_element()
assert ET.tostring(legacy_variable_element, encoding="unicode") == (
    '<VariableDeclaration name="v_legacy" variableType="integer" value="7" />'
)
assert [str(item.message) for item in caught] == [
    "ParameterType.integer is not part of OpenSCENARIO V1.2, "
    "was deprecated in V1.1 and replaced with: int"
]

xosc.VersionBase().setVersion(minor=1)
for action in (
    lambda: xosc.Variable("v", xosc.ParameterType.string, "x").get_element(),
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
assert (
    ET.tostring(variable_declarations.get_element(), encoding="unicode")
    == "<VariableDeclarations />"
)
assert (
    variable_declarations.add_variable(bool_variable) is variable_declarations
)
assert (
    variable_declarations.add_variable(
        xosc.Variable("v_double", xosc.ParameterType.double, 0.01)
    )
    is variable_declarations
)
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
).endswith(
    'maxSteering="None" wheelDiameter="1.0" '
    'trackWidth="1.0" positionX="1.0" positionZ="1.0" />'
)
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

front_axle = xosc.Axle(0.5, 0.65, 1.6, 2.8, 0.35)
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
    xosc.Entity("ego", object_type=xosc.ObjectType.external).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "ObjectType.external is not part of OpenSCENARIO V1.0, "
        "was introduced in V1.1"
    )
else:
    raise AssertionError(
        "ObjectType.external was accepted in OpenSCENARIO 1.0"
    )

xosc.VersionBase().setVersion(minor=4)
try:
    xosc.Entity.parse(ET.fromstring('<EntitySelection name="ego" />'))
except xosc.XMLStructureError as error:
    assert str(error) == (
        "Mandatory field Members not found in EntitySelection"
    )
else:
    raise AssertionError("Entity without Members was accepted")

center = xosc.Center(1, 2, 3)
assert ET.tostring(center.get_element(), encoding="unicode") == (
    '<Center x="1.0" y="2.0" z="3.0" />'
)
assert xosc.Center.parse(center.get_element()) == center

dimensions = xosc.Dimensions(1, 2, 3)
assert ET.tostring(dimensions.get_element(), encoding="unicode") == (
    '<Dimensions width="1.0" length="2.0" height="3.0" />'
)
assert xosc.Dimensions.parse(dimensions.get_element()) == dimensions

bounding_box = xosc.BoundingBox(1, 2, 1, 2, 3, 2)
assert ET.tostring(bounding_box.get_element(), encoding="unicode") == (
    "<BoundingBox>"
    '<Center x="2.0" y="3.0" z="2.0" />'
    '<Dimensions width="1.0" length="2.0" height="1.0" />'
    "</BoundingBox>"
)
assert xosc.BoundingBox.parse(bounding_box.get_element()) == bounding_box

try:
    xosc.BoundingBox.parse(ET.fromstring("<BoundingBox />"))
except xosc.XMLStructureError as error:
    assert str(error) == "Mandatory field Center not found in BoundingBox"
else:
    raise AssertionError("BoundingBox without Center was accepted")

xosc.VersionBase().setVersion(minor=4)
pedestrian = xosc.Pedestrian(
    "myped",
    100,
    xosc.PedestrianCategory.pedestrian,
    bounding_box,
    "ped",
    xosc.Role.police,
)
assert ET.tostring(pedestrian.get_element(), encoding="unicode") == (
    '<Pedestrian name="myped" pedestrianCategory="pedestrian" '
    'model3d="ped" mass="100.0" role="police">'
    "<BoundingBox>"
    '<Center x="2.0" y="3.0" z="2.0" />'
    '<Dimensions width="1.0" length="2.0" height="1.0" />'
    "</BoundingBox></Pedestrian>"
)
assert (
    pedestrian.add_parameter(
        xosc.Parameter("p", xosc.ParameterType.double, "1.0")
    )
    is pedestrian
)
assert pedestrian.add_property("color", "red") is pedestrian
assert pedestrian.add_property_file("props.xml") is pedestrian
assert pedestrian.parameters.parameters[0].name == "p"
assert pedestrian.properties.properties[0][0] == "color"
pedestrian_element = pedestrian.get_element()
assert xosc.Pedestrian.parse(pedestrian_element) == pedestrian

xosc.VersionBase().setVersion(minor=1)
try:
    pedestrian.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "role for Pedestrian was added in OSC V1.2"
else:
    raise AssertionError("Pedestrian role passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=0)
try:
    xosc.Pedestrian(
        "myped",
        100,
        xosc.PedestrianCategory.pedestrian,
        bounding_box,
    ).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "model is required for OSC 1.0"
else:
    raise AssertionError("Pedestrian without model passed in OpenSCENARIO 1.0")

xosc.VersionBase().setVersion(minor=4)
misc_object = xosc.MiscObject(
    "myobstacle",
    100,
    xosc.MiscObjectCategory.obstacle,
    bounding_box,
    "model.osgb",
)
assert ET.tostring(misc_object.get_element(), encoding="unicode") == (
    '<MiscObject name="myobstacle" miscObjectCategory="obstacle" '
    'mass="100.0" model3d="model.osgb">'
    "<BoundingBox>"
    '<Center x="2.0" y="3.0" z="2.0" />'
    '<Dimensions width="1.0" length="2.0" height="1.0" />'
    "</BoundingBox></MiscObject>"
)
assert (
    misc_object.add_parameter(
        xosc.Parameter("p", xosc.ParameterType.double, "1.0")
    )
    is misc_object
)
assert misc_object.add_property("color", "red") is None
assert misc_object.add_property_file("props.xml") is None
assert len(misc_object.parameters.parameters) == 1
assert len(misc_object.properties.files) == 1
misc_object_element = misc_object.get_element()
assert xosc.MiscObject.parse(misc_object_element) == misc_object

xosc.VersionBase().setVersion(minor=1)
try:
    xosc.MiscObject(
        "wind",
        1,
        xosc.MiscObjectCategory.wind,
        bounding_box,
    ).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "MiscObjectCategory.wind is not part of OpenSCENARIO V1.1, "
        "was deprecated in V1.0"
    )
else:
    raise AssertionError("MiscObjectCategory.wind passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=4)
dynamics = xosc.DynamicsConstraints(1, 2, 3, 4, 5)
assert ET.tostring(dynamics.get_element(), encoding="unicode") == (
    '<DynamicConstraints maxSpeed="3.0" maxDeceleration="2.0" '
    'maxAcceleration="1.0" maxAccelerationRate="4.0" '
    'maxDecelerationRate="5.0" />'
)
assert xosc.DynamicsConstraints.parse(dynamics.get_element()) == dynamics

xosc.VersionBase().setVersion(minor=1)
try:
    xosc.DynamicsConstraints(1, 2, 3, 4).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == (
        "maxAccelerationRate was introduced in OpenSCENARIO V1.2"
    )
else:
    raise AssertionError("dynamics rate passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=2)
try:
    xosc.HitchCoupler(1, 2).get_element("Hitch")
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "TrailerHitch was introduced in OpenScenario 1.3"
else:
    raise AssertionError("trailer hitch passed in OpenSCENARIO 1.2")
xosc.VersionBase().setVersion(minor=3)
assert (
    ET.tostring(
        xosc.HitchCoupler(1, 2).get_element("Hitch"), encoding="unicode"
    )
    == '<TrailerHitch dx="1.0" dz="2.0" />'
)

xosc.VersionBase().setVersion(minor=4)
catalog_reference = xosc.CatalogReference("VehicleCatalog", "car")
assert catalog_reference.add_parameter_assignment("p", 1) is catalog_reference
assert ET.tostring(catalog_reference.get_element(), encoding="unicode") == (
    '<CatalogReference catalogName="VehicleCatalog" entryName="car">'
    "<ParameterAssignments>"
    '<ParameterAssignment parameterRef="p" value="1" />'
    "</ParameterAssignments></CatalogReference>"
)

controller = xosc.Controller(
    "ctrl",
    properties=xosc.Properties().add_property("k", "v"),
).add_parameter(xosc.Parameter("p", xosc.ParameterType.string, "x"))
assert ET.tostring(controller.get_element(), encoding="unicode") == (
    '<Controller name="ctrl"><ParameterDeclarations>'
    '<ParameterDeclaration name="p" parameterType="string" value="x" />'
    "</ParameterDeclarations><Properties>"
    '<Property name="k" value="v" />'
    "</Properties></Controller>"
)

xosc.VersionBase().setVersion(minor=1)
try:
    xosc.Controller(
        "ctrl", controller_type=xosc.ControllerType.lateral
    ).get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "controllerType was introduced in OSC v1.2"
else:
    raise AssertionError("controllerType passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=0)
try:
    xosc.ExternalObjectReference("ext").get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == ("ExternalObjectReference was introduced in OSC 1.1")
else:
    raise AssertionError("external object passed in OpenSCENARIO 1.0")

xosc.VersionBase().setVersion(minor=4)
simple_vehicle = xosc.Vehicle(
    "car",
    xosc.VehicleCategory.car,
    bounding_box,
    front_axle,
    rear_axle,
    50,
    5,
    8,
)
assert ET.tostring(simple_vehicle.get_element(), encoding="unicode") == (
    '<Vehicle name="car" vehicleCategory="car">'
    "<BoundingBox>"
    '<Center x="2.0" y="3.0" z="2.0" />'
    '<Dimensions width="1.0" length="2.0" height="1.0" />'
    "</BoundingBox>"
    '<Performance maxSpeed="50.0" maxDeceleration="8.0" '
    'maxAcceleration="5.0" />'
    "<Axles>"
    '<FrontAxle maxSteering="0.5" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="2.8" positionZ="0.35" />'
    '<RearAxle maxSteering="0.0" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="0.0" positionZ="0.35" />'
    "</Axles></Vehicle>"
)
assert xosc.Vehicle.parse(simple_vehicle.get_element()) == simple_vehicle

extended_vehicle = xosc.Vehicle(
    "car",
    xosc.VehicleCategory.car,
    bounding_box,
    front_axle,
    rear_axle,
    50,
    5,
    8,
    mass=2000,
    model3d="model.osgb",
    max_acceleration_rate=1,
    max_deceleration_rate=2,
    role=xosc.Role.police,
)
assert ET.tostring(extended_vehicle.get_element(), encoding="unicode") == (
    '<Vehicle name="car" vehicleCategory="car" mass="2000.0" '
    'model3d="model.osgb" role="police">'
    "<BoundingBox>"
    '<Center x="2.0" y="3.0" z="2.0" />'
    '<Dimensions width="1.0" length="2.0" height="1.0" />'
    "</BoundingBox>"
    '<Performance maxSpeed="50.0" maxDeceleration="8.0" '
    'maxAcceleration="5.0" maxAccelerationRate="1.0" '
    'maxDecelerationRate="2.0" />'
    "<Axles>"
    '<FrontAxle maxSteering="0.5" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="2.8" positionZ="0.35" />'
    '<RearAxle maxSteering="0.0" wheelDiameter="0.65" '
    'trackWidth="1.6" positionX="0.0" positionZ="0.35" />'
    "</Axles></Vehicle>"
)

xosc.VersionBase().setVersion(minor=1)
try:
    extended_vehicle.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == ("the role of a vehcile was introduced in OSC 1.1")
else:
    raise AssertionError("vehicle role passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=4)
trailer_vehicle = xosc.Vehicle(
    "truck",
    xosc.VehicleCategory.truck,
    bounding_box,
    front_axle,
    rear_axle,
    50,
    5,
    8,
    trailer="trailer1",
)
assert ET.tostring(trailer_vehicle.get_element(), encoding="unicode").endswith(
    '<Trailer><TrailerRef entityRef="trailer1" /></Trailer></Vehicle>'
)
trailer_object = xosc.ScenarioObject("trailer", simple_vehicle)
trailer_vehicle = xosc.Vehicle(
    "truck",
    xosc.VehicleCategory.truck,
    bounding_box,
    front_axle,
    rear_axle,
    50,
    5,
    8,
    trailer=trailer_object,
)
assert xosc.Vehicle.parse(trailer_vehicle.get_element()) == trailer_vehicle

scenario_object = xosc.ScenarioObject(
    "ego",
    simple_vehicle,
    [
        xosc.CatalogReference("ControllerCatalog", "c1"),
        xosc.Controller("c2"),
    ],
)
scenario_object_element = scenario_object.get_element()
assert ET.tostring(scenario_object_element, encoding="unicode") == (
    '<ScenarioObject name="ego">'
    + ET.tostring(simple_vehicle.get_element(), encoding="unicode")
    + "<ObjectController>"
    '<CatalogReference catalogName="ControllerCatalog" entryName="c1" />'
    "</ObjectController><ObjectController>"
    '<Controller name="c2" />'
    "</ObjectController></ScenarioObject>"
)
assert xosc.ScenarioObject.parse(scenario_object_element) == scenario_object

xosc.VersionBase().setVersion(minor=1)
try:
    scenario_object.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == ("multiple controllers were added in OSC V1.2")
else:
    raise AssertionError("multiple controllers passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=4)
entities = xosc.Entities()
assert (
    entities.add_scenario_object(
        "ego", simple_vehicle, xosc.Controller("ctrl")
    )
    is entities
)
assert (
    entities.add_entity_bytype(
        "typed", [xosc.ObjectType.vehicle, xosc.ObjectType.pedestrian]
    )
    is entities
)
assert entities.add_entity_byref("referenced", "ego") is entities
entities_element = entities.get_element()
entities_xml = ET.tostring(entities_element, encoding="unicode")
assert entities_xml.index("<ScenarioObject") < entities_xml.index(
    "<EntitySelection"
)
assert len(entities.scenario_objects) == 1
assert len(entities.entities) == 2
assert xosc.Entities.parse(entities_element) == entities

xosc.VersionBase().setVersion(minor=4)
orientation = xosc.Orientation(
    0.1,
    0.2,
    0.3,
    xosc.ReferenceContext.absolute,
)
assert ET.tostring(orientation.get_element(), encoding="unicode") == (
    '<Orientation h="0.1" p="0.2" r="0.3" type="absolute" />'
)
assert orientation.is_filled()
assert xosc.Orientation.parse(orientation.get_element()) == orientation

transition = xosc.TransitionDynamics(
    xosc.DynamicsShapes.linear,
    xosc.DynamicsDimension.time,
    1.5,
    xosc.FollowingMode.follow,
)
assert ET.tostring(transition.get_element(), encoding="unicode") == (
    '<TransitionDynamics dynamicsShape="linear" value="1.5" '
    'dynamicsDimension="time" followingMode="follow" />'
)
assert transition.get_attributes() == {
    "dynamicsShape": "linear",
    "value": "1.5",
    "dynamicsDimension": "time",
    "followingMode": "follow",
}

empty_time_reference = xosc.TimeReference()
assert (
    ET.tostring(empty_time_reference.get_element(), encoding="unicode")
    == "<TimeReference><None /></TimeReference>"
)
time_reference = xosc.TimeReference(xosc.ReferenceContext.absolute, 1, 2)
assert ET.tostring(time_reference.get_element(), encoding="unicode") == (
    '<TimeReference><Timing domainAbsoluteRelative="absolute" '
    'scale="1.0" offset="2.0" /></TimeReference>'
)

xosc.VersionBase().setVersion(minor=2)
phase = xosc.Phase("phase", 5, traffic_group_state="green").add_signal_state(
    "signal", "red"
)
assert ET.tostring(phase.get_element(), encoding="unicode") == (
    '<Phase name="phase" duration="5.0">'
    '<TrafficSignalState trafficSignalId="signal" state="red" />'
    '<TrafficeSignalGroupState state="green" />'
    "</Phase>"
)
xosc.VersionBase().setVersion(minor=1)
try:
    phase.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "TrafficSignalGroupStage was added in OSC 1.2."
else:
    raise AssertionError("traffic group state passed in OpenSCENARIO 1.1")

xosc.VersionBase().setVersion(minor=2)
controller = xosc.TrafficSignalController(
    "lights", delay=1, reference="ref"
).add_phase(xosc.Phase("p", 2))
assert ET.tostring(controller.get_element(), encoding="unicode") == (
    '<TrafficSignalController name="lights" delay="1" reference="ref">'
    '<Phase name="p" duration="2.0" /></TrafficSignalController>'
)

traffic_definition = xosc.TrafficDefinition("traffic")
traffic_definition.add_controller(xosc.Controller("ctrl"), 0.5)
traffic_definition.add_vehicle(xosc.VehicleCategory.car, 0.9)
assert traffic_definition.add_vehicle_role(xosc.Role.police, 1) is None
traffic_xml = ET.tostring(traffic_definition.get_element(), encoding="unicode")
assert traffic_xml.startswith(
    '<TrafficDefinition name="traffic">'
    "<VehicleCategoryDistribution>"
    '<VehicleCategoryDistributionEntry category="car" weight="0.9" />'
)
assert "<VehicleRoleDistribution>" in traffic_xml

xosc.VersionBase().setVersion(minor=4)
world = xosc.WorldPosition()
assert ET.tostring(world.get_element(), encoding="unicode") == (
    '<Position><WorldPosition x="0.0" y="0.0" /></Position>'
)
assert xosc.WorldPosition.parse(world.get_element()) == world

world_a = xosc.WorldPosition(0, 0)
world_b = xosc.WorldPosition(10, 0)
relative_lane = xosc.RelativeLanePosition(ds=1, lane_id=1, entity="Ego")
assert (
    xosc.RelativeLanePosition.parse(relative_lane.get_element())
    == relative_lane
)
try:
    xosc.RelativeLanePosition(1, "Ego", 0)
except xosc.NotEnoughInputArguments as error:
    assert str(error) == "Either ds or dsLane is needed as input."
else:
    raise AssertionError("RelativeLanePosition accepted neither ds nor dsLane")
try:
    xosc.RelativeLanePosition(1, "Ego", 0, 0, 0)
except xosc.ToManyOptionalArguments as error:
    assert str(error) == "Not both of ds and dsLane can be used."
else:
    raise AssertionError("RelativeLanePosition accepted both ds and dsLane")

geo = xosc.GeoPosition(52.1, 13.4, 100.0, vertical_road_selection=2)
xosc.VersionBase().setVersion(minor=1)
assert ET.tostring(geo.get_element(), encoding="unicode") == (
    '<Position><GeoPosition longitude="13.4" latitude="52.1" height="100.0">'
    "<Orientation /></GeoPosition></Position>"
)
xosc.VersionBase().setVersion(minor=3)
assert ET.tostring(geo.get_element(), encoding="unicode") == (
    '<Position><GeoPosition longitudeDeg="13.4" latitudeDeg="52.1" '
    'altitude="100.0" verticalRoadSelection="2">'
    "<Orientation /></GeoPosition></Position>"
)
xosc.VersionBase().setVersion(minor=0)
try:
    geo.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "GeoPosition was introduced in OpenSCENARIO V1.1"
else:
    raise AssertionError("GeoPosition was accepted in OpenSCENARIO 1.0")

xosc.VersionBase().setVersion(minor=3)
layer = xosc.LanePosition(1, 0, 1, 2, layer=xosc.LaneLayerType.temporary)
try:
    layer.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "Lane layers require OpenSCENARIO 1.4"
else:
    raise AssertionError("Lane layers were accepted in OpenSCENARIO 1.3")
xosc.VersionBase().setVersion(minor=4)
assert 'layer="temporary"' in ET.tostring(
    layer.get_element(), encoding="unicode"
)

positions = [world_a, world_b]
polyline = xosc.Polyline([0, 2], positions)
assert xosc.Polyline.parse(polyline.get_element()) == polyline
motion = xosc.Motion(speed_longitudinal=0)
with_motions = xosc.Polyline([0, 2], positions, motions=[motion, None])
xosc.VersionBase().setVersion(minor=3)
try:
    with_motions.get_element()
except xosc.OpenSCENARIOVersionError as error:
    assert str(error) == "Motion requires OpenSCENARIO 1.4"
else:
    raise AssertionError("Motion was accepted in OpenSCENARIO 1.3")
xosc.VersionBase().setVersion(minor=4)
assert xosc.Polyline.parse(with_motions.get_element()) == with_motions

clothoid = xosc.Clothoid(1, 0.1, 10, xosc.WorldPosition(), 0, 1)
assert xosc.Clothoid.parse(clothoid.get_element()) == clothoid
control_points = [
    xosc.ControlPoint(xosc.WorldPosition(), 1, 0.1),
    xosc.ControlPoint(xosc.WorldPosition(), 2, 0.2),
    xosc.ControlPoint(xosc.WorldPosition(), 3, 0.3),
]
nurbs = xosc.Nurbs(2)
for point in control_points:
    nurbs.add_control_point(point)
nurbs.add_knots([5, 4, 3, 2, 1])
assert xosc.Nurbs.parse(nurbs.get_element()) == nurbs

route = xosc.Route("route")
route.add_waypoint(xosc.WorldPosition(), xosc.RouteStrategy.shortest)
route.add_waypoint(xosc.WorldPosition(10), xosc.RouteStrategy.shortest)
route.add_parameter(xosc.Parameter("legacy", xosc.ParameterType.integer, "1"))
xosc.VersionBase().setVersion(minor=2)
with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    route_element = route.get_element()
assert route_element.tag == "Route"
assert [str(item.message) for item in caught] == [
    "ParameterType.integer is not part of OpenSCENARIO V1.2, "
    "was deprecated in V1.1 and replaced with: int"
]
xosc.VersionBase().setVersion(minor=4)
with warnings.catch_warnings():
    warnings.simplefilter("ignore")
    route_element = route.get_element()
assert xosc.Route.parse(route_element) == route

trajectory = xosc.Trajectory("trajectory", False)
trajectory.add_shape(polyline)
assert xosc.Trajectory.parse(trajectory.get_element()) == trajectory
assert ET.tostring(
    xosc.TrajectoryPosition(trajectory, 0).get_element(),
    encoding="unicode",
).startswith("<Position><TrajectoryPosition")
assert ET.tostring(
    xosc.RoutePositionInRoadCoordinates(route, 1, 3).get_element(),
    encoding="unicode",
).startswith("<Position><RoutePosition>")
assert ET.tostring(
    xosc.RoutePositionInLaneCoordinates(route, 1, -1, 2).get_element(),
    encoding="unicode",
).startswith("<Position><RoutePosition>")

polygon = xosc.Polygon(
    [xosc.WorldPosition(), xosc.WorldPosition(1), xosc.WorldPosition(2)]
)
assert xosc.Polygon.parse(polygon.get_element()) == polygon
try:
    xosc.Polygon(
        [
            xosc.WorldPosition(),
            xosc.WorldPosition(),
            xosc.RoadPosition(1, 2, 3),
        ]
    )
except TypeError as error:
    assert str(error) == "All positions in Polygon must be of the same type"
else:
    raise AssertionError("Polygon accepted mixed position types")

xosc.VersionBase().setVersion(minor=3)
road_range = xosc.RoadRange("10").add_cursor("0").add_cursor("1")
assert xosc.RoadRange.parse(road_range.get_element()) == road_range
spline = xosc.ClothoidSpline(
    [
        xosc.ClothoidSplineSegment(
            0,
            0.01,
            50,
            0,
            0,
            [xosc.WorldPosition()],
        )
    ],
    time_end=5,
)
assert xosc.ClothoidSpline.parse(spline.get_element()) == spline

xosc.VersionBase().setVersion(minor=4)
range_ = xosc.Range(0, 1)
normal = xosc.NormalDistribution(0, 1, range_)
assert xosc.NormalDistribution.parse(normal.get_element()) == normal
log_normal = xosc.LogNormalDistribution(0, 1, xosc.Range(0, 1))
assert xosc.LogNormalDistribution.parse(log_normal.get_element()) == log_normal
uniform = xosc.UniformDistribution(xosc.Range(0, 1))
assert xosc.UniformDistribution.parse(uniform.get_element()) == uniform
poisson = xosc.PoissonDistribution(1, xosc.Range(0, 1))
assert xosc.PoissonDistribution.parse(poisson.get_element()) == poisson
histogram = xosc.Histogram().add_bin(1, xosc.Range(0, 1))
assert xosc.Histogram.parse(histogram.get_element()) == histogram
probability = xosc.ProbabilityDistributionSet().add_set("12", 2)
assert (
    xosc.ProbabilityDistributionSet.parse(probability.get_element())
    == probability
)
stochastic = xosc.Stochastic(100, 1.234)
assert stochastic.add_distribution("myparam", normal) is stochastic
assert xosc.Stochastic.parse(stochastic.get_element()) == stochastic

value_set = xosc.ParameterValueSet()
assert value_set.add_parameter("myparam", "1") is value_set
multi = xosc.DeterministicMultiParameterDistribution()
assert multi.add_value_set(value_set) is multi
distribution_set = xosc.DistributionSet()
assert distribution_set.add_value("a") is distribution_set
distribution_range = xosc.DistributionRange(1, xosc.Range(0, 3))
deterministic = xosc.Deterministic()
assert deterministic.add_multi_distribution(multi) is deterministic
assert (
    deterministic.add_single_distribution("p", distribution_range)
    is deterministic
)
assert xosc.Deterministic.parse(deterministic.get_element()) == deterministic

distribution_document = xosc.ParameterValueDistribution(
    "description", "author", "scenario.xosc", stochastic
)
distribution_xml = distribution_document.get_element()
assert distribution_xml.tag == "OpenSCENARIO"
parsed_distribution = xosc.ParameterValueDistribution.parse(distribution_xml)
assert parsed_distribution == distribution_document

xosc.VersionBase().setVersion(minor=3)
entity_distribution = xosc.EntityDistribution()
entity_distribution.setVersion(1, 3)
catalog_reference_for_distribution = xosc.CatalogReference(
    "VehicleCatalog", "car"
)
entity_distribution.add_entity_distribution_entry(
    0.5, catalog_reference_for_distribution
)
assert (
    xosc.EntityDistribution.parse(entity_distribution.get_element())
    == entity_distribution
)
traffic_distribution = xosc.TrafficDistribution()
traffic_distribution.setVersion(1, 3)
traffic_distribution.add_traffic_distribution_entry(0.5, entity_distribution)
assert (
    xosc.TrafficDistribution.parse(traffic_distribution.get_element())
    == traffic_distribution
)

xosc.enumerations.VersionBase().setVersion(minor=4)
speed_condition = xosc.SpeedCondition(15, xosc.Rule.greaterOrEqual)
entity_trigger = xosc.EntityTrigger(
    "speed_trigger",
    1,
    xosc.ConditionEdge.rising,
    speed_condition,
    "Ego",
)
assert xosc.EntityTrigger.parse(entity_trigger.get_element()) == entity_trigger
value_condition = xosc.SimulationTimeCondition(5, xosc.Rule.greaterThan)
value_trigger = xosc.ValueTrigger(
    "time_trigger",
    0,
    xosc.ConditionEdge.none,
    value_condition,
)
assert xosc.ValueTrigger.parse(value_trigger.get_element()) == value_trigger
condition_group = xosc.ConditionGroup()
assert condition_group.add_condition(entity_trigger) is condition_group
assert condition_group.add_condition(value_trigger) is condition_group
trigger = xosc.Trigger("stop")
assert trigger.add_conditiongroup(condition_group) is trigger
assert xosc.Trigger.parse(trigger.get_element()) == trigger
assert (
    xosc.triggers._EntityConditionFactory.parse_entity_condition(
        speed_condition.get_element()
    )
    == speed_condition
)
assert (
    xosc.triggers._ValueConditionFactory.parse_value_condition(
        value_condition.get_element()
    )
    == value_condition
)

angle_condition = xosc.AngleCondition(
    0.5,
    0.1,
    xosc.AngleType.heading,
    xosc.CoordinateSystem.world,
)
angle_condition.angle = 0.7
angle_condition.angle_type = xosc.AngleType.pitch
assert angle_condition.angle_type == xosc.AngleType.pitch
assert (
    xosc.AngleCondition.parse(angle_condition.get_element()) == angle_condition
)

xosc.VersionBase().setVersion(minor=4)
time_of_day = xosc.TimeOfDay(True, 2020, 10, 1, 18, 30, 30)
assert ET.tostring(time_of_day.get_element(), encoding="unicode") == (
    '<TimeOfDay animation="true" dateTime="2020-10-01T18:30:30" />'
)
assert xosc.TimeOfDay.parse(time_of_day.get_element()) == time_of_day

weather = xosc.Weather(
    xosc.FractionalCloudCover.sevenOktas,
    100,
    20,
    sun=xosc.Sun(1, 2, 3),
    fog=xosc.Fog(10),
    precipitation=xosc.Precipitation(xosc.PrecipitationType.rain, 3),
    wind=xosc.Wind(0.3, 10),
    dome_image="sky.jpg",
    dome_azimuth_offset=0.5,
)
weather_xml = ET.tostring(weather.get_element(), encoding="unicode")
assert weather_xml.startswith(
    '<Weather fractionalCloudCover="sevenOktas" temperature="20" '
    'atmosphericPressure="100">'
)
assert '<DomeImage azimuthOffset="0.5">' in weather_xml
assert xosc.Weather.parse(weather.get_element()) == weather

environment = xosc.Environment(
    "env",
    time_of_day,
    weather,
    xosc.RoadCondition(
        1,
        xosc.Properties().add_property("surface", "dry"),
        xosc.Wetness.highFlooded,
    ),
)
assert xosc.Environment.parse(environment.get_element()) == environment
with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    environment.add_parameter(
        xosc.Parameter("legacy", xosc.ParameterType.integer, "1")
    )
    environment.get_element()
assert [str(item.message) for item in caught] == [
    "ParameterType.integer is not part of OpenSCENARIO V1.4, "
    "was deprecated in V1.1 and replaced with: int"
]

color = xosc.Color(
    xosc.ColorType.red,
    xosc.ColorRGB(0.1, 0.2, 0.3),
)
assert xosc.Color.parse(color.get_element()) == color
light_state = xosc.utils._LightState(
    "flashing",
    color,
    intensity=2,
)
light_xml = ET.tostring(light_state.get_element(), encoding="unicode")
assert light_xml.startswith(
    '<LightState flashingOnDuration="0.5" '
    'flashingOffDuration="0.5" luminousIntensity="2.0" mode="flashing">'
)
assert xosc.utils._LightState.parse(light_state.get_element()) == light_state

absolute_speed = xosc.AbsoluteSpeed(5, xosc.TargetTimeSteadyState(2))
assert xosc.AbsoluteSpeed.parse(absolute_speed.get_element()) == absolute_speed
relative_speed = xosc.RelativeSpeedToMaster(
    3, "factor", xosc.TargetDistanceSteadyState(4)
)
assert (
    xosc.RelativeSpeedToMaster.parse(relative_speed.get_element())
    == relative_speed
)

animation = xosc.PedestrianAnimation("walking", "calm").add_gesture(
    xosc.PedestrianGestureType.wavingRightArm
)
assert xosc.PedestrianAnimation.parse(animation.get_element()) == animation
component = xosc.utils._ComponentAnimation(xosc.UserDefinedComponent("door"))
assert (
    xosc.utils._ComponentAnimation.parse(component.get_element()) == component
)
monitors = xosc.MonitorDeclarations()
monitors.add_monitor(xosc.Monitor("smoke", True))
assert xosc.MonitorDeclarations.parse(monitors.get_element()) == monitors

xosc.VersionBase().setVersion(minor=4)
transition = xosc.TransitionDynamics(
    xosc.DynamicsShapes.step,
    xosc.DynamicsDimension.rate,
    1.0,
)
speed_action = xosc.AbsoluteSpeedAction(50.0, transition)
assert speed_action.get_attributes() == {"value": "50.0"}
assert (
    xosc.actions._PrivateActionFactory.parse_privateaction(
        speed_action.get_element()
    )
    == speed_action
)
assert (
    xosc.AbsoluteSpeedAction.parse(speed_action.get_element()) == speed_action
)

set_monitor = xosc.SetMonitorAction("smoke_monitor", True)
assert set_monitor.get_attributes() == {
    "monitorRef": "smoke_monitor",
    "value": "true",
}
assert (
    xosc.actions._GlobalActionFactory.parse_globalaction(
        set_monitor.get_element()
    )
    == set_monitor
)

wrapped_action = xosc.actions._Action("speed", speed_action)
assert wrapped_action.get_attributes() == {"name": "speed"}
assert (
    xosc.actions._Action.parse(wrapped_action.get_element()) == wrapped_action
)

xosc.VersionBase().setVersion(minor=2)
controller_one = xosc.Controller("controller_one", xosc.Properties())
controller_two = xosc.Controller("controller_two", xosc.Properties())
assign_controller = xosc.AssignControllerAction(
    xosc.ObjectController(name="object_controller", controller=controller_one)
)
controller_action = xosc.ControllerAction(assign_controller)
controller_action.assignControllerAction.controller = controller_two
assert (
    xosc.ControllerAction.parse(controller_action.get_element())
    == controller_action
)

with tempfile.TemporaryDirectory() as temporary_directory:
    road = xodr.create_road(xodr.Line(10.0), 1, 1, 1)
    network = xodr.OpenDrive("formatted-smoke")
    network.add_road(road)
    network.adjust_roads_and_lanes()
    output = pathlib.Path(temporary_directory) / "formatted.xodr"
    network.write_xml(str(output))
    text = output.read_text(encoding="utf-8")
    assert text.startswith("<?xml version='1.0' encoding='utf-8'?>\n")
    assert "\n    <header " in text
    assert "\n    <road " in text
    assert "\n        <planView>" in text

print("scenariogeneration XOSC smoke tests passed")
