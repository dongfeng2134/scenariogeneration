use sg_engine::xosc::{OpenScenarioVersion, ParameterType, Variable, VariableDeclarations};
use sg_engine::{ErrorCode, ErrorDetail};

#[test]
fn serializes_variable_values_without_python_bool_normalization() {
    let variable = Variable::new("v_bool", ParameterType::boolean(), "True");

    let rendered = variable
        .to_xml(OpenScenarioVersion::new(1, 2))
        .expect("variable must serialize");

    assert_eq!(
        rendered.xml(),
        concat!(
            "<VariableDeclaration name=\"v_bool\" ",
            "variableType=\"boolean\" value=\"True\"/>"
        )
    );
}

#[test]
fn exposes_parameter_type_warnings_for_variables() {
    let variable = Variable::new("v_legacy", ParameterType::integer(), "7");
    let rendered = variable
        .to_xml(OpenScenarioVersion::new(1, 2))
        .expect("legacy integer type still serializes");

    assert_eq!(rendered.warnings().len(), 1);
    assert_eq!(
        rendered.warnings()[0].message(),
        concat!(
            "ParameterType.integer is not part of OpenSCENARIO V1.2, ",
            "was deprecated in V1.1 and replaced with: int"
        )
    );
}

#[test]
fn rejects_variables_before_open_scenario_1_2() {
    let variable = Variable::new("v", ParameterType::string(), "x");
    for version in [
        OpenScenarioVersion::new(1, 0),
        OpenScenarioVersion::new(1, 1),
    ] {
        let error = variable
            .to_xml(version)
            .expect_err("variables require OpenSCENARIO 1.2");
        assert_eq!(error.code(), ErrorCode::VersionFeature);
        assert_eq!(error.message(), "Variables were introduced in OSC 1.2");
    }

    let error = VariableDeclarations::new()
        .to_xml(OpenScenarioVersion::new(1, 1))
        .expect_err("VariableDeclarations requires OpenSCENARIO 1.2");
    assert_eq!(error.message(), "Variables were introduced in OSC 1.2");
}

#[test]
fn serializes_empty_variable_declarations_in_open_scenario_1_2() {
    let rendered = VariableDeclarations::new()
        .to_xml(OpenScenarioVersion::new(1, 2))
        .expect("empty declarations are valid in 1.2");

    assert_eq!(
        rendered.xml(),
        "<VariableDeclarations></VariableDeclarations>"
    );
}

#[test]
fn variable_declarations_round_trip() {
    let mut declarations = VariableDeclarations::new();
    declarations
        .add_variable(Variable::new("v_bool", ParameterType::boolean(), "True"))
        .add_variable(Variable::new("v_double", ParameterType::double(), "0.01"));
    let rendered = declarations
        .to_xml(OpenScenarioVersion::new(1, 2))
        .expect("declarations must serialize");

    let parsed = VariableDeclarations::parse_xml(rendered.xml())
        .expect("serialized declarations must parse");
    assert_eq!(parsed, declarations);
}

#[test]
fn parse_reports_structured_invalid_variable_type() {
    let error = VariableDeclarations::parse_xml(concat!(
        "<VariableDeclarations><VariableDeclaration ",
        "name=\"v\" variableType=\"bad\" value=\"x\"/>",
        "</VariableDeclarations>"
    ))
    .expect_err("bad variable type must fail");

    assert_eq!(error.code(), ErrorCode::InvalidEnum);
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::InvalidEnum {
            enum_name: "ParameterType".to_owned(),
            value: "bad".to_owned(),
        })
    );
}
