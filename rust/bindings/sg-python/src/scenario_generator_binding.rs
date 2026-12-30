use std::path::{Path, PathBuf};

use pyo3::exceptions::{PyNameError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyModule, PyString, PyTuple};
use sg_engine::scenario_generator::{
    NamingMode, ParameterDefinitions, ParameterMap, ParameterValue,
    ScenarioGenerator as CoreScenarioGenerator,
};

fn parameter_value_from_py(value: &Bound<'_, PyAny>) -> PyResult<ParameterValue> {
    if value.is_none() {
        return Ok(ParameterValue::Null);
    }
    if value.is_instance_of::<PyBool>() {
        return Ok(ParameterValue::Bool(value.extract::<bool>()?));
    }
    if value.is_instance_of::<PyInt>() {
        return Ok(ParameterValue::Integer(value.extract::<i64>()?));
    }
    if value.is_instance_of::<PyFloat>() {
        return Ok(ParameterValue::Float(value.extract::<f64>()?));
    }
    if value.is_instance_of::<PyString>() {
        return Ok(ParameterValue::String(value.extract::<String>()?));
    }
    if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
        let mut values = Vec::new();
        for item in value.try_iter()? {
            values.push(parameter_value_from_py(&item?)?);
        }
        return Ok(ParameterValue::List(values));
    }
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut entries = Vec::with_capacity(dict.len());
        for (key, item) in dict.iter() {
            entries.push((key.extract::<String>()?, parameter_value_from_py(&item)?));
        }
        return Ok(ParameterValue::Map(entries));
    }
    Ok(ParameterValue::String(value.str()?.extract::<String>()?))
}

fn parameter_value_to_py(py: Python<'_>, value: &ParameterValue) -> PyResult<Py<PyAny>> {
    match value {
        ParameterValue::Null => Ok(py.None()),
        ParameterValue::Bool(value) => Ok(value.into_pyobject(py)?.to_owned().into_any().unbind()),
        ParameterValue::Integer(value) => Ok(value.into_pyobject(py)?.into_any().unbind()),
        ParameterValue::Float(value) => Ok(value.into_pyobject(py)?.into_any().unbind()),
        ParameterValue::String(value) => Ok(value.into_pyobject(py)?.into_any().unbind()),
        ParameterValue::List(values) => {
            let values = values
                .iter()
                .map(|value| parameter_value_to_py(py, value))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(PyList::new(py, values)?.into_any().unbind())
        }
        ParameterValue::Map(entries) => {
            let dict = PyDict::new(py);
            for (key, value) in entries {
                dict.set_item(key, parameter_value_to_py(py, value)?)?;
            }
            Ok(dict.into_any().unbind())
        }
    }
}

fn parameter_map_from_py(value: &Bound<'_, PyAny>) -> PyResult<ParameterMap> {
    let dict = value
        .cast::<PyDict>()
        .map_err(|_| PyTypeError::new_err("permutation is not of type dict"))?;
    let mut map = ParameterMap::new();
    for (key, value) in dict.iter() {
        map.insert(key.extract::<String>()?, parameter_value_from_py(&value)?);
    }
    Ok(map)
}

fn parameter_definitions_from_py(
    value: Option<&Bound<'_, PyAny>>,
) -> PyResult<ParameterDefinitions> {
    let Some(value) = value.filter(|value| !value.is_none()) else {
        return Ok(ParameterDefinitions::default());
    };
    if let Ok(dict) = value.cast::<PyDict>() {
        let mut entries = Vec::with_capacity(dict.len());
        for (key, values) in dict.iter() {
            let mut converted = Vec::new();
            for item in values.try_iter()? {
                converted.push(parameter_value_from_py(&item?)?);
            }
            entries.push((key.extract::<String>()?, converted));
        }
        return Ok(ParameterDefinitions::DictOfLists(entries));
    }
    if let Ok(list) = value.cast::<PyList>() {
        let mut maps = Vec::with_capacity(list.len());
        for item in list.iter() {
            maps.push(parameter_map_from_py(&item)?);
        }
        return Ok(ParameterDefinitions::ListOfMaps(maps));
    }
    if let Ok(tuple) = value.cast::<PyTuple>() {
        let mut maps = Vec::with_capacity(tuple.len());
        for item in tuple.iter() {
            maps.push(parameter_map_from_py(&item)?);
        }
        return Ok(ParameterDefinitions::ListOfMaps(maps));
    }
    Err(PyTypeError::new_err(
        "parameters must be a dict of lists or a list of dicts",
    ))
}

fn path_string_from_any(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<String>() {
        return Ok(value);
    }
    py.import("os")?
        .call_method1("fspath", (value,))?
        .extract::<String>()
}

fn attr_or_none<'py>(
    py: Python<'py>,
    object: &Bound<'py, PyAny>,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    if object.hasattr(name)? {
        Ok(Some(object.getattr(name)?))
    } else {
        let _ = py;
        Ok(None)
    }
}

fn truthy_attr(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    name: &str,
    default: bool,
) -> PyResult<bool> {
    match attr_or_none(py, object, name)? {
        Some(value) => value.is_truthy(),
        None => Ok(default),
    }
}

fn string_attr(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    name: &str,
    default: &str,
) -> PyResult<String> {
    match attr_or_none(py, object, name)? {
        Some(value) if !value.is_none() => value.extract::<String>(),
        _ => Ok(default.to_owned()),
    }
}

fn naming_mode_from_attr(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<NamingMode> {
    let naming = string_attr(py, object, "naming", "numerical")?;
    match naming.as_str() {
        "numerical" => Ok(NamingMode::Numerical),
        "parameter" => Ok(NamingMode::Parameter),
        "parameter_no_lists" => Ok(NamingMode::ParameterNoLists),
        "user_defined" => Ok(NamingMode::UserDefined),
        _ => Err(PyNameError::new_err(format!(
            "Attribute naming, can only be \"numerical\", \"parameter\", or \
             \"user_defined\", not:  {naming}"
        ))),
    }
}

fn excluded_from_attr(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<Vec<ParameterMap>> {
    let Some(value) = attr_or_none(py, object, "excluded_permutations")? else {
        return Ok(Vec::new());
    };
    if value.is_none() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for item in value.try_iter()? {
        result.push(parameter_map_from_py(&item?)?);
    }
    Ok(result)
}

type ExpandedPermutations = Vec<Vec<(String, Vec<ParameterValue>)>>;

fn expand_from_attr(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<ExpandedPermutations> {
    let Some(value) = attr_or_none(py, object, "expand_permutations")? else {
        return Ok(Vec::new());
    };
    if value.is_none() {
        return Ok(Vec::new());
    }
    let mut result = Vec::new();
    for item in value.try_iter()? {
        let item = item?;
        let dict = item
            .cast::<PyDict>()
            .map_err(|_| PyTypeError::new_err("expand_permutations entries must be dicts"))?;
        let mut definitions = Vec::new();
        for (key, values) in dict.iter() {
            let mut converted = Vec::new();
            for value in values.try_iter()? {
                converted.push(parameter_value_from_py(&value?)?);
            }
            definitions.push((key.extract::<String>()?, converted));
        }
        result.push(definitions);
    }
    Ok(result)
}

fn core_generator_from_attrs(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
) -> PyResult<CoreScenarioGenerator> {
    let basename = string_attr(py, object, "basename", "scenario_generator")?;
    let mut generator = CoreScenarioGenerator::new(basename);
    generator.config.naming = naming_mode_from_attr(py, object)?;
    generator.config.name_separator = string_attr(py, object, "_name_separator", "_")?;
    generator.config.parameters =
        parameter_definitions_from_py(attr_or_none(py, object, "parameters")?.as_ref())?;
    generator.config.excluded_permutations = excluded_from_attr(py, object)?;
    generator.config.expand_permutations = expand_from_attr(py, object)?;
    generator.config.generate_all_roads = truthy_attr(py, object, "generate_all_roads", true)?;
    generator.config.write_relative_road_path =
        truthy_attr(py, object, "write_relative_road_path", true)?;
    generator.config.prettyprint = truthy_attr(py, object, "_prettyprint", true)?;
    Ok(generator)
}

fn set_counter(object: &Bound<'_, PyAny>, value: u64) -> PyResult<()> {
    object.setattr("_it", value as i64)
}

fn counter_from_attr(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<u64> {
    match attr_or_none(py, object, "_it")? {
        Some(value) if !value.is_none() => Ok(value.extract::<i64>()?.max(0) as u64),
        _ => Ok(0),
    }
}

fn default_basename(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<String> {
    let module_name: String = object.get_type().getattr("__module__")?.extract()?;
    let modules = py
        .import("sys")?
        .getattr("modules")?
        .cast_into::<PyDict>()
        .map_err(|_| PyTypeError::new_err("sys.modules is not a dict"))?;
    let Some(module) = modules.get_item(&module_name)? else {
        return Ok("scenario_generator".to_owned());
    };
    let Ok(file) = module.getattr("__file__") else {
        return Ok("scenario_generator".to_owned());
    };
    let file: String = file.extract()?;
    let name = Path::new(&file)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("scenario_generator");
    Ok(name
        .split('.')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("scenario_generator")
        .to_owned())
}

fn handle_input_parameters_impl(py: Python<'_>, object: &Bound<'_, PyAny>) -> PyResult<()> {
    let generator = core_generator_from_attrs(py, object)?;
    let permutations = generator.plan_permutations();
    let values = permutations
        .iter()
        .map(|permutation| {
            let dict = PyDict::new(py);
            for (key, value) in permutation.entries() {
                dict.set_item(key, parameter_value_to_py(py, value)?)?;
            }
            Ok(dict.into_any().unbind())
        })
        .collect::<PyResult<Vec<_>>>()?;
    object.setattr("all_permutations", PyList::new(py, values)?)?;
    Ok(())
}

fn create_folder_structure_impl(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    folder: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let folder = path_string_from_any(py, folder)?;
    let root = Path::new(&folder);
    for directory in [root.to_path_buf(), root.join("xosc"), root.join("xodr")] {
        std::fs::create_dir_all(&directory).map_err(|error| {
            PyValueError::new_err(format!(
                "could not create generation folder `{}`: {error}",
                directory.display()
            ))
        })?;
    }
    object.setattr("_generation_folder", folder)
}

fn scenario_name_impl(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    permutation: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let map = parameter_map_from_py(permutation)?;
    let mut generator = core_generator_from_attrs(py, object)?;
    generator.set_counter(counter_from_attr(py, object)?);
    let mode = generator.config.naming;
    let name = if mode == NamingMode::UserDefined {
        let naming_function = attr_or_none(py, object, "naming_function")?.ok_or_else(|| {
            PyValueError::new_err("If user_defined is used, naming_function needs to be set")
        })?;
        if naming_function.is_none() {
            return Err(PyValueError::new_err(
                "If user_defined is used, naming_function needs to be set",
            ));
        }
        naming_function
            .call1((permutation.clone(),))?
            .extract::<String>()?
    } else {
        generator
            .next_scenario_name(&map)
            .map_err(|error| PyValueError::new_err(error.message().to_owned()))?
    };
    set_counter(object, generator.counter())?;
    Ok(name)
}

fn write_python_document(
    py: Python<'_>,
    document: &Bound<'_, PyAny>,
    filename: &Path,
    prettyprint: bool,
) -> PyResult<()> {
    let kwargs = PyDict::new(py);
    kwargs.set_item("prettyprint", prettyprint)?;
    document.call_method(
        "write_xml",
        (filename.to_string_lossy().to_string(),),
        Some(&kwargs),
    )?;
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper mirrors the Python generate options"
)]
fn generate_one_impl(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    folder: &str,
    root: &Path,
    permutation: &Bound<'_, PyDict>,
    created_roads: &mut Vec<(String, Py<PyAny>)>,
    prettyprint: bool,
    write_relative_road_path: bool,
    generate_all_roads: bool,
) -> PyResult<(String, String)> {
    let scenario_name = scenario_name_impl(py, object, permutation.as_any())?;
    let road = object.call_method("road", (), Some(permutation))?;
    let mut road_file = String::new();
    if road.is_truthy()? {
        let mut reused = false;
        if !generate_all_roads {
            for (previous_file, previous_road) in created_roads.iter() {
                if road.eq(previous_road.bind(py))? {
                    road_file = previous_file.clone();
                    reused = true;
                    break;
                }
            }
        }
        if !reused {
            let absolute_file = root.join("xodr").join(format!("{scenario_name}.xodr"));
            write_python_document(py, &road, &absolute_file, prettyprint)?;
            let reference = if write_relative_road_path {
                let relative = PathBuf::from("..")
                    .join("xodr")
                    .join(format!("{scenario_name}.xodr"));
                relative.to_string_lossy().to_string()
            } else {
                absolute_file.to_string_lossy().to_string()
            };
            road_file = reference.clone();
            created_roads.push((reference, road.clone().unbind()));
        }
    }
    object.setattr("road_file", road_file.clone())?;

    let scenario = object.call_method("scenario", (), Some(permutation))?;
    let scenario_file = if scenario.is_truthy()? {
        let path = Path::new(folder)
            .join("xosc")
            .join(format!("{scenario_name}.xosc"));
        write_python_document(py, &scenario, &path, prettyprint)?;
        path.to_string_lossy().to_string()
    } else {
        String::new()
    };
    Ok((scenario_file, road_file))
}

fn prepare_generation(
    py: Python<'_>,
    object: &Bound<'_, PyAny>,
    generation_folder: &Bound<'_, PyAny>,
    override_parameters: Option<&Bound<'_, PyAny>>,
    write_relative_road_path: bool,
    name_separator: Option<&str>,
    prettyprint: bool,
) -> PyResult<String> {
    object.setattr("_prettyprint", prettyprint)?;
    if let Some(separator) = name_separator.filter(|value| !value.is_empty()) {
        object.setattr("_name_separator", separator)?;
    }
    object.setattr("write_relative_road_path", write_relative_road_path)?;
    object.call_method1("_create_folder_structure", (generation_folder,))?;
    if let Some(parameters) = override_parameters
        && parameters.is_truthy()?
    {
        object.setattr("parameters", parameters.clone())?;
    }
    object.call_method0("_handle_input_parameters")?;
    path_string_from_any(py, generation_folder)
}

#[pyclass(
    name = "ScenarioGenerator",
    module = "scenariogeneration.scenario_generator",
    subclass,
    dict
)]
pub(crate) struct PyScenarioGenerator;

#[pymethods]
impl PyScenarioGenerator {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> Self {
        Self
    }

    fn __getattr__(slf: &Bound<'_, Self>, name: &str) -> PyResult<Py<PyAny>> {
        let py = slf.py();
        let value: Py<PyAny> = match name {
            "parameters" => PyDict::new(py).into_any().unbind(),
            "excluded_permutations" => PyList::empty(py).into_any().unbind(),
            "expand_permutations" => PyList::empty(py).into_any().unbind(),
            "_created_roads" => PyDict::new(py).into_any().unbind(),
            "road_file" => "".into_pyobject(py)?.into_any().unbind(),
            "_generation_folder" => "".into_pyobject(py)?.into_any().unbind(),
            "naming" => "numerical".into_pyobject(py)?.into_any().unbind(),
            "naming_function" => py.None(),
            "_name_separator" => "_".into_pyobject(py)?.into_any().unbind(),
            "basename" => default_basename(py, slf.as_any())?
                .into_pyobject(py)?
                .into_any()
                .unbind(),
            "encoding" => "utf-8".into_pyobject(py)?.into_any().unbind(),
            "_it" => 0i32.into_pyobject(py)?.into_any().unbind(),
            "number_of_parallel_writings" => 1i32.into_pyobject(py)?.into_any().unbind(),
            "generate_all_roads" | "_prettyprint" => {
                true.into_pyobject(py)?.to_owned().into_any().unbind()
            }
            "all_permutations" | "write_relative_road_path" => py.None(),
            _ => {
                return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                    "'ScenarioGenerator' object has no attribute '{name}'"
                )));
            }
        };
        slf.setattr(name, value.clone_ref(py))?;
        Ok(value)
    }

    #[pyo3(signature = (**kwargs))]
    fn road(&self, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let _ = kwargs;
        Python::attach(|py| Ok(py.None()))
    }

    #[pyo3(signature = (**kwargs))]
    fn scenario(&self, kwargs: Option<&Bound<'_, PyDict>>) -> PyResult<Py<PyAny>> {
        let _ = kwargs;
        Python::attach(|py| Ok(py.None()))
    }

    fn _reset_name_counter(slf: &Bound<'_, Self>) -> PyResult<()> {
        set_counter(slf.as_any(), 0)
    }

    fn _create_folder_structure(
        slf: &Bound<'_, Self>,
        generation_folder: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        create_folder_structure_impl(slf.py(), slf.as_any(), generation_folder)
    }

    #[pyo3(signature = (override_parameters=None))]
    fn print_permutations(
        slf: &Bound<'_, Self>,
        override_parameters: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<()> {
        if let Some(parameters) = override_parameters
            && parameters.is_truthy()?
        {
            slf.setattr("parameters", parameters.clone())?;
        }
        slf.call_method0("_handle_input_parameters")?;
        let permutations = slf.getattr("all_permutations")?;
        let print = slf.py().import("builtins")?.getattr("print")?;
        for (index, permutation) in permutations.try_iter()?.enumerate() {
            let permutation = permutation?;
            print.call1((format!("Permutation: {index}"),))?;
            let mut line = String::new();
            let dict = permutation
                .cast::<PyDict>()
                .map_err(|_| PyTypeError::new_err("permutation is not of type dict"))?;
            for (key, value) in dict.iter() {
                line.push_str(&format!("{}: {}, ", key.extract::<String>()?, value.str()?));
            }
            print.call1((line,))?;
        }
        Ok(())
    }

    fn _handle_input_parameters(slf: &Bound<'_, Self>) -> PyResult<()> {
        handle_input_parameters_impl(slf.py(), slf.as_any())
    }

    fn _get_scenario_name(
        slf: &Bound<'_, Self>,
        permutation: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        scenario_name_impl(slf.py(), slf.as_any(), permutation)
    }

    #[pyo3(signature = (generation_folder, order=None, override_parameters=None, write_relative_road_path=true, name_separator=None, prettyprint=true))]
    fn generate_single(
        slf: &Bound<'_, Self>,
        generation_folder: &Bound<'_, PyAny>,
        order: Option<&Bound<'_, PyAny>>,
        override_parameters: Option<&Bound<'_, PyAny>>,
        write_relative_road_path: bool,
        name_separator: Option<&str>,
        prettyprint: bool,
    ) -> PyResult<(String, String)> {
        let py = slf.py();
        let folder = prepare_generation(
            py,
            slf.as_any(),
            generation_folder,
            override_parameters,
            write_relative_road_path,
            name_separator,
            prettyprint,
        )?;
        let permutations = slf.getattr("all_permutations")?;
        let permutations = permutations
            .cast::<PyList>()
            .map_err(|_| PyTypeError::new_err("all_permutations is not a list"))?;
        if permutations.is_empty() {
            return Err(PyValueError::new_err(
                "cannot select a permutation from an empty parameter plan",
            ));
        }
        let mut index = 0usize;
        let mut set_counter_for_index = false;
        if let Some(order) = order.filter(|value| !value.is_none()) {
            if let Ok(value) = order.extract::<String>() {
                match value.as_str() {
                    "first" => index = 0,
                    "middle" => index = permutations.len() / 2,
                    "random" => {
                        let seed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|duration| duration.as_nanos())
                            .unwrap_or(0);
                        index = (seed % permutations.len() as u128) as usize;
                    }
                    _ => {
                        return Err(PyValueError::new_err(format!(
                            "unknown permutation order `{value}`"
                        )));
                    }
                }
            } else {
                index = order.extract::<usize>()?;
                if index >= permutations.len() {
                    return Err(PyValueError::new_err(format!(
                        "permutation index {index} is out of range (0..{})",
                        permutations.len()
                    )));
                }
                set_counter_for_index = true;
            }
        }
        if set_counter_for_index {
            set_counter(slf.as_any(), index as u64)?;
        }
        let permutation = permutations.get_item(index)?;
        let permutation = permutation
            .cast::<PyDict>()
            .map_err(|_| PyTypeError::new_err("permutation is not of type dict"))?;
        let root = std::path::absolute(&folder)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let generate_all_roads = truthy_attr(py, slf.as_any(), "generate_all_roads", true)?;
        let mut created_roads = Vec::new();
        let result = generate_one_impl(
            py,
            slf.as_any(),
            &folder,
            &root,
            permutation,
            &mut created_roads,
            prettyprint,
            write_relative_road_path,
            generate_all_roads,
        )?;
        slf.call_method0("_reset_name_counter")?;
        Ok(result)
    }

    #[pyo3(signature = (generation_folder, override_parameters=None, write_relative_road_path=true, name_separator=None, prettyprint=true))]
    fn generate(
        slf: &Bound<'_, Self>,
        generation_folder: &Bound<'_, PyAny>,
        override_parameters: Option<&Bound<'_, PyAny>>,
        write_relative_road_path: bool,
        name_separator: Option<&str>,
        prettyprint: bool,
    ) -> PyResult<(Vec<String>, Vec<String>)> {
        let py = slf.py();
        let folder = prepare_generation(
            py,
            slf.as_any(),
            generation_folder,
            override_parameters,
            write_relative_road_path,
            name_separator,
            prettyprint,
        )?;
        let permutations = slf.getattr("all_permutations")?;
        let permutations = permutations
            .cast::<PyList>()
            .map_err(|_| PyTypeError::new_err("all_permutations is not a list"))?;
        let root = std::path::absolute(&folder)
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let generate_all_roads = truthy_attr(py, slf.as_any(), "generate_all_roads", true)?;
        let mut scenario_files = Vec::with_capacity(permutations.len());
        let mut road_files = Vec::with_capacity(permutations.len());
        let mut created_roads = Vec::new();
        for permutation in permutations.iter() {
            let permutation = permutation
                .cast::<PyDict>()
                .map_err(|_| PyTypeError::new_err("permutation is not of type dict"))?;
            let (scenario_file, road_file) = generate_one_impl(
                py,
                slf.as_any(),
                &folder,
                &root,
                permutation,
                &mut created_roads,
                prettyprint,
                write_relative_road_path,
                generate_all_roads,
            )?;
            scenario_files.push(scenario_file);
            road_files.push(road_file);
        }
        slf.call_method0("_reset_name_counter")?;
        Ok((scenario_files, road_files))
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyScenarioGenerator>()?;
    Ok(())
}
