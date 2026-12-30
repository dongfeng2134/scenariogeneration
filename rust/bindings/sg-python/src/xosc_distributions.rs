use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use sg_engine::xosc::{
    Deterministic, DeterministicDistribution, DeterministicMultiParameterDistribution,
    DistributionElement, DistributionRange, DistributionSet, FileHeader, Histogram, HistogramBin,
    LogNormalDistribution, NormalDistribution, OpenScenarioVersion, ParameterDistribution,
    ParameterValueDistribution, ParameterValueSet, PoissonDistribution, ProbabilityDistributionSet,
    Range, Stochastic, StochasticDistribution, UniformDistribution,
};

use crate::state;
use crate::xosc_entities::numeric_from_any;
use crate::xosc_parameters::{attributes_to_dict, python_string};
use crate::xosc_vehicles::PyParameterAssignment;
use crate::{
    PyFileHeader, PyLicense, PyProperties, element_to_xml, map_engine_error, xml_to_element,
};

fn numeric_to_py(py: Python<'_>, value: &sg_engine::xosc::NumericValue) -> PyResult<Py<PyAny>> {
    match value {
        sg_engine::xosc::NumericValue::Number(number) => number.into_py_any(py),
        sg_engine::xosc::NumericValue::Expression(expression) => expression.clone().into_py_any(py),
        sg_engine::xosc::NumericValue::Unset => Ok(py.None()),
    }
}

fn range_from_any(value: &Bound<'_, PyAny>) -> PyResult<Range> {
    value
        .extract::<PyRef<'_, PyRange>>()
        .map(|range| range.inner.clone())
        .map_err(|_| PyTypeError::new_err("range input is not of type Range"))
}

fn distribution_to_py(py: Python<'_>, distribution: StochasticDistribution) -> PyResult<Py<PyAny>> {
    match distribution {
        StochasticDistribution::Normal(inner) => {
            Ok(Py::new(py, PyNormalDistribution { inner })?.into_any())
        }
        StochasticDistribution::LogNormal(inner) => {
            Ok(Py::new(py, PyLogNormalDistribution { inner })?.into_any())
        }
        StochasticDistribution::Uniform(inner) => {
            Ok(Py::new(py, PyUniformDistribution { inner })?.into_any())
        }
        StochasticDistribution::Poisson(inner) => {
            Ok(Py::new(py, PyPoissonDistribution { inner })?.into_any())
        }
        StochasticDistribution::Histogram(inner) => {
            Ok(Py::new(py, PyHistogram { inner })?.into_any())
        }
        StochasticDistribution::ProbabilityDistributionSet(inner) => {
            Ok(Py::new(py, PyProbabilityDistributionSet { inner })?.into_any())
        }
    }
}

fn stochastic_distribution_from_any(value: &Bound<'_, PyAny>) -> PyResult<StochasticDistribution> {
    if let Ok(value) = value.extract::<PyRef<'_, PyNormalDistribution>>() {
        return Ok(StochasticDistribution::Normal(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyLogNormalDistribution>>() {
        return Ok(StochasticDistribution::LogNormal(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyUniformDistribution>>() {
        return Ok(StochasticDistribution::Uniform(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyPoissonDistribution>>() {
        return Ok(StochasticDistribution::Poisson(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyHistogram>>() {
        return Ok(StochasticDistribution::Histogram(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyProbabilityDistributionSet>>() {
        return Ok(StochasticDistribution::ProbabilityDistributionSet(
            value.inner.clone(),
        ));
    }
    Err(PyTypeError::new_err(
        "distribution input is not a valid StochasticDistribution",
    ))
}

fn deterministic_distribution_to_py(
    py: Python<'_>,
    distribution: DeterministicDistribution,
) -> PyResult<Py<PyAny>> {
    match distribution {
        DeterministicDistribution::Range(inner) => {
            Ok(Py::new(py, PyDistributionRange { inner })?.into_any())
        }
        DeterministicDistribution::Set(inner) => {
            Ok(Py::new(py, PyDistributionSet { inner })?.into_any())
        }
    }
}

fn deterministic_distribution_from_any(
    value: &Bound<'_, PyAny>,
) -> PyResult<DeterministicDistribution> {
    if let Ok(value) = value.extract::<PyRef<'_, PyDistributionRange>>() {
        return Ok(DeterministicDistribution::Range(value.inner.clone()));
    }
    if let Ok(value) = value.extract::<PyRef<'_, PyDistributionSet>>() {
        return Ok(DeterministicDistribution::Set(value.inner.clone()));
    }
    Err(PyTypeError::new_err(
        "distribution input is not of type DeterministicMultiParameterDistribution",
    ))
}

#[pyclass(name = "Range", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyRange {
    pub(crate) inner: Range,
}

#[pymethods]
impl PyRange {
    #[new]
    fn new(lower: &Bound<'_, PyAny>, upper: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: Range::new(numeric_from_any(lower)?, numeric_from_any(upper)?),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    #[pyo3(signature = (elementname="Range"))]
    fn get_element<'py>(&self, py: Python<'py>, elementname: &str) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml(elementname).map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Range::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn lower(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.lower())
    }

    #[getter]
    fn upper(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.upper())
    }
}

#[pyclass(name = "_HistogramBin", module = "scenariogeneration.xosc.parameters")]
#[derive(Clone)]
pub(crate) struct PyHistogramBin {
    inner: HistogramBin,
}

#[pymethods]
impl PyHistogramBin {
    #[new]
    #[pyo3(signature = (weight, range=None))]
    fn new(weight: &Bound<'_, PyAny>, range: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let range = match range {
            Some(value) if !value.is_none() => Some(
                range_from_any(value)
                    .map_err(|_| PyTypeError::new_err("range input is not of type Histogram"))?,
            ),
            _ => None,
        };
        Ok(Self {
            inner: HistogramBin::new(numeric_from_any(weight)?, range),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        HistogramBin::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn weight(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.weight())
    }

    #[getter]
    fn range(&self) -> Option<PyRange> {
        self.inner.range().cloned().map(|inner| PyRange { inner })
    }
}

#[pyclass(
    name = "_ProbabilityDistributionSetElement",
    module = "scenariogeneration.xosc.parameters"
)]
#[derive(Clone)]
pub(crate) struct PyDistributionElement {
    inner: DistributionElement,
}

#[pymethods]
impl PyDistributionElement {
    #[new]
    fn new(value: String, weight: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: DistributionElement::new(value, numeric_from_any(weight)?),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        DistributionElement::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn value(&self) -> &str {
        self.inner.value()
    }

    #[getter]
    fn weight(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.weight())
    }
}

#[pyclass(name = "Stochastic", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyStochastic {
    inner: Stochastic,
}

#[pymethods]
impl PyStochastic {
    #[new]
    #[pyo3(signature = (number_of_tests, random_seed=None))]
    fn new(number_of_tests: i64, random_seed: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        Ok(Self {
            inner: Stochastic::new(number_of_tests, random_seed.map(python_string).transpose()?),
        })
    }

    fn add_distribution<'py>(
        slf: &Bound<'py, Self>,
        parametername: String,
        distribution: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_distribution(
            parametername,
            stochastic_distribution_from_any(distribution)?,
        );
        Ok(slf.clone())
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Stochastic::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn number_of_tests(&self) -> i64 {
        self.inner.number_of_tests()
    }

    #[getter]
    fn random_seed(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.random_seed() {
            Some(seed) => seed.to_owned().into_py_any(py),
            None => Ok(py.None()),
        }
    }

    #[getter]
    fn distributions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let result = PyDict::new(py);
        for (name, distribution) in self.inner.distributions() {
            result.set_item(name, distribution_to_py(py, distribution.clone())?)?;
        }
        Ok(result)
    }
}

#[pyclass(name = "NormalDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyNormalDistribution {
    inner: NormalDistribution,
}

#[pymethods]
impl PyNormalDistribution {
    #[new]
    #[pyo3(signature = (expected_value, variance, range=None))]
    fn new(
        expected_value: &Bound<'_, PyAny>,
        variance: &Bound<'_, PyAny>,
        range: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let range = match range {
            Some(value) if !value.is_none() => Some(range_from_any(value)?),
            _ => None,
        };
        Ok(Self {
            inner: NormalDistribution::new(
                numeric_from_any(expected_value)?,
                numeric_from_any(variance)?,
                range,
            ),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        NormalDistribution::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn expected_value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.expected_value())
    }

    #[getter]
    fn variance(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.variance())
    }

    #[getter]
    fn range(&self) -> Option<PyRange> {
        self.inner.range().cloned().map(|inner| PyRange { inner })
    }
}

#[pyclass(name = "LogNormalDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyLogNormalDistribution {
    inner: LogNormalDistribution,
}

#[pymethods]
impl PyLogNormalDistribution {
    #[new]
    #[pyo3(signature = (expected_value, variance, range=None))]
    fn new(
        expected_value: &Bound<'_, PyAny>,
        variance: &Bound<'_, PyAny>,
        range: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let range = match range {
            Some(value) if !value.is_none() => Some(range_from_any(value)?),
            _ => None,
        };
        Ok(Self {
            inner: LogNormalDistribution::new(
                numeric_from_any(expected_value)?,
                numeric_from_any(variance)?,
                range,
            )
            .map_err(map_engine_error)?,
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        LogNormalDistribution::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn expected_value(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.expected_value())
    }

    #[getter]
    fn variance(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        numeric_to_py(py, self.inner.variance())
    }

    #[getter]
    fn range(&self) -> Option<PyRange> {
        self.inner.range().cloned().map(|inner| PyRange { inner })
    }
}

#[pyclass(name = "UniformDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyUniformDistribution {
    inner: UniformDistribution,
}

#[pymethods]
impl PyUniformDistribution {
    #[new]
    fn new(range: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Self {
            inner: UniformDistribution::new(range_from_any(range)?),
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        UniformDistribution::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn range(&self) -> PyRange {
        PyRange {
            inner: self.inner.range().clone(),
        }
    }
}

#[pyclass(name = "PoissonDistribution", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyPoissonDistribution {
    inner: PoissonDistribution,
}

#[pymethods]
impl PyPoissonDistribution {
    #[new]
    #[pyo3(signature = (expected_value, range=None))]
    fn new(expected_value: &Bound<'_, PyAny>, range: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let range = match range {
            Some(value) if !value.is_none() => Some(range_from_any(value)?),
            _ => None,
        };
        Ok(Self {
            inner: PoissonDistribution::new(python_string(expected_value)?, range),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        PoissonDistribution::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn expected_value(&self) -> &str {
        self.inner.expected_value()
    }

    #[getter]
    fn range(&self) -> Option<PyRange> {
        self.inner.range().cloned().map(|inner| PyRange { inner })
    }
}

#[pyclass(name = "Histogram", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyHistogram {
    inner: Histogram,
}

#[pymethods]
impl PyHistogram {
    #[new]
    fn new() -> Self {
        Self {
            inner: Histogram::new(),
        }
    }

    fn add_bin<'py>(
        slf: &Bound<'py, Self>,
        weight: &Bound<'_, PyAny>,
        range: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let range = range_from_any(range)
            .map_err(|_| PyTypeError::new_err("range input is not of type Histogram"))?;
        slf.borrow_mut()
            .inner
            .add_bin(numeric_from_any(weight)?, Some(range));
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Histogram::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn bins(&self) -> Vec<PyHistogramBin> {
        self.inner
            .bins()
            .iter()
            .cloned()
            .map(|inner| PyHistogramBin { inner })
            .collect()
    }
}

#[pyclass(
    name = "ProbabilityDistributionSet",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyProbabilityDistributionSet {
    inner: ProbabilityDistributionSet,
}

#[pymethods]
impl PyProbabilityDistributionSet {
    #[new]
    fn new() -> Self {
        Self {
            inner: ProbabilityDistributionSet::new(),
        }
    }

    fn add_set<'py>(
        slf: &Bound<'py, Self>,
        value: String,
        weight: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_set(value, numeric_from_any(weight)?);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ProbabilityDistributionSet::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn sets(&self) -> Vec<PyDistributionElement> {
        self.inner
            .values()
            .iter()
            .cloned()
            .map(|inner| PyDistributionElement { inner })
            .collect()
    }
}

#[pyclass(name = "ParameterValueSet", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyParameterValueSet {
    inner: ParameterValueSet,
}

#[pymethods]
impl PyParameterValueSet {
    #[new]
    fn new() -> Self {
        Self {
            inner: ParameterValueSet::new(),
        }
    }

    fn add_parameter<'py>(
        slf: &Bound<'py, Self>,
        parameterref: String,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut()
            .inner
            .add_parameter(parameterref, python_string(value)?);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ParameterValueSet::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn sets(&self) -> Vec<PyParameterAssignment> {
        self.inner
            .assignments()
            .iter()
            .cloned()
            .map(|inner| PyParameterAssignment { inner })
            .collect()
    }
}

#[pyclass(
    name = "DeterministicMultiParameterDistribution",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyDeterministicMultiParameterDistribution {
    inner: DeterministicMultiParameterDistribution,
}

#[pymethods]
impl PyDeterministicMultiParameterDistribution {
    #[new]
    fn new() -> Self {
        Self {
            inner: DeterministicMultiParameterDistribution::new(),
        }
    }

    fn add_value_set<'py>(
        slf: &Bound<'py, Self>,
        distribution: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(value_set) = distribution.extract::<PyRef<'_, PyParameterValueSet>>() else {
            return Err(PyTypeError::new_err(
                "distribution input is not of type ParameterValueSet",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_value_set(value_set.inner.clone());
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        DeterministicMultiParameterDistribution::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn sets(&self) -> Vec<PyParameterValueSet> {
        self.inner
            .sets()
            .iter()
            .cloned()
            .map(|inner| PyParameterValueSet { inner })
            .collect()
    }
}

#[pyclass(name = "DistributionRange", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDistributionRange {
    inner: DistributionRange,
}

#[pymethods]
impl PyDistributionRange {
    #[new]
    fn new(step_width: &Bound<'_, PyAny>, range: &Bound<'_, PyAny>) -> PyResult<Self> {
        let range = range_from_any(range)
            .map_err(|_| PyTypeError::new_err("range is not of type Range."))?;
        Ok(Self {
            inner: DistributionRange::new(python_string(step_width)?, range),
        })
    }

    fn get_attributes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        attributes_to_dict(py, &self.inner.attributes())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        DistributionRange::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn step_width(&self) -> &str {
        self.inner.step_width()
    }

    #[getter]
    fn range(&self) -> PyRange {
        PyRange {
            inner: self.inner.range().clone(),
        }
    }
}

#[pyclass(name = "DistributionSet", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDistributionSet {
    inner: DistributionSet,
}

#[pymethods]
impl PyDistributionSet {
    #[new]
    fn new() -> Self {
        Self {
            inner: DistributionSet::new(),
        }
    }

    fn add_value<'py>(
        slf: &Bound<'py, Self>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_value(python_string(value)?);
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        DistributionSet::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn value_elements(&self) -> Vec<String> {
        self.inner.values().to_vec()
    }
}

#[pyclass(name = "Deterministic", module = "scenariogeneration.xosc")]
#[derive(Clone)]
pub(crate) struct PyDeterministic {
    inner: Deterministic,
}

#[pymethods]
impl PyDeterministic {
    #[new]
    fn new() -> Self {
        Self {
            inner: Deterministic::new(),
        }
    }

    fn add_multi_distribution<'py>(
        slf: &Bound<'py, Self>,
        distribution: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        let Ok(distribution) =
            distribution.extract::<PyRef<'_, PyDeterministicMultiParameterDistribution>>()
        else {
            return Err(PyTypeError::new_err(
                "distribution input is not of type DeterministicMultiParameterDistribution",
            ));
        };
        slf.borrow_mut()
            .inner
            .add_multi_distribution(distribution.inner.clone());
        Ok(slf.clone())
    }

    fn add_single_distribution<'py>(
        slf: &Bound<'py, Self>,
        parametername: String,
        distribution: &Bound<'_, PyAny>,
    ) -> PyResult<Bound<'py, Self>> {
        slf.borrow_mut().inner.add_single_distribution(
            parametername,
            deterministic_distribution_from_any(distribution)?,
        );
        Ok(slf.clone())
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self.inner.to_xml().map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        Deterministic::parse_xml(&xml)
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other
            .extract::<PyRef<'_, Self>>()
            .map(|other| self.inner == other.inner)
            .unwrap_or(false)
    }

    #[getter]
    fn multi_distributions(&self) -> Vec<PyDeterministicMultiParameterDistribution> {
        self.inner
            .multi_distributions()
            .iter()
            .cloned()
            .map(|inner| PyDeterministicMultiParameterDistribution { inner })
            .collect()
    }

    #[getter]
    fn single_distributions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let result = PyDict::new(py);
        for (name, distribution) in self.inner.single_distributions() {
            result.set_item(
                name,
                deterministic_distribution_to_py(py, distribution.clone())?,
            )?;
        }
        Ok(result)
    }
}

#[pyclass(
    name = "ParameterValueDistribution",
    module = "scenariogeneration.xosc"
)]
#[derive(Clone)]
pub(crate) struct PyParameterValueDistribution {
    pub(crate) inner: ParameterValueDistribution,
}

impl PyParameterValueDistribution {
    pub(crate) fn from_inner(inner: ParameterValueDistribution) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyParameterValueDistribution {
    #[new]
    #[pyo3(signature = (description, author, scenario_file, parameter_distribution, osc_minor_version=4, header_properties=None, license=None))]
    fn new(
        description: String,
        author: String,
        scenario_file: String,
        parameter_distribution: &Bound<'_, PyAny>,
        osc_minor_version: i32,
        header_properties: Option<&Bound<'_, PyAny>>,
        license: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let distribution =
            if let Ok(stochastic) = parameter_distribution.extract::<PyRef<'_, PyStochastic>>() {
                ParameterDistribution::Stochastic(stochastic.inner.clone())
            } else if let Ok(deterministic) =
                parameter_distribution.extract::<PyRef<'_, PyDeterministic>>()
            {
                ParameterDistribution::Deterministic(deterministic.inner.clone())
            } else {
                return Err(PyTypeError::new_err(
                    "parameter_distribution is not of type Stochastic or Deterministic",
                ));
            };
        let mut header = FileHeader::new(
            author,
            description,
            OpenScenarioVersion::new(1, osc_minor_version),
        );
        if let Some(properties) = header_properties {
            let properties = properties
                .extract::<PyRef<'_, PyProperties>>()
                .map_err(|_| PyTypeError::new_err("header_properties is not of type Properties"))?;
            header = header.with_properties(properties.inner.clone());
        }
        if let Some(license) = license {
            let license = license
                .extract::<PyRef<'_, PyLicense>>()
                .map_err(|_| PyTypeError::new_err("license is not of type License"))?;
            header = header.with_license(license.inner.clone());
        }
        Ok(Self {
            inner: ParameterValueDistribution::new(header, scenario_file, distribution),
        })
    }

    fn get_element<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        xml_to_element(py, &xml)
    }

    #[staticmethod]
    fn parse(element: &Bound<'_, PyAny>) -> PyResult<Self> {
        let xml = element_to_xml(element)?;
        ParameterValueDistribution::parse_xml(&xml, state::current_version())
            .map(|inner| Self { inner })
            .map_err(map_engine_error)
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else {
            return false;
        };
        self.inner.header().author() == other.inner.header().author()
            && self.inner.header().description() == other.inner.header().description()
            && self.inner.header().properties() == other.inner.header().properties()
            && self.inner.scenario_file() == other.inner.scenario_file()
            && self.inner.distribution() == other.inner.distribution()
    }

    #[pyo3(signature = (filename, prettyprint=true, encoding="utf-8"))]
    fn write_xml(&self, filename: String, prettyprint: bool, encoding: &str) -> PyResult<()> {
        let _ = prettyprint;
        if encoding.to_ascii_lowercase().replace('-', "") != "utf8" {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "only utf-8 encoding is supported by the Rust implementation",
            ));
        }
        let xml = self
            .inner
            .to_xml(state::current_version())
            .map_err(map_engine_error)?;
        std::fs::write(&filename, xml)
            .map_err(|error| pyo3::exceptions::PyOSError::new_err(error.to_string()))
    }

    #[getter]
    fn header(&self) -> PyFileHeader {
        PyFileHeader::from_inner(self.inner.header().clone())
    }

    #[getter]
    fn scenario_file(&self) -> &str {
        self.inner.scenario_file()
    }

    #[getter]
    fn parameter_distribution(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match self.inner.distribution() {
            ParameterDistribution::Stochastic(inner) => Ok(Py::new(
                py,
                PyStochastic {
                    inner: inner.clone(),
                },
            )?
            .into_any()),
            ParameterDistribution::Deterministic(inner) => Ok(Py::new(
                py,
                PyDeterministic {
                    inner: inner.clone(),
                },
            )?
            .into_any()),
        }
    }
}

#[pyclass(
    name = "_StochasticFactory",
    module = "scenariogeneration.xosc.parameters"
)]
struct PyStochasticFactory;

#[pymethods]
impl PyStochasticFactory {
    #[staticmethod]
    fn parse_distribution(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        distribution_to_py(
            py,
            StochasticDistribution::parse_xml(&xml, state::current_version())
                .map_err(map_engine_error)?,
        )
    }
}

#[pyclass(
    name = "_DeterministicFactory",
    module = "scenariogeneration.xosc.parameters"
)]
struct PyDeterministicFactory;

#[pymethods]
impl PyDeterministicFactory {
    #[staticmethod]
    fn parse_distribution(py: Python<'_>, element: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
        let xml = element_to_xml(element)?;
        deterministic_distribution_to_py(
            py,
            DeterministicDistribution::parse_xml(&xml).map_err(map_engine_error)?,
        )
    }
}

pub(crate) fn register_public(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRange>()?;
    module.add_class::<PyStochastic>()?;
    module.add_class::<PyNormalDistribution>()?;
    module.add_class::<PyLogNormalDistribution>()?;
    module.add_class::<PyUniformDistribution>()?;
    module.add_class::<PyPoissonDistribution>()?;
    module.add_class::<PyHistogram>()?;
    module.add_class::<PyProbabilityDistributionSet>()?;
    module.add_class::<PyParameterValueSet>()?;
    module.add_class::<PyDeterministicMultiParameterDistribution>()?;
    module.add_class::<PyDistributionRange>()?;
    module.add_class::<PyDistributionSet>()?;
    module.add_class::<PyDeterministic>()?;
    module.add_class::<PyParameterValueDistribution>()?;
    Ok(())
}

pub(crate) fn register_parameters(module: &Bound<'_, PyModule>) -> PyResult<()> {
    register_public(module)?;
    module.add_class::<PyHistogramBin>()?;
    module.add_class::<PyDistributionElement>()?;
    module.add_class::<PyStochasticFactory>()?;
    module.add_class::<PyDeterministicFactory>()?;
    Ok(())
}

macro_rules! py_version_methods {
    ($($py:ty),+ $(,)?) => {
        $(
            #[pymethods]
            impl $py {
                #[pyo3(name = "setVersion", signature = (major=1, minor=4))]
                fn set_version(&self, major: i32, minor: i32) {
                    state::set_version(major, minor);
                }

                #[pyo3(name = "isVersion", signature = (major=1, minor=4))]
                fn is_version(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    version.major() == major && version.minor() == minor
                }

                #[pyo3(name = "isVersionEqLess", signature = (major=1, minor=4))]
                fn is_version_eq_less(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    major >= version.major() && minor >= version.minor()
                }

                #[pyo3(name = "isVersionEqLarger", signature = (major=1, minor=4))]
                fn is_version_eq_larger(&self, major: i32, minor: i32) -> bool {
                    let version = state::current_version();
                    major <= version.major() && minor <= version.minor()
                }
            }
        )+
    };
}

py_version_methods!(
    PyRange,
    PyHistogramBin,
    PyDistributionElement,
    PyStochastic,
    PyNormalDistribution,
    PyLogNormalDistribution,
    PyUniformDistribution,
    PyPoissonDistribution,
    PyHistogram,
    PyProbabilityDistributionSet,
    PyParameterValueSet,
    PyDeterministicMultiParameterDistribution,
    PyDistributionRange,
    PyDistributionSet,
    PyDeterministic,
    PyParameterValueDistribution,
);
