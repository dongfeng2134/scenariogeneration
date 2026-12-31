use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const VALID_XOSC: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
    "<OpenSCENARIO>",
    "<FileHeader revMajor=\"1\" revMinor=\"4\" date=\"2026-12-30T00:00:00\" ",
    "description=\"functional test\" author=\"Codex\"/>",
    "<ParameterDeclarations/><CatalogLocations/><RoadNetwork/><Entities/>",
    "<Storyboard><Init><Actions/></Init></Storyboard>",
    "</OpenSCENARIO>"
);

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "sg-cli-functional-{}-{nanos}-{name}",
        std::process::id()
    ))
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scenariogeneration"))
        .args(args)
        .output()
        .expect("CLI should start")
}

fn run_stdin(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scenariogeneration"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI should start");
    child
        .stdin
        .take()
        .expect("stdin should be piped")
        .write_all(input.as_bytes())
        .expect("write stdin");
    child.wait_with_output().expect("wait for CLI")
}

fn json_output(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("stdout should be JSON")
}

#[test]
fn version_reports_release_version_and_exact_command_inventory() {
    let output = run(&["version", "--json"]);
    assert!(output.status.success());
    let value = json_output(&output);
    assert_eq!(value["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        value["engine"],
        format!("sg-engine {}", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        value["commands"],
        serde_json::json!([
            "validate",
            "validate-many",
            "inspect",
            "format",
            "xodr straight-road",
            "skill install",
            "version"
        ])
    );
}

#[test]
fn validate_auto_detects_formats_and_reads_stdin() {
    let road = temp_path("auto-road.xodr");
    let generated = run(&[
        "xodr",
        "straight-road",
        "--name",
        "functional",
        "--id",
        "1",
        "--length",
        "10",
        "--output",
        road.to_str().expect("temp path is UTF-8"),
    ]);
    assert!(generated.status.success());

    let road_result = run(&[
        "validate",
        road.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert!(road_result.status.success());
    let road_json = json_output(&road_result);
    assert_eq!(road_json["kind"], "xodr");
    assert_eq!(road_json["version"], "1.9");
    assert_eq!(road_json["valid"], true);

    let scenario_result = run_stdin(&["validate", "-", "--json"], VALID_XOSC);
    assert!(scenario_result.status.success());
    let scenario_json = json_output(&scenario_result);
    assert_eq!(scenario_json["kind"], "xosc");
    assert_eq!(scenario_json["version"], "1.4");
    assert_eq!(scenario_json["valid"], true);

    let _ = fs::remove_file(road);
}

#[test]
fn validate_reports_kind_mismatch_and_unsupported_roots_as_invalid() {
    let road = temp_path("mismatch-road.xodr");
    fs::write(
        &road,
        "<OpenDRIVE><header revMajor=\"1\" revMinor=\"9\"/></OpenDRIVE>",
    )
    .expect("write road fixture");
    let mismatch = run(&[
        "validate",
        road.to_str().expect("temp path is UTF-8"),
        "--kind",
        "xosc",
        "--json",
    ]);
    assert_eq!(mismatch.status.code(), Some(1));
    let mismatch_json = json_output(&mismatch);
    assert_eq!(mismatch_json["kind"], "xodr");
    assert_eq!(mismatch_json["valid"], false);
    assert!(
        mismatch_json["error"]
            .as_str()
            .is_some_and(|error| error.contains("expected xosc XML"))
    );

    let unknown = temp_path("unknown.xml");
    fs::write(&unknown, "<Other/>").expect("write unknown root");
    let unsupported = run(&[
        "validate",
        unknown.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert_eq!(unsupported.status.code(), Some(1));
    let unsupported_json = json_output(&unsupported);
    assert_eq!(unsupported_json["kind"], "unknown");
    assert_eq!(unsupported_json["standard"], serde_json::Value::Null);
    assert!(
        unsupported_json["error"]
            .as_str()
            .is_some_and(|error| error.contains("unsupported XML root"))
    );

    let _ = fs::remove_file(road);
    let _ = fs::remove_file(unknown);
}

#[test]
fn validate_rejects_malformed_attributes_and_entities_with_exit_two() {
    for fixture in [
        "<OpenDRIVE bad==x/>",
        "<OpenDRIVE a=\"1\" a=\"2\"/>",
        "<OpenDRIVE a=\"&unknown;\"/>",
        "<OpenDRIVE><header/></OpenDRIVE><extra/>",
    ] {
        let path = temp_path("malformed.xml");
        fs::write(&path, fixture).expect("write malformed fixture");
        let result = run(&[
            "validate",
            path.to_str().expect("temp path is UTF-8"),
            "--kind",
            "xosc",
            "--json",
        ]);
        assert_eq!(result.status.code(), Some(2), "fixture: {fixture}");
        assert!(result.stdout.is_empty(), "fixture: {fixture}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("failed to parse XML"),
            "fixture: {fixture}, stderr: {stderr}"
        );
        let _ = fs::remove_file(path);
    }
}

#[test]
fn validate_many_preserves_order_across_mixed_formats() {
    let scenario = temp_path("mixed.xosc");
    let road = temp_path("mixed.xodr");
    fs::write(&scenario, VALID_XOSC).expect("write scenario fixture");
    fs::write(
        &road,
        "<OpenDRIVE><header revMajor=\"1\" revMinor=\"9\"/></OpenDRIVE>",
    )
    .expect("write road fixture");

    let result = run(&[
        "validate-many",
        road.to_str().expect("temp path is UTF-8"),
        scenario.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(1));
    let reports = json_output(&result);
    let reports = reports.as_array().expect("batch result is an array");
    assert_eq!(reports.len(), 2);
    assert_eq!(reports[0]["path"], road.to_string_lossy().as_ref());
    assert_eq!(reports[0]["kind"], "xodr");
    assert_eq!(reports[0]["exit_code"], 1);
    assert_eq!(reports[1]["path"], scenario.to_string_lossy().as_ref());
    assert_eq!(reports[1]["kind"], "xosc");
    assert_eq!(reports[1]["valid"], true);
    assert_eq!(reports[1]["exit_code"], 0);

    let _ = fs::remove_file(scenario);
    let _ = fs::remove_file(road);
}

#[test]
fn inspect_reports_ordered_top_level_counts_and_rejects_malformed_xml() {
    let input = temp_path("counts.xosc");
    let xml = concat!(
        "<OpenSCENARIO><FileHeader revMajor=\"1\" revMinor=\"4\"/>",
        "<ParameterDeclarations/><ParameterDeclarations/><Entities/></OpenSCENARIO>"
    );
    fs::write(&input, xml).expect("write inspect fixture");
    let output = run(&[
        "inspect",
        input.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert!(output.status.success());
    let value = json_output(&output);
    assert_eq!(value["kind"], "xosc");
    assert_eq!(value["version"], "1.4");
    assert_eq!(value["size_bytes"], xml.len());
    assert_eq!(
        value["top_level"],
        serde_json::json!([
            { "name": "FileHeader", "count": 1 },
            { "name": "ParameterDeclarations", "count": 2 },
            { "name": "Entities", "count": 1 }
        ])
    );

    let malformed = temp_path("inspect-malformed.xosc");
    fs::write(&malformed, "<OpenSCENARIO><FileHeader></OpenSCENARIO>").expect("write malformed");
    let failed = run(&[
        "inspect",
        malformed.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert_eq!(failed.status.code(), Some(2));
    assert!(failed.stdout.is_empty());

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(malformed);
}

#[test]
fn format_supports_compact_no_declaration_stdout_and_in_place_checks() {
    let input = temp_path("format.xml");
    let output = temp_path("formatted.xml");
    let xml = "<root><item>value</item></root>";
    fs::write(&input, xml).expect("write format fixture");
    let input_path = input.to_str().expect("temp path is UTF-8");
    let output_path = output.to_str().expect("temp path is UTF-8");

    let compact = run(&[
        "format",
        input_path,
        "--output",
        "-",
        "--compact",
        "--no-declaration",
    ]);
    assert!(compact.status.success());
    assert_eq!(String::from_utf8_lossy(&compact.stdout), xml);

    let written = run(&["format", input_path, "--output", output_path, "--compact"]);
    assert!(written.status.success());
    let compact_file = fs::read_to_string(&output).expect("read compact output");
    assert!(compact_file.starts_with("<?xml version='1.0' encoding='utf-8'?>\n"));
    assert!(compact_file.contains("<root><item>value</item></root>"));

    let differs = run(&["format", input_path, "--check"]);
    assert_eq!(differs.status.code(), Some(1));
    let rewritten = run(&["format", input_path, "--in-place"]);
    assert!(rewritten.status.success());
    let checked = run(&["format", input_path, "--check"]);
    assert!(checked.status.success());

    let _ = fs::remove_file(input);
    let _ = fs::remove_file(output);
}

#[test]
fn format_rejects_in_place_stdin_and_missing_input() {
    let in_place = run_stdin(&["format", "-", "--in-place"], "<root/>");
    assert_eq!(in_place.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&in_place.stderr).contains("--in-place"));

    let missing = temp_path("missing-format.xml");
    let result = run(&[
        "format",
        missing.to_str().expect("temp path is UTF-8"),
        "--output",
        "-",
    ]);
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("failed to read"));
}

#[test]
fn straight_road_supports_stdout_and_rejects_invalid_geometry() {
    let generated = run(&[
        "xodr",
        "straight-road",
        "--name",
        "stdout-road",
        "--id",
        "7",
        "--length",
        "25",
        "--compact",
    ]);
    assert!(generated.status.success());
    let xml = String::from_utf8_lossy(&generated.stdout);
    assert!(xml.starts_with("<?xml version='1.0' encoding='utf-8'?>\n"));
    assert!(xml.contains("<OpenDRIVE>"));
    assert!(xml.contains("<road rule=\"RHT\" id=\"7\""));
    assert!(!xml.contains("\n    <header"));

    for args in [
        vec!["--length", "0"],
        vec!["--length", "NaN"],
        vec!["--lane-width", "0"],
        vec!["--left-lanes=-1"],
    ] {
        let mut command = vec![
            "xodr",
            "straight-road",
            "--name",
            "invalid",
            "--id",
            "1",
            "--length",
            "10",
        ];
        command.extend(args);
        let result = run(&command);
        assert_eq!(result.status.code(), Some(2), "args: {command:?}");
        assert!(
            !String::from_utf8_lossy(&result.stderr).is_empty(),
            "args: {command:?}"
        );
    }
}
