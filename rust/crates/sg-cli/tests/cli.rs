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
    assert!(value.get("exit_code").is_none());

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
fn validate_many_reuses_one_process_and_reports_worst_exit_code() {
    let valid = temp_path("valid-batch.xodr");
    let invalid = temp_path("invalid-batch.xosc");
    let malformed = temp_path("malformed-batch.xosc");
    let missing = temp_path("missing-batch.xosc");
    let generated = run(&[
        "xodr",
        "straight-road",
        "--name",
        "batch",
        "--id",
        "1",
        "--length",
        "10",
        "--output",
        valid.to_str().expect("temp path is UTF-8"),
    ]);
    assert!(generated.status.success());
    fs::write(&invalid, "<OpenSCENARIO><FileHeader/></OpenSCENARIO>")
        .expect("write invalid batch fixture");
    fs::write(&malformed, "<OpenSCENARIO><FileHeader></OpenSCENARIO>")
        .expect("write malformed batch fixture");

    let result = run(&[
        "validate-many",
        valid.to_str().expect("temp path is UTF-8"),
        invalid.to_str().expect("temp path is UTF-8"),
        malformed.to_str().expect("temp path is UTF-8"),
        missing.to_str().expect("temp path is UTF-8"),
        "--json",
    ]);
    assert_eq!(result.status.code(), Some(2));
    let values: serde_json::Value =
        serde_json::from_slice(&result.stdout).expect("batch validation output is JSON");
    let reports = values
        .as_array()
        .expect("batch validation output is an array");
    assert_eq!(reports.len(), 4);
    assert_eq!(reports[0]["valid"], true);
    assert_eq!(reports[0]["exit_code"], 0);
    assert_eq!(reports[1]["valid"], false);
    assert_eq!(reports[1]["exit_code"], 1);
    assert_eq!(reports[2]["valid"], false);
    assert_eq!(reports[2]["exit_code"], 2);
    assert_eq!(reports[3]["valid"], false);
    assert_eq!(reports[3]["exit_code"], 2);
    assert!(
        reports[3]["error"]
            .as_str()
            .is_some_and(|error| error.contains("failed to read"))
    );

    let _ = fs::remove_file(valid);
    let _ = fs::remove_file(invalid);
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
fn skill_install_writes_managed_files_and_requires_force() {
    let root = temp_path("skill-install");
    let custom = root.join("custom-skill");
    let custom_text = custom.to_str().expect("temp path is UTF-8");

    let installed = run(&["skill", "install", "--dest", custom_text]);
    assert!(installed.status.success());
    assert!(custom.join("SKILL.md").is_file());
    assert!(custom.join("references/cli.md").is_file());
    assert!(custom.join("references/library.md").is_file());
    let skill = fs::read_to_string(custom.join("SKILL.md")).expect("read installed skill");
    assert!(skill.contains("scenariogeneration skill install"));

    let duplicate = run(&["skill", "install", "--dest", custom_text]);
    assert_eq!(duplicate.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&duplicate.stderr);
    assert!(stderr.contains("--force"));

    let forced = run(&["skill", "install", "--dest", custom_text, "--force"]);
    assert!(forced.status.success());

    let codex_home = root.join("codex-home");
    let codex = Command::new(env!("CARGO_BIN_EXE_scenariogeneration"))
        .args(["skill", "install", "--agent", "codex"])
        .env("CODEX_HOME", &codex_home)
        .output()
        .expect("CLI should start");
    assert!(codex.status.success());
    assert!(
        codex_home
            .join("skills")
            .join("scenariogeneration")
            .join("SKILL.md")
            .is_file()
    );

    let all_codex_home = root.join("all-codex-home");
    let all_claude_home = root.join("all-claude-home");
    let all = Command::new(env!("CARGO_BIN_EXE_scenariogeneration"))
        .args(["skill", "install", "--agent", "all"])
        .env("CODEX_HOME", &all_codex_home)
        .env("CLAUDE_CONFIG_DIR", &all_claude_home)
        .output()
        .expect("CLI should start");
    assert!(all.status.success());
    assert!(
        all_codex_home
            .join("skills")
            .join("scenariogeneration")
            .join("SKILL.md")
            .is_file()
    );
    assert!(
        all_claude_home
            .join("skills")
            .join("scenariogeneration")
            .join("references")
            .join("cli.md")
            .is_file()
    );

    fs::remove_dir_all(root).expect("clean skill test directory");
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
            .any(|command| command == "validate-many")
    );
    assert!(
        value["commands"]
            .as_array()
            .expect("commands is an array")
            .iter()
            .any(|command| command == "skill install")
    );
}
