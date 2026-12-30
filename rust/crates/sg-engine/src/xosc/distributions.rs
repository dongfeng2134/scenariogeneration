use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, Event};

use crate::error::{Error, ErrorCode};

use super::file_header::FileHeader;
use super::license::required_attribute;
use super::numeric::NumericValue;
use super::parameter_assignment::ParameterAssignment;
use super::version::OpenScenarioVersion;

fn parse_document<'a>(xml: &'a str, expected_root: &str) -> Result<roxmltree::Document<'a>, Error> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
    if !document.root_element().has_tag_name(expected_root) {
        return Err(Error::new(
            ErrorCode::Xml,
            format!(
                "expected XML root element `{expected_root}`, found `{}`",
                document.root_element().tag_name().name()
            ),
        ));
    }
    Ok(document)
}

fn find_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    tag: &str,
) -> Result<roxmltree::Node<'a, 'input>, Error> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(tag))
        .ok_or_else(|| Error::missing_field(tag, node.tag_name().name()))
}

fn finish_xml(writer: Writer<Vec<u8>>) -> Result<String, Error> {
    String::from_utf8(writer.into_inner())
        .map_err(|error| Error::xml(format!("serialized XML is not valid UTF-8: {error}")))
}

fn write_empty(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Empty(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

fn write_start(
    writer: &mut Writer<Vec<u8>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), Error> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Start(element))
        .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))
}

/// Numeric lower and upper bounds used by parameter distributions.
#[derive(Debug, Clone)]
pub struct Range {
    lower: NumericValue,
    upper: NumericValue,
}

impl Range {
    pub fn new(lower: NumericValue, upper: NumericValue) -> Self {
        Self { lower, upper }
    }

    pub fn lower(&self) -> &NumericValue {
        &self.lower
    }

    pub fn upper(&self) -> &NumericValue {
        &self.upper
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("lowerLimit".to_owned(), self.lower.python_string()),
            ("upperLimit".to_owned(), self.upper.python_string()),
        ]
    }

    pub fn to_xml(&self, element_name: &str) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, element_name, &self.attributes())?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "Range")?;
        Self::parse_node(document.root_element())
    }

    pub(crate) fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "lowerLimit")?)?,
            NumericValue::parse(required_attribute(node, "upperLimit")?)?,
        ))
    }
}

impl PartialEq for Range {
    fn eq(&self, other: &Self) -> bool {
        self.lower.python_string() == other.lower.python_string()
            && self.upper.python_string() == other.upper.python_string()
    }
}
impl Eq for Range {}

/// One weighted range in a histogram distribution.
#[derive(Debug, Clone)]
pub struct HistogramBin {
    weight: NumericValue,
    range: Option<Range>,
}

impl HistogramBin {
    pub fn new(weight: NumericValue, range: Option<Range>) -> Self {
        Self { weight, range }
    }

    pub fn weight(&self) -> &NumericValue {
        &self.weight
    }

    pub fn range(&self) -> Option<&Range> {
        self.range.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("weight".to_owned(), self.weight.python_string())]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        let Some(range) = &self.range else {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No Range has been added to the Histogram bin",
            ));
        };
        write_start(&mut writer, "Bin", &self.attributes())?;
        writer
            .write_event(Event::Empty({
                let mut element = BytesStart::new("Range");
                for (key, value) in range.attributes() {
                    element.push_attribute((key.as_str(), value.as_str()));
                }
                element
            }))
            .map_err(|error| Error::xml(format!("failed to write Range: {error}")))?;
        writer
            .write_event(Event::End(BytesEnd::new("Bin")))
            .map_err(|error| Error::xml(format!("failed to write Bin: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "Bin")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let range = find_child(node, "Range")?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "weight")?)?,
            Some(Range::parse_node(range)?),
        ))
    }
}

impl PartialEq for HistogramBin {
    fn eq(&self, other: &Self) -> bool {
        self.weight.python_string() == other.weight.python_string() && self.range == other.range
    }
}
impl Eq for HistogramBin {}

/// One weighted value in a discrete probability distribution.
#[derive(Debug, Clone)]
pub struct DistributionElement {
    value: String,
    weight: NumericValue,
}

impl DistributionElement {
    pub fn new(value: impl Into<String>, weight: NumericValue) -> Self {
        Self {
            value: value.into(),
            weight,
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn weight(&self) -> &NumericValue {
        &self.weight
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            ("value".to_owned(), self.value.clone()),
            ("weight".to_owned(), self.weight.python_string()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_empty(&mut writer, "Element", &self.attributes())?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "Element")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(
            required_attribute(node, "value")?,
            NumericValue::parse(required_attribute(node, "weight")?)?,
        ))
    }
}

impl PartialEq for DistributionElement {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.weight.python_string() == other.weight.python_string()
    }
}
impl Eq for DistributionElement {}

/// Supported stochastic parameter distributions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StochasticDistribution {
    Normal(NormalDistribution),
    LogNormal(LogNormalDistribution),
    Uniform(UniformDistribution),
    Poisson(PoissonDistribution),
    Histogram(Histogram),
    ProbabilityDistributionSet(ProbabilityDistributionSet),
}

impl StochasticDistribution {
    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        match self {
            Self::Normal(value) => value.to_xml(),
            Self::LogNormal(value) => value.to_xml(version),
            Self::Uniform(value) => value.to_xml(),
            Self::Poisson(value) => value.to_xml(),
            Self::Histogram(value) => value.to_xml(),
            Self::ProbabilityDistributionSet(value) => value.to_xml(),
        }
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element(), version)
    }

    fn write_to(
        &self,
        writer: &mut Writer<Vec<u8>>,
        version: OpenScenarioVersion,
    ) -> Result<(), Error> {
        append_rendered(writer, &self.to_xml(version)?)
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("NormalDistribution"))
        {
            return NormalDistribution::parse_node(child).map(Self::Normal);
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("LogNormalDistribution"))
        {
            return LogNormalDistribution::parse_node(child).map(Self::LogNormal);
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("UniformDistribution"))
        {
            return UniformDistribution::parse_node(child).map(Self::Uniform);
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("PoissonDistribution"))
        {
            return PoissonDistribution::parse_node(child).map(Self::Poisson);
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Histogram"))
        {
            return Histogram::parse_node(child).map(Self::Histogram);
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("ProbabilityDistributionSet"))
        {
            return ProbabilityDistributionSet::parse_node(child)
                .map(Self::ProbabilityDistributionSet);
        }
        if node
            .children()
            .any(|child| child.is_element() && child.has_tag_name("UserDefinedDistribution"))
        {
            return Err(Error::named_exception(
                "NotAValidElement",
                "UserDefinedDistribution is not implemented yet.",
            ));
        }
        let _ = version;
        Err(Error::named_exception(
            "NotAValidElement",
            "element is not a valid Stochastic distribution",
        ))
    }
}

/// Stochastic parameter distribution collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stochastic {
    number_of_tests: i64,
    random_seed: Option<String>,
    distributions: Vec<(String, StochasticDistribution)>,
}

impl Stochastic {
    pub fn new(number_of_tests: i64, random_seed: Option<String>) -> Self {
        Self {
            number_of_tests,
            random_seed,
            distributions: Vec::new(),
        }
    }

    pub fn number_of_tests(&self) -> i64 {
        self.number_of_tests
    }

    pub fn random_seed(&self) -> Option<&str> {
        self.random_seed.as_deref()
    }

    pub fn distributions(&self) -> &[(String, StochasticDistribution)] {
        &self.distributions
    }

    pub fn add_distribution(
        &mut self,
        parameter_name: impl Into<String>,
        distribution: StochasticDistribution,
    ) -> &mut Self {
        self.distributions
            .push((parameter_name.into(), distribution));
        self
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = vec![(
            "numberOfTestRuns".to_owned(),
            self.number_of_tests.to_string(),
        )];
        if let Some(seed) = &self.random_seed {
            attributes.push(("randomSeed".to_owned(), seed.clone()));
        }
        attributes
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        if self.distributions.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No distribution has been added",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "Stochastic", &self.attributes())?;
        for (parameter, distribution) in &self.distributions {
            write_start(
                &mut writer,
                "StochasticDistribution",
                &[("parameterName".to_owned(), parameter.clone())],
            )?;
            distribution.write_to(&mut writer, version)?;
            writer
                .write_event(Event::End(BytesEnd::new("StochasticDistribution")))
                .map_err(|error| {
                    Error::xml(format!("failed to write StochasticDistribution: {error}"))
                })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Stochastic")))
            .map_err(|error| Error::xml(format!("failed to write Stochastic: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = parse_document(xml, "Stochastic")?;
        Self::parse_node(document.root_element(), version)
    }

    fn parse_node(
        node: roxmltree::Node<'_, '_>,
        version: OpenScenarioVersion,
    ) -> Result<Self, Error> {
        let number_of_tests = required_attribute(node, "numberOfTestRuns")?
            .parse::<i64>()
            .map_err(|_| {
                Error::invalid_attribute(
                    "numberOfTestRuns",
                    node.attribute("numberOfTestRuns").unwrap_or(""),
                    "an integer",
                )
            })?;
        let mut stochastic = Self::new(
            number_of_tests,
            node.attribute("randomSeed").map(str::to_owned),
        );
        for distribution in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("StochasticDistribution"))
        {
            let name = required_attribute(distribution, "parameterName")?;
            stochastic.distributions.push((
                name.to_owned(),
                StochasticDistribution::parse_node(distribution, version)?,
            ));
        }
        Ok(stochastic)
    }
}

/// Normal distribution.
#[derive(Debug, Clone)]
pub struct NormalDistribution {
    expected_value: NumericValue,
    variance: NumericValue,
    range: Option<Range>,
}

impl NormalDistribution {
    pub fn new(expected_value: NumericValue, variance: NumericValue, range: Option<Range>) -> Self {
        Self {
            expected_value,
            variance,
            range,
        }
    }

    pub fn expected_value(&self) -> &NumericValue {
        &self.expected_value
    }

    pub fn variance(&self) -> &NumericValue {
        &self.variance
    }

    pub fn range(&self) -> Option<&Range> {
        self.range.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "expectedValue".to_owned(),
                self.expected_value.python_string(),
            ),
            ("variance".to_owned(), self.variance.python_string()),
        ]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        write_distribution_with_range(
            "NormalDistribution",
            &self.attributes(),
            self.range.as_ref(),
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "NormalDistribution")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let range = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Range"))
            .map(Range::parse_node)
            .transpose()?;
        Ok(Self::new(
            NumericValue::parse(required_attribute(node, "expectedValue")?)?,
            NumericValue::parse(required_attribute(node, "variance")?)?,
            range,
        ))
    }
}

impl PartialEq for NormalDistribution {
    fn eq(&self, other: &Self) -> bool {
        self.expected_value.python_string() == other.expected_value.python_string()
            && self.variance.python_string() == other.variance.python_string()
            && self.range == other.range
    }
}
impl Eq for NormalDistribution {}

/// Log-normal distribution.
#[derive(Debug, Clone)]
pub struct LogNormalDistribution {
    expected_value: NumericValue,
    variance: NumericValue,
    range: Option<Range>,
}

impl LogNormalDistribution {
    pub fn new(
        expected_value: NumericValue,
        variance: NumericValue,
        range: Option<Range>,
    ) -> Result<Self, Error> {
        if let NumericValue::Number(variance) = &variance
            && *variance < 0.0
        {
            return Err(Error::validation("Variance cannot be negative"));
        }
        if let Some(range) = &range
            && let NumericValue::Number(lower) = range.lower()
            && *lower < 0.0
        {
            return Err(Error::validation(
                "For lognormal, the lower limit has to be positive.",
            ));
        }
        Ok(Self {
            expected_value,
            variance,
            range,
        })
    }

    pub fn expected_value(&self) -> &NumericValue {
        &self.expected_value
    }

    pub fn variance(&self) -> &NumericValue {
        &self.variance
    }

    pub fn range(&self) -> Option<&Range> {
        self.range.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![
            (
                "expectedValue".to_owned(),
                self.expected_value.python_string(),
            ),
            ("variance".to_owned(), self.variance.python_string()),
        ]
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        if version.major() == 1 && version.minor() <= 2 {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "LogNormalDistribution was introduced in OSC V1.3",
            ));
        }
        write_distribution_with_range(
            "LogNormalDistribution",
            &self.attributes(),
            self.range.as_ref(),
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "LogNormalDistribution")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let range = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Range"))
            .map(Range::parse_node)
            .transpose()?;
        Self::new(
            NumericValue::parse(required_attribute(node, "expectedValue")?)?,
            NumericValue::parse(required_attribute(node, "variance")?)?,
            range,
        )
    }
}

impl PartialEq for LogNormalDistribution {
    fn eq(&self, other: &Self) -> bool {
        self.expected_value.python_string() == other.expected_value.python_string()
            && self.variance.python_string() == other.variance.python_string()
            && self.range == other.range
    }
}
impl Eq for LogNormalDistribution {}

fn write_distribution_with_range(
    name: &str,
    attributes: &[(String, String)],
    range: Option<&Range>,
) -> Result<String, Error> {
    let mut writer = Writer::new(Vec::new());
    if let Some(range) = range {
        write_start(&mut writer, name, attributes)?;
        write_empty(&mut writer, "Range", &range.attributes())?;
        writer
            .write_event(Event::End(BytesEnd::new(name)))
            .map_err(|error| Error::xml(format!("failed to write {name}: {error}")))?;
    } else {
        write_empty(&mut writer, name, attributes)?;
    }
    finish_xml(writer)
}

/// Uniform distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniformDistribution {
    range: Range,
}

impl UniformDistribution {
    pub fn new(range: Range) -> Self {
        Self { range }
    }

    pub fn range(&self) -> &Range {
        &self.range
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "UniformDistribution", &[])?;
        write_empty(&mut writer, "Range", &self.range.attributes())?;
        writer
            .write_event(Event::End(BytesEnd::new("UniformDistribution")))
            .map_err(|error| Error::xml(format!("failed to write UniformDistribution: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "UniformDistribution")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        Ok(Self::new(Range::parse_node(find_child(node, "Range")?)?))
    }
}

/// Poisson distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoissonDistribution {
    expected_value: String,
    range: Option<Range>,
}

impl PoissonDistribution {
    pub fn new(expected_value: impl Into<String>, range: Option<Range>) -> Self {
        Self {
            expected_value: expected_value.into(),
            range,
        }
    }

    pub fn expected_value(&self) -> &str {
        &self.expected_value
    }

    pub fn range(&self) -> Option<&Range> {
        self.range.as_ref()
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("expectedValue".to_owned(), self.expected_value.clone())]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        write_distribution_with_range(
            "PoissonDistribution",
            &self.attributes(),
            self.range.as_ref(),
        )
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "PoissonDistribution")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let range = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Range"))
            .map(Range::parse_node)
            .transpose()?;
        Ok(Self::new(required_attribute(node, "expectedValue")?, range))
    }
}

/// Histogram stochastic distribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Histogram {
    bins: Vec<HistogramBin>,
}

impl Histogram {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bins(&self) -> &[HistogramBin] {
        &self.bins
    }

    pub fn add_bin(&mut self, weight: NumericValue, range: Option<Range>) -> &mut Self {
        self.bins.push(HistogramBin::new(weight, range));
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if self.bins.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "The Histogram has no bins, please use add_bin to add at least one.",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "Histogram", &[])?;
        for bin in &self.bins {
            let Some(range) = &bin.range else {
                return Err(Error::named_exception(
                    "NotEnoughInputArguments",
                    "No Range has been added to the Histogram bin",
                ));
            };
            write_start(&mut writer, "Bin", &bin.attributes())?;
            write_empty(&mut writer, "Range", &range.attributes())?;
            writer
                .write_event(Event::End(BytesEnd::new("Bin")))
                .map_err(|error| Error::xml(format!("failed to write Bin: {error}")))?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Histogram")))
            .map_err(|error| Error::xml(format!("failed to write Histogram: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "Histogram")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut histogram = Self::new();
        for bin in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Bin"))
        {
            histogram.bins.push(HistogramBin::parse_node(bin)?);
        }
        Ok(histogram)
    }
}

/// Discrete weighted probability distribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProbabilityDistributionSet {
    values: Vec<DistributionElement>,
}

impl ProbabilityDistributionSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn values(&self) -> &[DistributionElement] {
        &self.values
    }

    pub fn add_set(&mut self, value: impl Into<String>, weight: NumericValue) -> &mut Self {
        self.values.push(DistributionElement::new(value, weight));
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if self.values.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No sets were added to the ProbabilityDistributionSet, please use add_set",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "ProbabilityDistributionSet", &[])?;
        for value in &self.values {
            write_empty(&mut writer, "Element", &value.attributes())?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ProbabilityDistributionSet")))
            .map_err(|error| {
                Error::xml(format!(
                    "failed to write ProbabilityDistributionSet: {error}"
                ))
            })?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "ProbabilityDistributionSet")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut distribution = Self::new();
        for element in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Element"))
        {
            distribution
                .values
                .push(DistributionElement::parse_node(element)?);
        }
        Ok(distribution)
    }
}

/// Parameter assignment set used by multi-parameter deterministic distributions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParameterValueSet {
    assignments: Vec<ParameterAssignment>,
}

impl ParameterValueSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assignments(&self) -> &[ParameterAssignment] {
        &self.assignments
    }

    pub fn add_parameter(
        &mut self,
        parameter_ref: impl Into<String>,
        value: impl Into<String>,
    ) -> &mut Self {
        self.assignments
            .push(ParameterAssignment::new(parameter_ref, value));
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if self.assignments.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No sets have been added",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "ParameterValueSet", &[])?;
        for assignment in &self.assignments {
            write_empty(
                &mut writer,
                "ParameterAssignment",
                &[
                    (
                        "parameterRef".to_owned(),
                        assignment.parameter_ref().to_owned(),
                    ),
                    ("value".to_owned(), assignment.value().to_owned()),
                ],
            )?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ParameterValueSet")))
            .map_err(|error| Error::xml(format!("failed to write ParameterValueSet: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "ParameterValueSet")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut set = Self::new();
        for assignment in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ParameterAssignment"))
        {
            set.assignments.push(ParameterAssignment::new(
                required_attribute(assignment, "parameterRef")?,
                required_attribute(assignment, "value")?,
            ));
        }
        Ok(set)
    }
}

/// Collection of parameter value sets in a deterministic distribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeterministicMultiParameterDistribution {
    sets: Vec<ParameterValueSet>,
}

impl DeterministicMultiParameterDistribution {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sets(&self) -> &[ParameterValueSet] {
        &self.sets
    }

    pub fn add_value_set(&mut self, set: ParameterValueSet) -> &mut Self {
        self.sets.push(set);
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if self.sets.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No sets have been added",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "DeterministicMultiParameterDistribution", &[])?;
        write_start(&mut writer, "ValueSetDistribution", &[])?;
        for set in &self.sets {
            append_rendered(&mut writer, &set.to_xml()?)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ValueSetDistribution")))
            .map_err(|error| {
                Error::xml(format!("failed to write ValueSetDistribution: {error}"))
            })?;
        writer
            .write_event(Event::End(BytesEnd::new(
                "DeterministicMultiParameterDistribution",
            )))
            .map_err(|error| {
                Error::xml(format!(
                    "failed to write DeterministicMultiParameterDistribution: {error}"
                ))
            })?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "DeterministicMultiParameterDistribution")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut distribution = Self::new();
        for wrapper in node
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("ValueSetDistribution"))
        {
            for set in wrapper
                .children()
                .filter(|child| child.is_element() && child.has_tag_name("ParameterValueSet"))
            {
                distribution.sets.push(ParameterValueSet::parse_node(set)?);
            }
        }
        Ok(distribution)
    }
}

fn append_rendered(writer: &mut Writer<Vec<u8>>, xml: &str) -> Result<(), Error> {
    let fragment = roxmltree::Document::parse(xml)
        .map_err(|error| Error::xml(format!("failed to parse generated XML: {error}")))?;
    let root = fragment.root_element();
    let mut start = BytesStart::new(root.tag_name().name());
    for attribute in root.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if root.children().any(|child| child.is_element()) {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in root.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(root.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}

fn append_node(writer: &mut Writer<Vec<u8>>, node: roxmltree::Node<'_, '_>) -> Result<(), Error> {
    let mut start = BytesStart::new(node.tag_name().name());
    for attribute in node.attributes() {
        start.push_attribute((attribute.name(), attribute.value()));
    }
    if node.children().any(|child| child.is_element()) {
        writer
            .write_event(Event::Start(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))?;
        for child in node.children().filter(roxmltree::Node::is_element) {
            append_node(writer, child)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new(node.tag_name().name())))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    } else {
        writer
            .write_event(Event::Empty(start))
            .map_err(|error| Error::xml(format!("failed to append XML: {error}")))
    }
}

/// Range-based deterministic single-parameter distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionRange {
    step_width: String,
    range: Range,
}

impl DistributionRange {
    pub fn new(step_width: impl Into<String>, range: Range) -> Self {
        Self {
            step_width: step_width.into(),
            range,
        }
    }

    pub fn step_width(&self) -> &str {
        &self.step_width
    }

    pub fn range(&self) -> &Range {
        &self.range
    }

    pub fn attributes(&self) -> Vec<(String, String)> {
        vec![("stepWidth".to_owned(), self.step_width.clone())]
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "DistributionRange", &self.attributes())?;
        write_empty(&mut writer, "Range", &self.range.attributes())?;
        writer
            .write_event(Event::End(BytesEnd::new("DistributionRange")))
            .map_err(|error| Error::xml(format!("failed to write DistributionRange: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "DistributionRange")?;
        let node = document.root_element();
        Ok(Self::new(
            required_attribute(node, "stepWidth")?,
            Range::parse_node(find_child(node, "Range")?)?,
        ))
    }
}

/// Value-set deterministic single-parameter distribution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DistributionSet {
    values: Vec<String>,
}

impl DistributionSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn values(&self) -> &[String] {
        &self.values
    }

    pub fn add_value(&mut self, value: impl Into<String>) -> &mut Self {
        self.values.push(value.into());
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        if self.values.is_empty() {
            return Err(Error::named_exception(
                "NotEnoughInputArguments",
                "No values have been added to the DistributionSet",
            ));
        }
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "DistributionSet", &[])?;
        for value in &self.values {
            write_empty(
                &mut writer,
                "Element",
                &[("value".to_owned(), value.clone())],
            )?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("DistributionSet")))
            .map_err(|error| Error::xml(format!("failed to write DistributionSet: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "DistributionSet")?;
        let mut set = Self::new();
        for element in document
            .root_element()
            .children()
            .filter(|child| child.is_element() && child.has_tag_name("Element"))
        {
            set.values
                .push(required_attribute(element, "value")?.to_owned());
        }
        Ok(set)
    }
}

/// Deterministic single-parameter distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeterministicDistribution {
    Range(DistributionRange),
    Set(DistributionSet),
}

impl DeterministicDistribution {
    pub fn to_xml(&self) -> Result<String, Error> {
        match self {
            Self::Range(value) => value.to_xml(),
            Self::Set(value) => value.to_xml(),
        }
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = roxmltree::Document::parse(xml)
            .map_err(|error| Error::xml(format!("failed to parse XML: {error}")))?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("DistributionSet"))
        {
            return Ok(Self::Set(DistributionSet::parse_xml(&render_node(child)?)?));
        }
        if let Some(child) = node
            .children()
            .find(|child| child.is_element() && child.has_tag_name("DistributionRange"))
        {
            return Ok(Self::Range(DistributionRange::parse_xml(&render_node(
                child,
            )?)?));
        }
        Err(Error::named_exception(
            "NotAValidElement",
            "element is not a valid deterministic distribution",
        ))
    }
}

/// Deterministic parameter distribution collection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deterministic {
    multi_distributions: Vec<DeterministicMultiParameterDistribution>,
    single_distributions: Vec<(String, DeterministicDistribution)>,
}

impl Deterministic {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn multi_distributions(&self) -> &[DeterministicMultiParameterDistribution] {
        &self.multi_distributions
    }

    pub fn single_distributions(&self) -> &[(String, DeterministicDistribution)] {
        &self.single_distributions
    }

    pub fn add_multi_distribution(
        &mut self,
        distribution: DeterministicMultiParameterDistribution,
    ) -> &mut Self {
        self.multi_distributions.push(distribution);
        self
    }

    pub fn add_single_distribution(
        &mut self,
        parameter_name: impl Into<String>,
        distribution: DeterministicDistribution,
    ) -> &mut Self {
        self.single_distributions
            .push((parameter_name.into(), distribution));
        self
    }

    pub fn to_xml(&self) -> Result<String, Error> {
        let mut writer = Writer::new(Vec::new());
        write_start(&mut writer, "Deterministic", &[])?;
        for distribution in &self.multi_distributions {
            append_rendered(&mut writer, &distribution.to_xml()?)?;
        }
        for (parameter, distribution) in &self.single_distributions {
            write_start(
                &mut writer,
                "DeterministicSingleParameterDistribution",
                &[("parameterName".to_owned(), parameter.clone())],
            )?;
            append_rendered(&mut writer, &distribution.to_xml()?)?;
            writer
                .write_event(Event::End(BytesEnd::new(
                    "DeterministicSingleParameterDistribution",
                )))
                .map_err(|error| {
                    Error::xml(format!(
                        "failed to write DeterministicSingleParameterDistribution: {error}"
                    ))
                })?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("Deterministic")))
            .map_err(|error| Error::xml(format!("failed to write Deterministic: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str) -> Result<Self, Error> {
        let document = parse_document(xml, "Deterministic")?;
        Self::parse_node(document.root_element())
    }

    fn parse_node(node: roxmltree::Node<'_, '_>) -> Result<Self, Error> {
        let mut deterministic = Self::new();
        for single in node.children().filter(|child| {
            child.is_element() && child.has_tag_name("DeterministicSingleParameterDistribution")
        }) {
            deterministic.single_distributions.push((
                required_attribute(single, "parameterName")?.to_owned(),
                DeterministicDistribution::parse_node(single)?,
            ));
        }
        for multi in node.children().filter(|child| {
            child.is_element() && child.has_tag_name("DeterministicMultiParameterDistribution")
        }) {
            deterministic.multi_distributions.push(
                DeterministicMultiParameterDistribution::parse_xml(&render_node(multi)?)?,
            );
        }
        Ok(deterministic)
    }
}

fn render_node(node: roxmltree::Node<'_, '_>) -> Result<String, Error> {
    let mut writer = Writer::new(Vec::new());
    append_node(&mut writer, node)?;
    finish_xml(writer)
}

/// Top-level OpenSCENARIO parameter value distribution document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterValueDistribution {
    header: FileHeader,
    scenario_file: String,
    distribution: ParameterDistribution,
}

/// Either supported top-level distribution form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParameterDistribution {
    Stochastic(Stochastic),
    Deterministic(Deterministic),
}

impl ParameterDistribution {
    fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        match self {
            Self::Stochastic(value) => value.to_xml(version),
            Self::Deterministic(value) => value.to_xml(),
        }
    }
}

impl ParameterValueDistribution {
    pub fn new(
        header: FileHeader,
        scenario_file: impl Into<String>,
        distribution: ParameterDistribution,
    ) -> Self {
        Self {
            header,
            scenario_file: scenario_file.into(),
            distribution,
        }
    }

    pub fn header(&self) -> &FileHeader {
        &self.header
    }

    pub fn scenario_file(&self) -> &str {
        &self.scenario_file
    }

    pub fn distribution(&self) -> &ParameterDistribution {
        &self.distribution
    }

    pub fn to_xml(&self, version: OpenScenarioVersion) -> Result<String, Error> {
        if version == OpenScenarioVersion::new(1, 0) {
            return Err(Error::new(
                ErrorCode::VersionFeature,
                "Everything related to ParameterValueDistribution was \
                 introduced in OpenSCENARIO V1.1",
            ));
        }
        let header_xml = self.header.to_xml()?;
        let distribution_xml = self.distribution.to_xml(version)?;
        let mut writer = Writer::new(Vec::new());
        let mut root = BytesStart::new("OpenSCENARIO");
        root.push_attribute(("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"));
        root.push_attribute(("xsi:noNamespaceSchemaLocation", "OpenScenario.xsd"));
        writer
            .write_event(Event::Start(root))
            .map_err(|error| Error::xml(format!("failed to write OpenSCENARIO: {error}")))?;
        append_rendered(&mut writer, &header_xml)?;
        write_start(&mut writer, "ParameterValueDistribution", &[])?;
        write_empty(
            &mut writer,
            "ScenarioFile",
            &[("filepath".to_owned(), self.scenario_file.clone())],
        )?;
        append_rendered(&mut writer, &distribution_xml)?;
        writer
            .write_event(Event::End(BytesEnd::new("ParameterValueDistribution")))
            .map_err(|error| {
                Error::xml(format!(
                    "failed to write ParameterValueDistribution: {error}"
                ))
            })?;
        writer
            .write_event(Event::End(BytesEnd::new("OpenSCENARIO")))
            .map_err(|error| Error::xml(format!("failed to write OpenSCENARIO: {error}")))?;
        finish_xml(writer)
    }

    pub fn parse_xml(xml: &str, version: OpenScenarioVersion) -> Result<Self, Error> {
        let document = parse_document(xml, "OpenSCENARIO")?;
        let root = document.root_element();
        let header = FileHeader::parse_xml(&render_node(find_child(root, "FileHeader")?)?)?;
        let distribution = find_child(root, "ParameterValueDistribution")?;
        let scenario_file =
            required_attribute(find_child(distribution, "ScenarioFile")?, "filepath")?.to_owned();
        let parameter_distribution = if let Some(stochastic) = distribution
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Stochastic"))
        {
            ParameterDistribution::Stochastic(Stochastic::parse_xml(
                &render_node(stochastic)?,
                version,
            )?)
        } else if let Some(deterministic) = distribution
            .children()
            .find(|child| child.is_element() && child.has_tag_name("Deterministic"))
        {
            ParameterDistribution::Deterministic(Deterministic::parse_xml(&render_node(
                deterministic,
            )?)?)
        } else {
            return Err(Error::named_exception(
                "NotAValidElement",
                "ParameterValueDistribution is missing a distribution",
            ));
        };
        Ok(Self::new(header, scenario_file, parameter_distribution))
    }
}
