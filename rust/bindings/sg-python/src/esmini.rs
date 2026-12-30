use std::path::PathBuf;
use std::process::Command;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyModule};

use crate::scenario_generator_binding::PyScenarioGenerator;
use crate::xodr_opendrive::PyOpenDrive;
use crate::xosc_scenario::PyScenario;

fn create_generation_folders(path: &str) -> PyResult<PathBuf> {
    let root = PathBuf::from(path);
    for folder in [root.clone(), root.join("xosc"), root.join("xodr")] {
        std::fs::create_dir_all(&folder)
            .map_err(|error| pyo3::exceptions::PyOSError::new_err(error.to_string()))?;
    }
    Ok(root)
}

fn run_command(program: &PathBuf, args: &[String]) {
    let mut display = vec![program.to_string_lossy().to_string()];
    display.extend(args.iter().cloned());
    println!("Executing:  {}", display.join(" "));
    let status = Command::new(program).args(args).status();
    match status {
        Ok(status) if status.success() => {}
        Ok(_) => println!("An error occurred while trying to execute the scenario"),
        Err(error) => println!("An error occurred while trying to execute the scenario: {error}"),
    }
}

#[pyfunction]
#[pyo3(signature = (
    generator,
    esminipath="esmini",
    window_size="60 60 800 400",
    save_osi=None,
    record=None,
    disable_controllers=false,
    args="",
    index_to_run=None,
    run_with_replayer=false,
    generation_path="generated",
    resource_path=None,
    timestep=None,
    car_density=15,
    headless=false
))]
#[expect(clippy::too_many_arguments)]
fn esmini(
    generator: &Bound<'_, PyAny>,
    esminipath: &str,
    window_size: &str,
    save_osi: Option<&str>,
    record: Option<&str>,
    disable_controllers: bool,
    args: &str,
    index_to_run: Option<&Bound<'_, PyAny>>,
    run_with_replayer: bool,
    generation_path: &str,
    resource_path: Option<&str>,
    timestep: Option<f64>,
    car_density: i32,
    headless: bool,
) -> PyResult<()> {
    let ts = timestep.unwrap_or(0.01);
    let resource_path = resource_path.map(str::to_owned).unwrap_or_else(|| {
        PathBuf::from(esminipath)
            .join("resources")
            .join("xosc")
            .to_string_lossy()
            .to_string()
    });
    let mut window_args = Vec::new();
    if !headless {
        window_args.push("--window".to_owned());
        window_args.extend(window_size.split_whitespace().map(str::to_owned));
    }
    let py = generator.py();
    let mut run_with_replayer = run_with_replayer;
    let mut record = record.unwrap_or("").to_owned();
    let (executable, filetype, filename, mut additional_args): (&str, &str, String, Vec<String>) =
        if generator.extract::<PyRef<'_, PyOpenDrive>>().is_ok() {
            let root = create_generation_folders(generation_path)?;
            let filename = root.join("xodr").join("python_road.xodr");
            generator.call_method1("write_xml", (filename.to_string_lossy().to_string(), true))?;
            run_with_replayer = false;
            (
                "odrviewer",
                "--odr",
                filename.to_string_lossy().to_string(),
                {
                    let mut values = vec!["--density".to_owned(), car_density.to_string()];
                    values.extend(window_args);
                    values
                },
            )
        } else if generator.extract::<PyRef<'_, PyScenario>>().is_ok() {
            let root = create_generation_folders(generation_path)?;
            let filename = root.join("xosc").join("python_scenario.xosc");
            generator.call_method1("write_xml", (filename.to_string_lossy().to_string(), true))?;
            let mut values = Vec::new();
            if run_with_replayer {
                values.extend([
                    "--headless".to_owned(),
                    "--fixed_timestep".to_owned(),
                    ts.to_string(),
                ]);
                if record.is_empty() {
                    record = "python_record".to_owned();
                }
            } else if !headless {
                values.extend(window_args);
            }
            (
                "esmini",
                "--osc",
                filename.to_string_lossy().to_string(),
                values,
            )
        } else if generator
            .extract::<PyRef<'_, PyScenarioGenerator>>()
            .is_ok()
        {
            let kwargs = PyDict::new(py);
            if let Some(index_to_run) = index_to_run {
                kwargs.set_item("order", index_to_run)?;
            }
            let (scenario_file, road_file): (String, String) = generator
                .call_method("generate_single", (generation_path,), Some(&kwargs))?
                .extract()?;
            if scenario_file.is_empty() {
                run_with_replayer = false;
                let filename = PathBuf::from(generation_path).join("xodr").join(
                    PathBuf::from(&road_file)
                        .file_name()
                        .unwrap_or_else(|| road_file.as_ref()),
                );
                let mut values = vec!["--density".to_owned(), car_density.to_string()];
                let mut windows = vec!["--window".to_owned()];
                windows.extend(window_size.split_whitespace().map(str::to_owned));
                values.extend(windows);
                (
                    "odrviewer",
                    "--odr",
                    filename.to_string_lossy().to_string(),
                    values,
                )
            } else {
                let mut values = Vec::new();
                if run_with_replayer {
                    values.extend([
                        "--headless".to_owned(),
                        "--fixed_timestep".to_owned(),
                        ts.to_string(),
                    ]);
                    if record.is_empty() {
                        record = "python_record".to_owned();
                    }
                } else if !headless {
                    values.extend(window_args);
                }
                ("esmini", "--osc", scenario_file, values)
            }
        } else {
            return Err(PyTypeError::new_err(
                "generator is not of type OpenDrive, Scenario, or ScenarioGenerator",
            ));
        };

    if let Some(save_osi) = save_osi {
        additional_args.push("--osi_file".to_owned());
        additional_args.push(save_osi.to_owned());
    }
    if !record.is_empty() {
        additional_args.push("--record".to_owned());
        additional_args.push(record.clone());
    }
    if disable_controllers {
        additional_args.push("--disable_controllers".to_owned());
    }
    if !run_with_replayer {
        additional_args.push("--fixed_timestep".to_owned());
        additional_args.push(ts.to_string());
    }
    additional_args.push(args.to_owned());
    additional_args.push("--path".to_owned());
    additional_args.push(resource_path.clone());

    let mut command_args = vec![filetype.to_owned(), filename];
    command_args.extend(additional_args);
    let (program, replay_program) = if cfg!(windows) {
        (
            PathBuf::from(esminipath)
                .join("bin")
                .join(format!("{executable}.exe")),
            PathBuf::from(esminipath).join("bin").join("replayer.exe"),
        )
    } else {
        (
            PathBuf::from(".")
                .join(esminipath)
                .join("bin")
                .join(executable),
            PathBuf::from(".")
                .join(esminipath)
                .join("bin")
                .join("replayer"),
        )
    };
    run_command(&program, &command_args);

    if run_with_replayer {
        let replay_args = vec![
            "--file".to_owned(),
            format!("{record}.dat"),
            "--res_path".to_owned(),
            PathBuf::from(&resource_path)
                .parent()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            "--window".to_owned(),
            window_size.split_whitespace().collect::<Vec<_>>().join(" "),
            "--path".to_owned(),
            generation_path.to_owned(),
        ];
        run_command(&replay_program, &replay_args);
    }
    Ok(())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(esmini, module)?)
}
