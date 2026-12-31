use sg_engine::ErrorCode;
use sg_engine::xosc::{
    Deterministic, DeterministicDistribution, DeterministicMultiParameterDistribution,
    DistributionRange, DistributionSet, FileHeader, Histogram, LogNormalDistribution,
    NormalDistribution, OpenScenarioVersion, ParameterDistribution, ParameterValueDistribution,
    ParameterValueSet, PoissonDistribution, ProbabilityDistributionSet, Range, Stochastic,
    StochasticDistribution, UniformDistribution,
};

const DATE: &str = "2026-12-29T12:34:56.789000";

#[test]
fn range_and_weighted_distributions_round_trip() {
    let range = Range::new(
        sg_engine::xosc::NumericValue::number(0.0),
        sg_engine::xosc::NumericValue::number(1.0),
    );
    let xml = range.to_xml("Range").unwrap();
    assert_eq!(xml, "<Range lowerLimit=\"0.0\" upperLimit=\"1.0\"/>");
    assert_eq!(Range::parse_xml(&xml).unwrap(), range);

    let mut histogram = Histogram::new();
    histogram.add_bin(
        sg_engine::xosc::NumericValue::number(1.0),
        Some(range.clone()),
    );
    let histogram_xml = histogram.to_xml().unwrap();
    assert_eq!(Histogram::parse_xml(&histogram_xml).unwrap(), histogram);
    assert_eq!(
        Histogram::new().to_xml().unwrap_err().message(),
        "The Histogram has no bins, please use add_bin to add at least one."
    );

    let mut set = ProbabilityDistributionSet::new();
    set.add_set("12", sg_engine::xosc::NumericValue::number(2.0));
    let xml = set.to_xml().unwrap();
    assert_eq!(ProbabilityDistributionSet::parse_xml(&xml).unwrap(), set);
    assert_eq!(
        ProbabilityDistributionSet::new()
            .to_xml()
            .unwrap_err()
            .message(),
        "No sets were added to the ProbabilityDistributionSet, please use add_set"
    );
}

#[test]
fn stochastic_distributions_preserve_versions_and_errors() {
    let normal = NormalDistribution::new(
        sg_engine::xosc::NumericValue::number(0.0),
        sg_engine::xosc::NumericValue::number(1.0),
        None,
    );
    assert_eq!(
        NormalDistribution::parse_xml(&normal.to_xml().unwrap()).unwrap(),
        normal
    );

    let log_normal = LogNormalDistribution::new(
        sg_engine::xosc::NumericValue::number(1.0),
        sg_engine::xosc::NumericValue::number(2.0),
        None,
    )
    .unwrap();
    assert_eq!(
        log_normal
            .to_xml(OpenScenarioVersion::new(1, 2))
            .unwrap_err()
            .code(),
        ErrorCode::VersionFeature
    );
    assert_eq!(
        LogNormalDistribution::parse_xml(
            &log_normal.to_xml(OpenScenarioVersion::new(1, 3)).unwrap()
        )
        .unwrap(),
        log_normal
    );
    assert_eq!(
        LogNormalDistribution::new(
            sg_engine::xosc::NumericValue::number(1.0),
            sg_engine::xosc::NumericValue::number(-1.0),
            None,
        )
        .unwrap_err()
        .message(),
        "Variance cannot be negative"
    );

    let range = Range::new(
        sg_engine::xosc::NumericValue::number(1.0),
        sg_engine::xosc::NumericValue::number(3.0),
    );
    assert_eq!(
        UniformDistribution::parse_xml(&UniformDistribution::new(range.clone()).to_xml().unwrap())
            .unwrap(),
        UniformDistribution::new(range.clone())
    );
    let poisson = PoissonDistribution::new("3", Some(range));
    assert_eq!(
        PoissonDistribution::parse_xml(&poisson.to_xml().unwrap()).unwrap(),
        poisson
    );
}

#[test]
fn stochastic_collection_keeps_distribution_order() {
    let mut stochastic = Stochastic::new(100, Some("1.234".to_owned()));
    stochastic.add_distribution(
        "myparam1",
        StochasticDistribution::Normal(NormalDistribution::new(
            sg_engine::xosc::NumericValue::number(0.0),
            sg_engine::xosc::NumericValue::number(1.0),
            None,
        )),
    );
    let xml = stochastic.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert_eq!(
        Stochastic::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        stochastic
    );
    assert_eq!(
        Stochastic::new(1, None)
            .to_xml(OpenScenarioVersion::latest())
            .unwrap_err()
            .message(),
        "No distribution has been added"
    );
}

#[test]
fn deterministic_collections_round_trip_in_python_order() {
    let mut value_set = ParameterValueSet::new();
    value_set.add_parameter("myparam1", "1");
    assert_eq!(
        ParameterValueSet::parse_xml(&value_set.to_xml().unwrap()).unwrap(),
        value_set
    );

    let mut multi = DeterministicMultiParameterDistribution::new();
    multi.add_value_set(value_set);
    assert_eq!(
        DeterministicMultiParameterDistribution::parse_xml(&multi.to_xml().unwrap()).unwrap(),
        multi
    );
    assert_eq!(
        DeterministicMultiParameterDistribution::new()
            .to_xml()
            .unwrap_err()
            .message(),
        "No sets have been added"
    );

    let mut set = DistributionSet::new();
    set.add_value("1").add_value("2");
    assert_eq!(
        DistributionSet::parse_xml(&set.to_xml().unwrap()).unwrap(),
        set
    );
    let range = DistributionRange::new(
        "1",
        Range::new(
            sg_engine::xosc::NumericValue::number(0.0),
            sg_engine::xosc::NumericValue::number(3.0),
        ),
    );
    assert_eq!(
        DistributionRange::parse_xml(&range.to_xml().unwrap()).unwrap(),
        range
    );

    let mut deterministic = Deterministic::new();
    deterministic.add_multi_distribution(multi);
    deterministic.add_single_distribution("myparam", DeterministicDistribution::Range(range));
    let xml = deterministic.to_xml().unwrap();
    assert_eq!(Deterministic::parse_xml(&xml).unwrap(), deterministic);
}

#[test]
fn parameter_value_distribution_round_trips_as_a_document() {
    let header = FileHeader::new(
        "Mandolin",
        "my_parametrization",
        OpenScenarioVersion::latest(),
    )
    .with_creation_date(DATE);
    let mut stochastic = Stochastic::new(100, Some("1.234".to_owned()));
    stochastic.add_distribution(
        "myparam1",
        StochasticDistribution::Normal(NormalDistribution::new(
            sg_engine::xosc::NumericValue::number(0.0),
            sg_engine::xosc::NumericValue::number(1.0),
            None,
        )),
    );
    let document = ParameterValueDistribution::new(
        header,
        "my_test.xosc",
        ParameterDistribution::Stochastic(stochastic),
    );
    let xml = document.to_xml(OpenScenarioVersion::latest()).unwrap();
    assert!(xml.starts_with(
        "<OpenSCENARIO xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xsi:noNamespaceSchemaLocation=\"OpenScenario.xsd\"><FileHeader"
    ));
    assert_eq!(
        ParameterValueDistribution::parse_xml(&xml, OpenScenarioVersion::latest()).unwrap(),
        document
    );
    assert_eq!(
        document
            .to_xml(OpenScenarioVersion::new(1, 0))
            .unwrap_err()
            .message(),
        "Everything related to ParameterValueDistribution was introduced in OpenSCENARIO V1.1"
    );
}
