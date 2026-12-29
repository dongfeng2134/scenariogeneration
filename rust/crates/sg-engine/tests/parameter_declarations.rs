use sg_engine::xosc::{
    OpenScenarioVersion, Parameter, ParameterDeclarations, ParameterType, Rule, ValueConstraint,
    ValueConstraintGroup, WarningCode,
};
use sg_engine::{ErrorCode, ErrorDetail};

#[test]
fn serializes_parameter_and_boolean_value() {
    let parameter = Parameter::new("p_bool", ParameterType::boolean(), "true");

    let rendered = parameter
        .to_xml(OpenScenarioVersion::latest())
        .expect("parameter must serialize");

    assert_eq!(
        rendered.xml(),
        concat!(
            "<ParameterDeclaration name=\"p_bool\" ",
            "parameterType=\"boolean\" value=\"true\"/>"
        )
    );
    assert!(rendered.warnings().is_empty());
}

#[test]
fn reports_integer_and_int_version_rules() {
    let integer_type = ParameterType::integer();
    let integer = integer_type.wire_name(OpenScenarioVersion::new(1, 2));
    let (name, warnings) = integer.expect("integer is emitted for compatibility");
    assert_eq!(name, "integer");
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code(), WarningCode::DeprecatedFeature);
    assert_eq!(
        warnings[0].message(),
        concat!(
            "ParameterType.integer is not part of OpenSCENARIO V1.2, ",
            "was deprecated in V1.1 and replaced with: int"
        )
    );

    let error = ParameterType::int()
        .wire_name(OpenScenarioVersion::new(1, 1))
        .expect_err("ParameterType.int requires OpenSCENARIO 1.2");
    assert_eq!(error.code(), ErrorCode::VersionFeature);
    assert_eq!(
        error.message(),
        concat!(
            "ParameterType.int is not part of OpenSCENARIO V1.1, ",
            "was introduced in V1.2"
        )
    );
}

#[test]
fn serializes_constraint_groups_and_reports_empty_group_errors() {
    let mut group = ValueConstraintGroup::new();
    group.add_value_constraint(ValueConstraint::new(Rule::equal_to(), "x"));
    let mut parameter = Parameter::new("p_con", ParameterType::string(), "x");
    parameter.add_value_constraint_group(group);

    let rendered = parameter
        .to_xml(OpenScenarioVersion::latest())
        .expect("parameter constraints must serialize");
    assert_eq!(
        rendered.xml(),
        concat!(
            "<ParameterDeclaration name=\"p_con\" parameterType=\"string\" value=\"x\">",
            "<ConstraintGroup><ValueConstraint rule=\"equalTo\" value=\"x\"/>",
            "</ConstraintGroup></ParameterDeclaration>"
        )
    );

    let error = ValueConstraintGroup::new()
        .to_xml(OpenScenarioVersion::latest())
        .expect_err("an empty constraint group is invalid");
    assert_eq!(error.code(), ErrorCode::Validation);
    assert_eq!(
        error.message(),
        "No Value Constraints in the Value Contraint Group"
    );
}

#[test]
fn rejects_constraint_groups_before_open_scenario_1_1() {
    let mut group = ValueConstraintGroup::new();
    group.add_value_constraint(ValueConstraint::new(Rule::equal_to(), "x"));

    let error = group
        .to_xml(OpenScenarioVersion::new(1, 0))
        .expect_err("constraint groups were added in OpenSCENARIO 1.1");
    assert_eq!(error.code(), ErrorCode::VersionFeature);
    assert_eq!(
        error.message(),
        "ValueConstraintGroup was introduced in OpenSCENARIO V1.1"
    );
}

#[test]
fn parameter_declarations_are_omitted_when_empty() {
    let rendered = ParameterDeclarations::new()
        .to_xml(OpenScenarioVersion::latest())
        .expect("empty declarations are representable");
    assert!(rendered.is_none());
}

#[test]
fn parameter_declarations_round_trip() {
    let mut declarations = ParameterDeclarations::new();
    declarations
        .add_parameter(Parameter::new("p_int", ParameterType::int(), "7"))
        .add_parameter(Parameter::new("p_bool", ParameterType::boolean(), "true"));
    let rendered = declarations
        .to_xml(OpenScenarioVersion::new(1, 2))
        .expect("declarations must serialize")
        .expect("non-empty declarations produce an element");

    let parsed = ParameterDeclarations::parse_xml(rendered.xml())
        .expect("serialized declarations must parse");
    assert_eq!(parsed, declarations);
}

#[test]
fn parse_reports_structured_invalid_enum_context() {
    let error = ParameterDeclarations::parse_xml(concat!(
        "<ParameterDeclarations><ParameterDeclaration ",
        "name=\"x\" parameterType=\"bad\" value=\"x\"/>",
        "</ParameterDeclarations>"
    ))
    .expect_err("bad parameter type must fail");

    assert_eq!(error.code(), ErrorCode::InvalidEnum);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::InvalidEnum {
            enum_name: "ParameterType".to_owned(),
            value: "bad".to_owned(),
        })
    );
}
