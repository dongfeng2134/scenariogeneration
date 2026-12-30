use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("sg-cli-{}-{nanos}-{name}", std::process::id()))
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_scenariogeneration"))
        .args(args)
        .output()
        .expect("CLI should start")
}

#[test]
fn generates_validates_and_inspects_a_straight_road() {
    let output = temp_path("road.xodr");
    let generated = run(&[
        "xodr",
        "straight-road",
        "--name",
        "integration",
        "--id",
        "1",
        "--length",
        "100",
        "--output",
        output.to_str().expect("temp path is UTF-8"),
    ]);
    assert!(generated.status.success());

    let validated = run(&[
        "validate",
        output.to_str().expect("temp path is UTF-8"),
        "--kind",
        "xodr",
        "--json",
    ]);
    assert!(validated.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&validated.stdout).expect("validation output is JSON");
    assert_eq!(value["kind"], "xodr");
    assert_eq!(value["version"], "1.9");
    assert_eq!(value["valid"], true);

    let inspected = run(&[
        "inspect",
        output.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert!(inspected.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&inspected.stdout).expect("inspection output is JSON");
    assert_eq!(value["kind"], "xodr");
    assert_eq!(value["root"], "OpenDRIVE");
    assert!(value["size_bytes"].as_u64().is_some());

    let _ = fs::remove_file(output);
}

#[test]
fn validation_reports_invalid_schema_with_exit_one() {
    let invalid = temp_path("invalid.xosc");
    fs::write(&invalid, "<OpenSCENARIO><FileHeader/></OpenSCENARIO>")
        .expect("write invalid fixture");
    let result = run(&[
        "validate",
        invalid.to_str().expect("temp path is UTF-8"),
        "--kind",
        "xosc",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(1));
    let value: serde_json::Value =
        serde_json::from_slice(&result.stdout).expect("validation output is JSON");
    assert_eq!(value["valid"], false);
    assert!(value["error"].as_str().is_some());
    let _ = fs::remove_file(invalid);
}

#[test]
fn validation_reports_malformed_xml_with_exit_two() {
    let malformed = temp_path("malformed.xosc");
    fs::write(&malformed, "<OpenSCENARIO><FileHeader></OpenSCENARIO>")
        .expect("write malformed XML fixture");
    let result = run(&[
        "validate",
        malformed.to_str().expect("temp path is UTF-8"),
        "--kind",
        "xosc",
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("failed to parse XML"));
    let _ = fs::remove_file(malformed);
}

#[test]
fn format_check_detects_and_rewrites_unformatted_xml() {
    let input = temp_path("unformatted.xml");
    fs::write(&input, "<root><item>value</item></root>").expect("write XML fixture");
    let input_path = input.to_str().expect("temp path is UTF-8");

    let check = run(&["format", input_path, "--check"]);
    assert_eq!(check.status.code(), Some(1));

    let rewrote = run(&["format", input_path, "--in-place"]);
    assert!(rewrote.status.success());
    let formatted = fs::read_to_string(&input).expect("read formatted XML");
    assert!(formatted.starts_with("<?xml version='1.0' encoding='utf-8'?>\n"));
    assert!(formatted.contains("\n    <item>value</item>\n"));

    let check = run(&["format", input_path, "--check"]);
    assert!(check.status.success());
    let _ = fs::remove_file(input);
}

#[test]
fn version_json_lists_supported_standards_and_commands() {
    let result = run(&["version", "--json"]);
    assert!(result.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&result.stdout).expect("version output is JSON");
    assert_eq!(value["standards"]["xosc"][3], "1.3.1");
    assert_eq!(value["standards"]["xodr"][1], "1.9");
    assert!(
        value["commands"]
            .as_array()
            .expect("commands is an array")
            .iter()
            .any(|command| command == "validate")
    );
}
