use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::{Value, json};
use sg_engine::format::{compact_xml, pretty_xml};
use sg_engine::xodr::{LaneSide, Line, OpenDrive, create_road, std_roadmark_solid};

const SKILL_NAME: &str = "scenariogeneration";
const SKILL_FILES: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../../../../skills/scenariogeneration/SKILL.md"),
    ),
    (
        "references/cli.md",
        include_str!("../../../../skills/scenariogeneration/references/cli.md"),
    ),
    (
        "references/library.md",
        include_str!("../../../../skills/scenariogeneration/references/library.md"),
    ),
];

#[derive(Debug, Parser)]
#[command(
    name = "scenariogeneration",
    version,
    about = "Validate, inspect, format, and create OpenSCENARIO/OpenDRIVE XML"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Validate XML against the embedded XSD schemas.
    Validate(ValidateArgs),
    /// Validate multiple XML files in one process, reusing the schema cache.
    ValidateMany(ValidateManyArgs),
    /// Print a stable structural summary of an XML document.
    Inspect(InspectArgs),
    /// Pretty-print or compact an XML document.
    Format(FormatArgs),
    /// OpenDRIVE authoring helpers.
    Xodr {
        #[command(subcommand)]
        command: XodrCommand,
    },
    /// Install or update the bundled Agent Skill.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },
    /// Print CLI, engine, and supported-standard information.
    Version(VersionArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum XmlKind {
    Auto,
    Xosc,
    Xodr,
}

#[derive(Debug, Args)]
struct ValidateArgs {
    /// XML file, or `-` to read stdin.
    input: String,
    #[arg(long, value_enum, default_value_t = XmlKind::Auto)]
    kind: XmlKind,
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct ValidateManyArgs {
    /// XML files to validate.
    #[arg(value_name = "INPUT", required = true)]
    inputs: Vec<String>,
    #[arg(long, value_enum, default_value_t = XmlKind::Auto)]
    kind: XmlKind,
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct InspectArgs {
    /// XML file, or `-` to read stdin.
    input: String,
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Args)]
struct FormatArgs {
    /// XML file, or `-` to read stdin.
    input: String,
    /// Write to this path (`-` writes to stdout).
    #[arg(long, conflicts_with = "in_place")]
    output: Option<String>,
    /// Rewrite the input file in place.
    #[arg(long, conflicts_with = "output")]
    in_place: bool,
    /// Emit compact XML instead of four-space pretty printing.
    #[arg(long)]
    compact: bool,
    /// Omit the XML declaration.
    #[arg(long)]
    no_declaration: bool,
    /// Exit 1 if formatting would change the input; do not write output.
    #[arg(long, conflicts_with_all = ["output", "in_place"])]
    check: bool,
}

#[derive(Debug, Subcommand)]
enum XodrCommand {
    /// Create a one-road OpenDRIVE document and validate it.
    StraightRoad(StraightRoadArgs),
}

#[derive(Debug, Subcommand)]
enum SkillCommand {
    /// Install the bundled scenariogeneration Agent Skill.
    Install(SkillInstallArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum SkillAgent {
    Codex,
    Claude,
    All,
}

#[derive(Debug, Args)]
struct SkillInstallArgs {
    /// Install for Codex (default), Claude, or both.
    #[arg(long, value_enum, conflicts_with = "dest")]
    agent: Option<SkillAgent>,
    /// Exact destination directory for the skill.
    #[arg(long, value_name = "DIR")]
    dest: Option<String>,
    /// Overwrite managed files in an existing installation.
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct StraightRoadArgs {
    #[arg(long)]
    name: String,
    #[arg(long)]
    id: i32,
    #[arg(long)]
    length: f64,
    #[arg(long, default_value_t = 1)]
    left_lanes: i32,
    #[arg(long, default_value_t = 1)]
    right_lanes: i32,
    #[arg(long, default_value_t = 3.0)]
    lane_width: f64,
    /// Write to this path (`-` writes to stdout).
    #[arg(long)]
    output: Option<String>,
    /// Emit compact XML instead of four-space pretty printing.
    #[arg(long)]
    compact: bool,
}

#[derive(Debug, Args)]
struct VersionArgs {
    #[arg(long)]
    json: bool,
}

#[derive(Debug)]
struct XmlInfo {
    kind: &'static str,
    standard: Option<&'static str>,
    root: String,
    revision: Option<(String, String)>,
    version: Option<String>,
    size_bytes: usize,
    top_level: Vec<(String, usize)>,
}

#[derive(Debug)]
struct ValidationReport {
    path: String,
    kind: &'static str,
    standard: Option<&'static str>,
    revision: Option<(String, String)>,
    version: Option<String>,
    valid: bool,
    error: Option<String>,
    exit_code: u8,
}

impl ValidationReport {
    fn json(&self, include_exit_code: bool) -> Value {
        let revision = self
            .revision
            .as_ref()
            .map(|(major, minor)| json!({ "major": major, "minor": minor }));
        let mut value = json!({
            "path": self.path,
            "kind": self.kind,
            "standard": self.standard,
            "version": self.version,
            "revision": revision,
            "valid": self.valid,
            "error": self.error,
        });
        if include_exit_code {
            value["exit_code"] = json!(self.exit_code);
        }
        value
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<u8, String> {
    match cli.command {
        Command::Validate(args) => validate(args),
        Command::ValidateMany(args) => validate_many(args),
        Command::Inspect(args) => inspect(args),
        Command::Format(args) => format_xml(args),
        Command::Xodr { command } => match command {
            XodrCommand::StraightRoad(args) => straight_road(args),
        },
        Command::Skill { command } => match command {
            SkillCommand::Install(args) => install_skill(args),
        },
        Command::Version(args) => version(args),
    }
}

fn validate(args: ValidateArgs) -> Result<u8, String> {
    let xml = read_input(&args.input)?;
    let report = validate_xml(&args.input, &xml, args.kind)?;
    if args.json {
        print_json(report.json(false))?;
    } else {
        print_validation_text(&report, false);
    }
    Ok(report.exit_code)
}

fn validate_many(args: ValidateManyArgs) -> Result<u8, String> {
    let mut reports = Vec::with_capacity(args.inputs.len());
    let mut exit_code = 0u8;
    for input in &args.inputs {
        let report = match read_input(input) {
            Ok(xml) => match validate_xml(input, &xml, args.kind) {
                Ok(report) => report,
                Err(error) => validation_error_report(input, error),
            },
            Err(error) => validation_error_report(input, error),
        };
        exit_code = exit_code.max(report.exit_code);
        reports.push(report);
    }
    if args.json {
        print_json(Value::Array(
            reports.iter().map(|report| report.json(true)).collect(),
        ))?;
    } else {
        for report in &reports {
            print_validation_text(report, true);
        }
    }
    Ok(exit_code)
}

fn validate_xml(
    path: &str,
    xml: &str,
    requested_kind: XmlKind,
) -> Result<ValidationReport, String> {
    let header = sg_engine::inspect_xml_header(xml).map_err(|error| error.to_string())?;
    let (kind, standard) = classify_root(header.root());
    let root = header.root().to_owned();
    let revision = header
        .revision()
        .map(|(major, minor)| (major.to_owned(), minor.to_owned()));
    let version = revision
        .as_ref()
        .and_then(|(major, minor)| version_label(kind, major, minor));
    let requested = match requested_kind {
        XmlKind::Auto => None,
        XmlKind::Xosc => Some("xosc"),
        XmlKind::Xodr => Some("xodr"),
    };
    let mut report = ValidationReport {
        path: path.to_owned(),
        kind,
        standard,
        revision,
        version,
        valid: false,
        error: None,
        exit_code: 1,
    };
    if let Some(requested) = requested
        && report.kind != requested
    {
        report.error = Some(format!("expected {requested} XML, found root `{root}`"));
        return Ok(report);
    }
    if report.kind == "unknown" {
        report.error = Some(format!(
            "unsupported XML root `{root}`; expected OpenSCENARIO or OpenDRIVE"
        ));
        return Ok(report);
    }
    match sg_engine::validate_xml_header(xml, &header) {
        Ok(true) => {
            report.valid = true;
            report.exit_code = 0;
        }
        Ok(false) => {
            report.error = Some("XML does not conform to the embedded XSD schema".to_owned());
        }
        Err(error) if error.code() == sg_engine::ErrorCode::Xml => {
            return Err(error.to_string());
        }
        Err(error) => {
            report.error = Some(error.to_string());
        }
    }
    Ok(report)
}

fn validation_error_report(path: &str, error: String) -> ValidationReport {
    ValidationReport {
        path: path.to_owned(),
        kind: "unknown",
        standard: None,
        revision: None,
        version: None,
        valid: false,
        error: Some(error),
        exit_code: 2,
    }
}

fn print_validation_text(report: &ValidationReport, batch: bool) {
    if report.exit_code == 2 {
        println!(
            "error: {}: {}",
            report.path,
            report.error.as_deref().unwrap_or("validation failed")
        );
    } else if report.valid {
        if batch {
            println!(
                "valid: {} ({kind} {})",
                report.path,
                report.version.as_deref().unwrap_or("unknown version"),
                kind = report.kind
            );
        } else {
            println!(
                "valid: {} {}",
                report.kind,
                report.version.as_deref().unwrap_or("unknown version")
            );
        }
    } else if batch {
        println!(
            "invalid: {}: {}",
            report.path,
            report.error.as_deref().unwrap_or("validation failed")
        );
    } else {
        println!(
            "invalid: {} {}: {}",
            report.kind,
            report.version.as_deref().unwrap_or("unknown version"),
            report.error.as_deref().unwrap_or("validation failed")
        );
    }
}

fn inspect(args: InspectArgs) -> Result<u8, String> {
    let xml = read_input(&args.input)?;
    let info = inspect_xml(&xml)?;
    if args.json {
        let revision = info
            .revision
            .as_ref()
            .map(|(major, minor)| json!({ "major": major, "minor": minor }));
        let top_level: Vec<Value> = info
            .top_level
            .iter()
            .map(|(name, count)| json!({ "name": name, "count": count }))
            .collect();
        print_json(json!({
            "path": args.input,
            "kind": info.kind,
            "standard": info.standard,
            "version": info.version,
            "revision": revision,
            "root": info.root,
            "size_bytes": info.size_bytes,
            "top_level": top_level,
        }))?;
    } else {
        println!(
            "format: {} ({})",
            info.standard.unwrap_or("unknown"),
            info.kind
        );
        println!(
            "version: {}",
            info.version.as_deref().unwrap_or("unknown version")
        );
        println!("root: {}", info.root);
        println!("size: {} bytes", info.size_bytes);
        if !info.top_level.is_empty() {
            let counts = info
                .top_level
                .iter()
                .map(|(name, count)| format!("{name} x{count}"))
                .collect::<Vec<_>>()
                .join(", ");
            println!("top-level: {counts}");
        }
    }
    Ok(0)
}

fn format_xml(args: FormatArgs) -> Result<u8, String> {
    let xml = read_input(&args.input)?;
    let rendered = render_xml(&xml, !args.compact, !args.no_declaration)?;
    if args.check {
        if rendered == xml {
            return Ok(0);
        }
        eprintln!("format differs: {}", args.input);
        return Ok(1);
    }
    if args.in_place {
        if args.input == "-" {
            return Err("--in-place cannot be used with stdin".to_owned());
        }
        write_file(&args.input, &rendered)?;
    } else {
        write_destination(args.output.as_deref(), &rendered)?;
    }
    Ok(0)
}

fn straight_road(args: StraightRoadArgs) -> Result<u8, String> {
    if !args.length.is_finite() || args.length <= 0.0 {
        return Err("--length must be a positive finite number".to_owned());
    }
    if !args.lane_width.is_finite() || args.lane_width <= 0.0 {
        return Err("--lane-width must be a positive finite number".to_owned());
    }
    if args.left_lanes < 0 || args.right_lanes < 0 {
        return Err("lane counts must be non-negative".to_owned());
    }
    let mut open_drive = OpenDrive::new(&args.name, "1", "9", None::<String>);
    let road = create_road(
        Line::new(args.length),
        args.id,
        LaneSide::Constant(args.left_lanes),
        LaneSide::Constant(args.right_lanes),
        -1,
        Some(std_roadmark_solid()),
        args.lane_width,
        None,
    )
    .map_err(|error| error.to_string())?;
    open_drive
        .add_road(road)
        .map_err(|error| error.to_string())?;
    open_drive
        .adjust_roads_and_lanes()
        .map_err(|error| error.to_string())?;
    let element = open_drive.to_element().map_err(|error| error.to_string())?;
    let xml = element.to_xml().map_err(|error| error.to_string())?;
    let rendered = render_xml(&xml, !args.compact, true)?;
    let valid =
        sg_engine::xodr::validate_schema_xml(&rendered).map_err(|error| error.to_string())?;
    if !valid {
        return Err("generated OpenDRIVE failed embedded schema validation".to_owned());
    }
    write_destination(args.output.as_deref(), &rendered)?;
    Ok(0)
}

fn install_skill(args: SkillInstallArgs) -> Result<u8, String> {
    let destinations = if let Some(destination) = args.dest {
        vec![PathBuf::from(destination)]
    } else {
        match args.agent.unwrap_or(SkillAgent::Codex) {
            SkillAgent::Codex => vec![agent_skill_destination("CODEX_HOME", ".codex", "Codex")?],
            SkillAgent::Claude => vec![agent_skill_destination(
                "CLAUDE_CONFIG_DIR",
                ".claude",
                "Claude",
            )?],
            SkillAgent::All => vec![
                agent_skill_destination("CODEX_HOME", ".codex", "Codex")?,
                agent_skill_destination("CLAUDE_CONFIG_DIR", ".claude", "Claude")?,
            ],
        }
    };
    for destination in &destinations {
        if destination.exists() {
            if !destination.is_dir() {
                return Err(format!(
                    "skill destination `{}` is not a directory",
                    destination.display()
                ));
            }
            if !args.force {
                return Err(format!(
                    "skill is already installed at `{}`; pass --force to update it",
                    destination.display()
                ));
            }
        }
    }
    for destination in &destinations {
        for (relative, content) in SKILL_FILES {
            let path = destination.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("failed to create `{}`: {error}", parent.display()))?;
            }
            fs::write(&path, content)
                .map_err(|error| format!("failed to write `{}`: {error}", path.display()))?;
        }
        println!(
            "installed scenariogeneration skill to {}",
            destination.display()
        );
    }
    Ok(0)
}

fn agent_skill_destination(
    environment: &str,
    default_directory: &str,
    agent: &str,
) -> Result<PathBuf, String> {
    let config_root = std::env::var_os(environment)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|home| home.join(default_directory)))
        .ok_or_else(|| {
            format!("could not determine the {agent} configuration directory; pass --dest <DIR>")
        })?;
    Ok(config_root.join("skills").join(SKILL_NAME))
}

fn home_dir() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"]
        .into_iter()
        .find_map(|name| std::env::var_os(name).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
        .or_else(|| {
            let mut home = PathBuf::from(std::env::var_os("HOMEDRIVE")?);
            home.push(std::env::var_os("HOMEPATH")?);
            Some(home)
        })
}

fn version(args: VersionArgs) -> Result<u8, String> {
    let value = json!({
        "name": "scenariogeneration",
        "version": env!("CARGO_PKG_VERSION"),
        "engine": format!("sg-engine {}", env!("CARGO_PKG_VERSION")),
        "standards": {
            "xosc": ["1.0", "1.1", "1.2", "1.3.1", "1.4"],
            "xodr": ["1.8", "1.9"]
        },
        "commands": ["validate", "validate-many", "inspect", "format", "xodr straight-road", "skill install", "version"]
    });
    if args.json {
        print_json(value)?;
    } else {
        println!("scenariogeneration CLI {}", env!("CARGO_PKG_VERSION"));
        println!("engine: sg-engine {}", env!("CARGO_PKG_VERSION"));
        println!("OpenSCENARIO: 1.0, 1.1, 1.2, 1.3.1, 1.4");
        println!("OpenDRIVE: 1.8, 1.9");
    }
    Ok(0)
}

fn inspect_xml(xml: &str) -> Result<XmlInfo, String> {
    let document =
        roxmltree::Document::parse(xml).map_err(|error| format!("failed to parse XML: {error}"))?;
    let root = document.root_element();
    let root_name = root.tag_name().name().to_owned();
    let (kind, standard, header_name) = match root_name.as_str() {
        "OpenSCENARIO" => ("xosc", Some("OpenSCENARIO"), Some("FileHeader")),
        "OpenDRIVE" => ("xodr", Some("OpenDRIVE"), Some("header")),
        _ => ("unknown", None, None),
    };
    let mut revision = None;
    let mut version = None;
    if let Some(header_name) = header_name
        && let Some(header) = root
            .children()
            .find(|child| child.is_element() && child.has_tag_name(header_name))
    {
        let major = header.attribute("revMajor").map(str::to_owned);
        let minor = header.attribute("revMinor").map(str::to_owned);
        if let (Some(major), Some(minor)) = (major, minor) {
            version = version_label(kind, &major, &minor);
            revision = Some((major, minor));
        }
    }
    let mut top_level: Vec<(String, usize)> = Vec::new();
    for child in root.children().filter(roxmltree::Node::is_element) {
        let name = child.tag_name().name().to_owned();
        if let Some((_, count)) = top_level.iter_mut().find(|(known, _)| *known == name) {
            *count += 1;
        } else {
            top_level.push((name, 1));
        }
    }
    Ok(XmlInfo {
        kind,
        standard,
        root: root_name,
        revision,
        version,
        size_bytes: xml.len(),
        top_level,
    })
}

fn classify_root(root: &str) -> (&'static str, Option<&'static str>) {
    match root {
        "OpenSCENARIO" => ("xosc", Some("OpenSCENARIO")),
        "OpenDRIVE" => ("xodr", Some("OpenDRIVE")),
        _ => ("unknown", None),
    }
}

fn version_label(kind: &str, major: &str, minor: &str) -> Option<String> {
    match (kind, major, minor) {
        ("xosc", "1", "3") => Some("1.3.1".to_owned()),
        ("xosc" | "xodr", "1", minor) => Some(format!("1.{minor}")),
        _ => Some(format!("{major}.{minor}")),
    }
}

fn render_xml(xml: &str, pretty: bool, declaration: bool) -> Result<String, String> {
    if pretty {
        pretty_xml(xml, declaration).map_err(|error| error.to_string())
    } else {
        compact_xml(xml, declaration).map_err(|error| error.to_string())
    }
}

fn read_input(input: &str) -> Result<String, String> {
    if input == "-" {
        let mut xml = String::new();
        io::stdin()
            .read_to_string(&mut xml)
            .map_err(|error| format!("failed to read stdin: {error}"))?;
        return Ok(xml);
    }
    fs::read_to_string(input).map_err(|error| format!("failed to read `{input}`: {error}"))
}

fn write_destination(destination: Option<&str>, rendered: &str) -> Result<(), String> {
    match destination {
        None | Some("-") => {
            print!("{rendered}");
            Ok(())
        }
        Some(destination) => write_file(destination, rendered),
    }
}

fn write_file(path: &str, rendered: &str) -> Result<(), String> {
    let path = Path::new(path);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("failed to create `{}`: {error}", parent.display()))?;
    }
    fs::write(path, rendered)
        .map_err(|error| format!("failed to write `{}`: {error}", path.display()))
}

fn print_json(value: Value) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(&value)
            .map_err(|error| format!("failed to serialize JSON: {error}"))?
    );
    Ok(())
}
