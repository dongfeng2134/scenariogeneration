use std::time::Instant;

use sg_engine::xodr::{
    ContactPoint, ElementType, LaneSide, Line, OpenDrive, create_road,
    validate_schema_xml as validate_xodr_schema,
};
use sg_engine::xosc::{
    Catalog, Entities, FileHeader, Init, OpenScenarioVersion, ParameterDeclarations, RoadNetwork,
    Scenario, StoryBoard,
};

fn median_ms<F>(iterations: usize, mut operation: F) -> f64
where
    F: FnMut(),
{
    operation();
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        operation();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn build_network(road_count: i32) -> Result<(OpenDrive, String), sg_engine::Error> {
    let mut network = OpenDrive::new("bench", "1", "9", None::<String>);
    for road_id in 1..=road_count {
        let mut road = create_road(
            Line::new(100.0),
            road_id,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            None,
            3.0,
            None,
        )?;
        if road_id > 1 {
            road.add_predecessor(ElementType::Road, road_id - 1, Some(ContactPoint::End), 0)?;
        }
        if road_id < road_count {
            road.add_successor(ElementType::Road, road_id + 1, Some(ContactPoint::Start), 0)?;
        }
        if road_id == 1 {
            road.planview_mut().set_start_point(0.0, 0.0, 0.0);
        }
        network.add_road(road)?;
    }
    network.adjust_roads_and_lanes()?;
    let xml = network.to_document_xml()?;
    Ok((network, xml))
}

fn build_scenario() -> Scenario {
    Scenario::new(
        FileHeader::new("bench", "benchmark", OpenScenarioVersion::new(1, 4)),
        ParameterDeclarations::new(),
        Entities::new(),
        StoryBoard::new(Init::new(), None).expect("empty storyboard should be valid"),
        RoadNetwork::new(None::<String>, None::<String>),
        Catalog::new(),
        None,
        None,
    )
    .expect("empty scenario should be valid")
}

fn main() {
    for road_count in [10, 100, 200] {
        let (_, xml) = build_network(road_count).expect("benchmark network should build");
        let build_ms = median_ms(5, || {
            let _ = build_network(road_count).expect("benchmark network should build");
        });
        let validate_ms = median_ms(10, || {
            let _ = validate_xodr_schema(&xml).expect("benchmark network should validate");
        });
        println!(
            "xodr roads={road_count} build_adjust_serialize_ms={build_ms:.4} validate_ms={validate_ms:.4}"
        );
    }

    let scenario = build_scenario();
    let xml = scenario
        .to_xml(OpenScenarioVersion::new(1, 4))
        .expect("scenario should serialize");
    let serialize_ms = median_ms(100, || {
        let _ = scenario
            .to_xml(OpenScenarioVersion::new(1, 4))
            .expect("scenario should serialize");
    });
    let parse_ms = median_ms(100, || {
        let _ = Scenario::parse_xml(&xml).expect("scenario should parse");
    });
    println!("xosc minimal serialize_ms={serialize_ms:.6} parse_ms={parse_ms:.6}");
}
