use std::f64::consts::{FRAC_PI_2, PI};

use sg_engine::ErrorDetail;
use sg_engine::xodr::{
    Access, AccessRestrictionType, AdjustablePlanview, Arc, CommonJunctionCreator, Connection,
    ContactPoint, Corner, CornerLocal, Crg, CrgMode, CrossSectionCoefficients,
    CrossSectionProfileType, CrossSectionStrip, CrossSectionStripProfile, CrossSectionStripWidth,
    CrossSectionSurface, CrossSectionSurfaceStrips, CrossSectionTOffset, DirectJunctionCreator,
    Direction, Dynamic, ElementType, ElevationCalculator, ElevationProfile, ElevationRoadAdjuster,
    ExplicitRoadLine, Geometry, GeometryType, Junction, JunctionGroup, JunctionGroupType,
    JunctionType, Lane, LaneAccess, LaneAccessRestriction, LaneAccessRule, LaneDef, LaneLayer,
    LaneOffset, LaneSection, LaneSelection, LaneSide, LaneType, Lanes, LateralProfile, Line,
    MarkRule, Marking, ObjectType, OpenDrive, Outline, ParamPoly3, ParkingSpace, PlanView,
    Poly3Profile, Road, RoadBuilder, RoadConnection, RoadLine, RoadMark, RoadMarkColor,
    RoadMarkType, RoadMarkWeight, RoadObject, RoadObjectKind, RoadSide, RoadmarkRoadAdjuster,
    RoadsideObjectOptions, SideType, Signal, SignalLaneSemantic, SignalRestrictionType,
    SignalSemantics, Skeleton, SkeletonPolyline, SkeletonVertex, Spiral, StripMode, Tunnel,
    TunnelType, VehicleCategory, create_junction, create_lanes_merge_split, create_road,
    create_straight_road, get_lane_sec_and_s_for_lane_calc, solve_g2_clothoids,
    std_roadmark_broken, std_roadmark_broken_broken, std_roadmark_solid, std_roadmark_solid_solid,
    validate_schema_xml,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn line_and_arc_geometry_match_reference_endpoints() {
    let line = Line::new(1.0);
    let (x, y, h, length) = line.get_end_data(1.0, 1.0, 0.0);
    assert_close(x, 2.0, 1e-12);
    assert_close(y, 1.0, 1e-12);
    assert_close(h, 0.0, 1e-12);
    assert_close(length, 1.0, 1e-12);

    let arc = Arc::from_angle(1.0, PI).unwrap();
    let (x, y, h, length) = arc.get_end_data(0.0, 0.0, 0.0);
    assert_close(x, 0.0, 1e-9);
    assert_close(y, 2.0, 1e-9);
    assert_close(h, PI, 1e-9);
    assert_close(length, PI, 1e-9);

    let arc = Arc::from_angle(-1.0, -PI).unwrap();
    let (x, y, h, length) = arc.get_end_data(0.0, 0.0, 0.0);
    assert_close(x, 0.0, 1e-9);
    assert_close(y, -2.0, 1e-9);
    assert_close(h, -PI, 1e-9);
    assert_close(length, PI, 1e-9);
}

#[test]
fn spiral_geometry_matches_clothoid_reference_points() {
    let spiral = Spiral::new(0.0, 0.05, Some(10.0), None, None).unwrap();
    let (x, y, h, length) = spiral.get_end_data(0.0, 0.0, 0.0);
    assert_close(x, 9.937680, 1e-5);
    assert_close(y, 0.829620, 1e-5);
    assert_close(h, 0.25, 1e-9);
    assert_close(length, 10.0, 1e-9);

    let spiral = Spiral::new(-0.05, 0.05, Some(10.0), None, None).unwrap();
    let (x, y, h, _) = spiral.get_end_data(0.0, 0.0, 0.0);
    assert_close(x, 9.958374, 1e-5);
    assert_close(y, -0.831846, 1e-5);
    assert_close(h, 0.0, 1e-9);

    let spiral = Spiral::new(0.02, 0.05, None, Some(0.3), None).unwrap();
    assert_close(spiral.length(), 2.0 * 0.3 / 0.07, 1e-12);
    assert!(Spiral::new(0.02, -0.02, None, Some(0.3), None).is_err());
}

#[test]
fn geometry_round_trips_start_and_end() {
    let mut geometries: Vec<GeometryType> = vec![
        Line::new(50.0).into(),
        Arc::from_length(0.01, 25.0).unwrap().into(),
        ParamPoly3::new(
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            "arcLength",
            Some(1.0),
        )
        .unwrap()
        .into(),
        Spiral::new(0.01, 0.05, Some(15.0), None, None)
            .unwrap()
            .into(),
    ];
    let start = (10.0, -4.0, 0.7);
    for geometry in &mut geometries {
        let (end_x, end_y, end_h, _) = geometry.get_end_data(start.0, start.1, start.2);
        let (start_x, start_y, reverse_h, _) = geometry.get_start_data(end_x, end_y, end_h + PI);
        assert_close(start_x, start.0, 1e-6);
        assert_close(start_y, start.1, 1e-6);
        assert_close(reverse_h - PI, start.2, 1e-5);
    }
}

#[test]
fn g2_clothoid_solver_reaches_reference_poses() {
    for (start, end) in [
        ((0.0, 0.0, 0.0), (20.0, 20.0, 0.0)),
        ((0.0, 0.0, 0.0), (24.0, 0.0, std::f64::consts::PI)),
        ((-10.0, 0.0, 0.0), (10.0, 10.0, std::f64::consts::FRAC_PI_2)),
    ] {
        let segments =
            solve_g2_clothoids(start.0, start.1, start.2, 1e-9, end.0, end.1, end.2, 1e-9).unwrap();
        let mut planview = PlanView::with_start_point(start.0, start.1, start.2);
        for segment in segments {
            planview
                .add_geometry(
                    Spiral::new(
                        segment.start_curvature,
                        segment.end_curvature,
                        Some(segment.length),
                        None,
                        None,
                    )
                    .unwrap(),
                    None,
                )
                .unwrap();
        }
        planview.adjust_geometries(false);
        let (end_x, end_y, end_heading) = planview.end_pose();
        assert_close(end_x, end.0, 1e-7);
        assert_close(end_y, end.1, 1e-7);
        let raw_heading_difference = (end_heading - end.2).abs() % (2.0 * PI);
        let heading_difference = raw_heading_difference.min(2.0 * PI - raw_heading_difference);
        assert!(
            heading_difference < 1e-7,
            "{start:?} -> {end:?}: heading difference {heading_difference}, actual {end_heading}"
        );
    }
}

#[test]
fn plan_view_stitches_and_inverts_geometries() {
    let mut planview = PlanView::new();
    planview.add_geometry(Line::new(100.0), None).unwrap();
    planview.add_geometry(Line::new(100.0), None).unwrap();
    planview.adjust_geometries(false);
    assert_eq!(
        planview.get_end_point(),
        (Some(200.0), Some(0.0), Some(0.0))
    );
    assert_close(planview.get_total_length(), 200.0, 1e-12);

    let mut from_end = PlanView::with_start_point(0.0, 0.0, PI);
    from_end.add_geometry(Line::new(50.0), None).unwrap();
    from_end.adjust_geometries(true);
    let (x, y, h) = from_end.get_start_point();
    assert_close(x.unwrap(), -50.0, 1e-9);
    assert_close(y.unwrap(), 0.0, 1e-9);
    assert_close(h.unwrap(), 0.0, 1e-9);
    assert_eq!(from_end.get_end_point(), (Some(0.0), Some(0.0), Some(0.0)));
}

#[test]
fn geometry_wrapper_and_plan_view_serialize() {
    let geometry = Geometry::new(0.0, 1.0, 2.0, 0.0, GeometryType::Line(Line::new(10.0)));
    let xml = geometry.to_element().to_xml().unwrap();
    assert_eq!(
        xml,
        "<geometry s=\"0.0\" x=\"1.0\" y=\"2.0\" hdg=\"0.0\" length=\"10.0\"><line/></geometry>"
    );

    let mut planview = PlanView::new();
    planview
        .add_geometry(
            ParamPoly3::new(0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, "normalized", None).unwrap(),
            None,
        )
        .unwrap();
    planview.adjust_geometries(false);
    assert!(
        planview
            .to_element()
            .to_xml()
            .unwrap()
            .contains("<paramPoly3 aU=\"0.0\"")
    );
}

#[test]
fn arc_geometry_uses_expected_quarter_circle() {
    let arc = Arc::from_angle(1.0, FRAC_PI_2).unwrap();
    let (x, y, h, length) = arc.get_end_data(0.0, 0.0, 0.0);
    assert_close(x, 1.0, 1e-9);
    assert_close(y, 1.0, 1e-9);
    assert_close(h, FRAC_PI_2, 1e-9);
    assert_close(length, FRAC_PI_2, 1e-9);
}

#[test]
fn poly3_profiles_evaluate_and_enforce_shape_attributes() {
    let profile = Poly3Profile::elevation(0.0, 0.0, 1.0, 1.0, 0.0);
    assert_close(profile.eval_at_s(3.0).unwrap(), 12.0, 1e-12);
    assert_close(profile.eval_derivative_at_s(3.0).unwrap(), 7.0, 1e-12);

    let superelevation = Poly3Profile::superelevation(0.0, PI / 4.0, 0.0, 0.0, 0.0);
    assert_close(superelevation.eval_t_at_s(3.0, 1.0).unwrap(), 1.0, 1e-12);
    assert_close(superelevation.eval_t_at_s(3.0, -1.0).unwrap(), -1.0, 1e-12);
    assert!(profile.to_element(Some("shape")).is_err());
    let shape = Poly3Profile::shape(0.0, 2.0, 1.0, 0.0, 0.0, 0.0);
    assert!(shape.to_element(Some("shape")).is_ok());
    assert!(shape.to_element(Some("elevation")).is_err());
}

#[test]
fn elevation_and_lateral_profiles_select_active_segment() {
    let mut elevation = ElevationProfile::new();
    elevation.add_elevation(Poly3Profile::elevation(0.0, 0.0, 0.0, 0.0, 0.0));
    elevation.add_elevation(Poly3Profile::elevation(10.0, 0.0, 1.0, 0.0, 0.0));
    elevation.add_elevation(Poly3Profile::elevation(20.0, 10.0, 2.0, 0.0, 0.0));
    assert_close(elevation.eval_at_s(3.0).unwrap(), 0.0, 1e-12);
    assert_close(elevation.eval_at_s(11.0).unwrap(), 1.0, 1e-12);
    assert_close(elevation.eval_at_s(21.0).unwrap(), 12.0, 1e-12);
    assert_close(elevation.eval_derivative_at_s(21.0).unwrap(), 2.0, 1e-12);

    let mut lateral = LateralProfile::new();
    lateral
        .add_superelevation(Poly3Profile::superelevation(0.0, 0.1, 0.0, 0.0, 0.0))
        .unwrap();
    assert_close(lateral.eval_superelevation_at_s(5.0).unwrap(), 0.1, 1e-12);
}

#[test]
fn cross_section_surface_validates_layout_and_order() {
    let coefficients = CrossSectionCoefficients::new(1.0, 2.0, 3.0, 4.0, 0.0).unwrap();
    let mut profile = CrossSectionStripProfile::new(CrossSectionProfileType::Linear);
    profile.add_coefficients(coefficients.clone());
    let mut width = CrossSectionStripWidth::new();
    width.add_coefficients(coefficients.clone());
    let flat_strip = CrossSectionStrip::new(None, None, -1, None).unwrap();
    let inner_strip = CrossSectionStrip::new(Some(width), Some(profile), 1, None).unwrap();
    let mut strips = CrossSectionSurfaceStrips::new();
    strips.add_strip(flat_strip);
    let mut surface = CrossSectionSurface::new(strips.clone());
    let mut t_offset = CrossSectionTOffset::new();
    t_offset.add_coefficients(coefficients.clone());
    surface = surface.with_t_offset(t_offset);
    let xml = surface.to_element().unwrap().to_xml().unwrap();
    assert!(xml.contains("<tOffset><coefficients a=\"1.0\""));
    assert!(xml.contains("<strip id=\"-1\"/>"));

    let mut invalid = CrossSectionSurfaceStrips::new();
    invalid.add_strip(inner_strip);
    assert!(invalid.to_element().is_err());

    let mut duplicate = CrossSectionStrip::new(None, None, -1, None).unwrap();
    duplicate
        .add_profile(CrossSectionStripProfile::new(
            CrossSectionProfileType::Linear,
        ))
        .unwrap();
    assert!(
        duplicate
            .add_profile(CrossSectionStripProfile::new(
                CrossSectionProfileType::Linear
            ))
            .is_err()
    );

    let outer = CrossSectionStrip::new(None, None, 2, Some(StripMode::Relative)).unwrap();
    assert_eq!(outer.mode(), Some(StripMode::Relative));
}

#[test]
fn cross_section_coefficient_positions_must_start_at_zero() {
    let mut width = CrossSectionStripWidth::new();
    assert!(width.to_element().is_err());
    width.add_coefficients(CrossSectionCoefficients::new(1.0, 0.0, 0.0, 0.0, 10.0).unwrap());
    assert!(width.to_element().is_err());
    width.add_coefficients(CrossSectionCoefficients::new(2.0, 0.0, 0.0, 0.0, 0.0).unwrap());
    let xml = width.to_element().unwrap().to_xml().unwrap();
    assert_eq!(
        xml,
        "<width><coefficients a=\"2.0\" b=\"0.0\" c=\"0.0\" d=\"0.0\" s=\"0.0\"/>\
         <coefficients a=\"1.0\" b=\"0.0\" c=\"0.0\" d=\"0.0\" s=\"10.0\"/></width>"
    );
}

#[test]
fn lane_width_and_link_helpers_match_reference_behavior() {
    let mut lane = Lane::with_width(LaneType::Driving, 3.0, 2.0, 0.0, 0.0, 0.0);
    lane.set_lane_id(1);
    assert_close(lane.get_width(5.0), 13.0, 1e-12);
    lane.add_lane_width(2.0, 0.5, 0.0, 0.0, 10.0);
    assert_close(lane.get_width(12.0), 3.0, 1e-12);
    lane.add_link("successor", 2, Some(LaneLayer::Permanent));
    assert_eq!(lane.get_linked_lane_id("successor"), Some(2));

    let mut center = Lane::new(LaneType::Driving);
    center.set_lane_id(0);
    assert_eq!(center.lane_type(), LaneType::None);
    let xml = center.to_element().unwrap().to_xml().unwrap();
    assert_eq!(xml, "<lane id=\"0\" type=\"none\" level=\"false\"/>");
    assert!(!xml.contains("<link"));
    assert!(!xml.contains("<width"));
}

#[test]
fn road_mark_auto_creates_type_line_and_explicit_lines() {
    let mut roadmark = RoadMark::with_options(
        RoadMarkType::Solid,
        Some(0.2),
        None,
        None,
        None,
        0.0,
        Some(MarkRule::NoPassing),
        RoadMarkColor::Standard,
        RoadMarkWeight::Standard,
        None,
        None,
    );
    roadmark.add_explicit_road_line(ExplicitRoadLine::new(
        1.0,
        2.0,
        3.0,
        4.0,
        Some(MarkRule::NoPassing),
    ));
    let xml = roadmark.to_element().to_xml().unwrap();
    assert!(xml.contains("sOffset=\"0.0\" type=\"solid\" weight=\"standard\" color=\"standard\""));
    assert!(xml.contains("<type name=\"solid\" width=\"0.2\"><line"));
    assert!(xml.contains("<explicit><line"));
    assert!(xml.contains("length=\"3.0\" space=\"0.0\""));

    let simple = RoadMark::new(RoadMarkType::Solid);
    assert_eq!(
        simple.attributes(),
        vec![
            ("sOffset".to_owned(), "0.0".to_owned()),
            ("type".to_owned(), "solid".to_owned()),
            ("weight".to_owned(), "standard".to_owned()),
            ("color".to_owned(), "standard".to_owned()),
        ]
    );
}

#[test]
fn road_line_adjusts_remainder_and_soffset() {
    let mut line = RoadLine::new(
        1.0,
        3.0,
        3.0,
        0.0,
        0.0,
        Some(MarkRule::NoPassing),
        Some(RoadMarkColor::Standard),
    );
    line.adjust_remainder(10.0, None, None).unwrap();
    assert_close(line.remainder(), 1.0, 1e-12);
    line.adjust_remainder(10.0, Some(1.0), None).unwrap();
    assert_close(line.remainder(), 0.0, 1e-12);
    assert!(line.adjust_remainder(10.0, Some(0.0), Some(0.0)).is_err());

    line.adjust_soffset(10.0, Some(0.0), None).unwrap();
    assert_close(line.soffset(), 1.0, 1e-12);
    line.adjust_soffset(10.0, Some(1.0), None).unwrap();
    assert_close(line.soffset(), 0.0, 1e-12);
    assert!(line.adjust_soffset(10.0, Some(0.0), Some(0.0)).is_err());
}

#[test]
fn lane_access_and_material_records_sort_by_soffset() {
    let mut access = LaneAccess::new(
        12.0,
        Some(AccessRestrictionType::PassengerCar),
        Some(LaneAccessRule::Allow),
    );
    access.add_restriction(LaneAccessRestriction::new(Some(
        AccessRestrictionType::Truck,
    )));
    let xml = access.to_element().to_xml().unwrap();
    assert!(
        xml.starts_with("<access sOffset=\"12.0\" restriction=\"passengerCar\" rule=\"allow\">")
    );
    assert!(xml.contains("<restriction type=\"truck\"/>"));

    let mut lane = Lane::with_width(LaneType::Driving, 3.0, 0.0, 0.0, 0.0, 0.0);
    lane.set_lane_id(1);
    lane.add_lane_material(1.2, None, 2.0, None);
    lane.add_lane_material(1.0, None, 0.5, None);
    lane.add_access(LaneAccess::new(2.0, None, Some(LaneAccessRule::Deny)));
    lane.add_access(access);
    let xml = lane.to_element().unwrap().to_xml().unwrap();
    let material_first = xml.find("friction=\"1.0\"").unwrap();
    let material_second = xml.find("friction=\"1.2\"").unwrap();
    assert!(material_first < material_second);
    let access_two = xml.find("sOffset=\"2.0\"").unwrap();
    let access_twelve = xml.find("sOffset=\"12.0\"").unwrap();
    assert!(access_two < access_twelve);
}

#[test]
fn lane_sections_and_lanes_insert_offsets_before_sections() {
    let mut lanes = Lanes::new(Some(LaneLayer::Temporary));
    lanes.add_lanesection(LaneSection::new(0.0, Lane::new(LaneType::Driving)).unwrap());
    lanes.add_laneoffset(LaneOffset::new(0.0, 1.0, 2.0, 3.0, 4.0));
    assert_close(
        lanes.eval_laneoffset_at_s(2.0),
        1.0 + 4.0 + 12.0 + 32.0,
        1e-12,
    );
    let xml = lanes.to_element().unwrap().to_xml().unwrap();
    assert!(xml.starts_with("<lanes layer=\"temporary\">"));
    assert!(xml.find("<laneOffset").unwrap() < xml.find("<laneSection").unwrap());
}

#[test]
fn section_orders_lanes_left_center_right() {
    let mut section = LaneSection::new(0.0, Lane::new(LaneType::None)).unwrap();
    section.add_left_lane(Lane::new(LaneType::Driving));
    section.add_left_lane(Lane::new(LaneType::Biking));
    section.add_right_lane(Lane::new(LaneType::Driving));
    let xml = section.to_element().unwrap().to_xml().unwrap();
    assert!(xml.find("<left>").unwrap() < xml.find("<center>").unwrap());
    assert!(xml.find("<center>").unwrap() < xml.find("<right>").unwrap());
    assert!(xml.find("id=\"2\"").unwrap() < xml.find("id=\"1\"").unwrap());
    assert_eq!(section.left_lanes()[0].lane_id(), Some(1));
    assert_eq!(section.left_lanes()[1].lane_id(), Some(2));
    assert_eq!(section.right_lanes()[0].lane_id(), Some(-1));
}

#[test]
fn lane_definitions_expand_splits_and_merges() {
    let definition = LaneDef::new(10.0, 20.0, 1, 2, Some(1), Vec::new(), Vec::new());
    let lanes = create_lanes_merge_split(
        LaneSide::Constant(0),
        LaneSide::Definitions(vec![definition]),
        30.0,
        Some(std_roadmark_solid_solid()),
        3.0,
        Some(3.0),
    )
    .unwrap();
    let sections = lanes.lane_sections();
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0].s(), 0.0);
    assert_eq!(sections[1].s(), 10.0);
    assert_eq!(sections[2].s(), 20.0);
    assert_eq!(sections[0].left_lanes().len(), 1);
    assert_eq!(sections[1].left_lanes().len(), 2);
    assert_eq!(sections[2].left_lanes().len(), 2);
    assert_eq!(
        sections[0].left_lanes()[0].roadmarks()[0].attributes()[1].1,
        "solid"
    );
    assert_eq!(
        sections[1].left_lanes()[0].roadmarks()[0].attributes()[1].1,
        "broken"
    );
    assert_close(sections[1].left_lanes()[0].get_width(0.0), 0.0, 1e-12);
    assert_close(sections[1].left_lanes()[0].get_width(10.0), 3.0, 1e-9);
    assert_close(sections[2].left_lanes()[0].get_width(0.0), 3.0, 1e-12);
}

#[test]
fn lane_definitions_interpolate_width_differences_by_segment() {
    let right = LaneDef::new(10.0, 20.0, 2, 2, None, vec![4.0, 5.0], vec![3.0, 4.0]);
    let left = LaneDef::new(10.0, 20.0, 2, 2, None, vec![3.0, 4.0], vec![4.0, 5.0]);
    let lanes = create_lanes_merge_split(
        LaneSide::Definitions(vec![right]),
        LaneSide::Definitions(vec![left]),
        30.0,
        Some(std_roadmark_solid()),
        3.0,
        Some(3.0),
    )
    .unwrap();
    let sections = lanes.lane_sections();
    assert_eq!(sections.len(), 3);
    assert_close(sections[0].right_lanes()[0].get_width(0.0), 4.0, 1e-12);
    assert_close(sections[0].right_lanes()[1].get_width(0.0), 5.0, 1e-12);
    assert_close(sections[0].left_lanes()[0].get_width(0.0), 3.0, 1e-12);
    assert_close(sections[0].left_lanes()[1].get_width(0.0), 4.0, 1e-12);
    assert_close(sections[1].right_lanes()[0].get_width(0.0), 4.0, 1e-12);
    assert!(sections[1].right_lanes()[0].widths()[0].get_width(5.0) != 4.0);
    assert_close(sections[2].right_lanes()[0].get_width(0.0), 3.0, 1e-12);
    assert_close(sections[2].left_lanes()[0].get_width(0.0), 4.0, 1e-12);
}

#[test]
fn standard_markings_and_road_factory_produce_expected_structure() {
    let solid = std_roadmark_solid();
    assert_eq!(solid.attributes()[0].1, "0.0");
    assert_eq!(solid.attributes()[1].1, "solid");
    let broken = std_roadmark_broken();
    assert_eq!(broken.attributes()[1].1, "broken");
    assert!(broken.to_element().to_xml().unwrap().contains("<line "));

    let road = create_road(
        Line::new(30.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        Some(std_roadmark_solid()),
        3.0,
        None,
    )
    .unwrap();
    assert_eq!(road.id(), 1);
    assert_eq!(road.lanes().lane_sections().len(), 1);
    assert_eq!(road.lanes().lane_sections()[0].left_lanes().len(), 1);
    assert_eq!(road.lanes().lane_sections()[0].right_lanes().len(), 1);
    assert_close(road.planview().get_total_length(), 30.0, 1e-12);

    let straight = create_straight_road(2, 10.0, -1, 1, 3.0);
    assert_eq!(straight.id(), 2);
    assert_eq!(straight.lanes().lane_sections()[0].left_lanes().len(), 1);
}

#[test]
fn open_drive_places_linked_roads_and_links_lanes() {
    let mut first = create_road(
        Line::new(10.0),
        0,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    first
        .add_successor(ElementType::Road, 1, Some(ContactPoint::Start), 0)
        .unwrap();
    second
        .add_predecessor(ElementType::Road, 0, Some(ContactPoint::End), 0)
        .unwrap();
    first.planview_mut().set_start_point(0.0, 0.0, 0.0);

    let mut open_drive = OpenDrive::new("test", "1", "9", None::<String>);
    open_drive.add_road(first).unwrap();
    open_drive.add_road(second).unwrap();
    open_drive.adjust_roads_and_lanes().unwrap();

    let first = open_drive.road(0).unwrap();
    let second = open_drive.road(1).unwrap();
    assert_eq!(
        first.planview().get_end_point(),
        (Some(10.0), Some(0.0), Some(0.0))
    );
    assert_eq!(
        second.planview().get_start_point(),
        (Some(10.0), Some(0.0), Some(0.0))
    );
    assert_eq!(
        first.lanes().lane_sections()[0].left_lanes()[0].get_linked_lane_id("successor"),
        Some(1)
    );
    assert_eq!(
        first.lanes().lane_sections()[0].right_lanes()[0].get_linked_lane_id("successor"),
        Some(-1)
    );
    let xml = open_drive.to_xml().unwrap();
    assert!(xml.starts_with("<OpenDRIVE>"));
    assert!(xml.contains("<header name=\"test\""));
    assert!(xml.contains("<road rule=\"RHT\" id=\"0\""));
}

#[test]
fn open_drive_handles_pre_pre_chain() {
    let mut pre = create_road(
        Line::new(10.0),
        0,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut main = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut suc = create_road(
        Line::new(10.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    pre.add_predecessor(ElementType::Road, 1, Some(ContactPoint::Start), 0)
        .unwrap();
    main.add_predecessor(ElementType::Road, 0, Some(ContactPoint::Start), 0)
        .unwrap();
    main.add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    suc.add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    pre.planview_mut()
        .set_start_point(0.0, 0.0, -std::f64::consts::PI);

    let mut network = OpenDrive::new("chain", "1", "9", None::<String>);
    network.add_road(pre).unwrap();
    network.add_road(main).unwrap();
    network.add_road(suc).unwrap();
    network.adjust_startpoints().unwrap();
    let pre = network.road(0).unwrap();
    let main = network.road(1).unwrap();
    let suc = network.road(2).unwrap();
    assert_close(main.planview().start_pose().0, 0.0, 1e-9);
    assert_close(main.planview().end_pose().0, 10.0, 1e-9);
    assert_close(suc.planview().start_pose().0, 10.0, 1e-9);
    assert_close(pre.planview().start_pose().0, 0.0, 1e-9);
}

#[test]
fn common_junction_creator_adds_connecting_road_and_junction() {
    let mut incoming = create_road(
        Line::new(20.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut outgoing = create_road(
        Line::new(20.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    incoming.planview_mut().set_start_point(0.0, 0.0, 0.0);
    outgoing
        .planview_mut()
        .set_start_point(20.0, 20.0, -std::f64::consts::FRAC_PI_2);
    let mut creator = CommonJunctionCreator::new(100, "junction", 10);
    creator
        .add_incoming_road_cartesian_geometry(
            &mut incoming,
            0.0,
            0.0,
            0.0,
            Some(RoadConnection::Successor),
        )
        .unwrap();
    creator
        .add_incoming_road_cartesian_geometry(
            &mut outgoing,
            20.0,
            20.0,
            -std::f64::consts::FRAC_PI_2,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator.add_connection(1, 2, None, None).unwrap();
    assert_eq!(creator.get_connecting_roads().len(), 1);
    assert_eq!(creator.junction().connections().len(), 2);

    let mut network = OpenDrive::new("common", "1", "9", None::<String>);
    network.add_road(incoming).unwrap();
    network.add_road(outgoing).unwrap();
    network.add_junction_creator(&mut creator).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    assert_eq!(network.junctions().len(), 1);
    assert_eq!(network.roads().len(), 3);
    let connecting = network
        .roads()
        .iter()
        .find(|road| road.road_type() == 100)
        .unwrap();
    assert!(
        connecting
            .lanes()
            .lane_sections()
            .iter()
            .flat_map(|section| section.left_lanes().iter().chain(section.right_lanes()))
            .any(|lane| !lane.links().links().is_empty())
    );
}

#[test]
fn common_junction_minimum_lanes_follow_connection_orientation() {
    let cases = [
        (
            RoadConnection::Predecessor,
            RoadConnection::Successor,
            vec![1, 2, -1, -2],
            vec![1, 2, -1, -2],
        ),
        (
            RoadConnection::Successor,
            RoadConnection::Predecessor,
            vec![1, 2, -1, -2],
            vec![1, 2, -1, -2],
        ),
        (
            RoadConnection::Successor,
            RoadConnection::Successor,
            vec![1, 2, -1, -2],
            vec![-1, -2, 1, 2],
        ),
        (
            RoadConnection::Predecessor,
            RoadConnection::Predecessor,
            vec![1, 2, -1, -2],
            vec![-1, -2, 1, 2],
        ),
    ];
    for (first_connection, second_connection, expected_first, expected_second) in cases {
        let mut first = create_road(
            Line::new(100.0),
            1,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut second = create_road(
            Line::new(100.0),
            2,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut creator = CommonJunctionCreator::new(100, "minimum lanes", 100);
        creator
            .add_incoming_road_cartesian_geometry(
                &mut first,
                -20.0,
                0.0,
                0.0,
                Some(first_connection),
            )
            .unwrap();
        creator
            .add_incoming_road_cartesian_geometry(
                &mut second,
                20.0,
                0.0,
                PI,
                Some(second_connection),
            )
            .unwrap();
        assert_eq!(
            creator.minimum_lanes_for_roads(1, 2).unwrap(),
            (expected_first.clone(), expected_second.clone())
        );
        assert_eq!(
            creator.minimum_lanes_for_roads(2, 1).unwrap(),
            (expected_first, expected_second)
        );
    }
}

#[test]
fn common_junction_automatic_connections_preserve_lane_counts_and_g2_geometry() {
    for (second_left, second_right, expected_left, expected_right) in [(2, 2, 2, 2), (2, 1, 2, 1)] {
        let mut first = create_road(
            Line::new(100.0),
            1,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut second = create_road(
            Line::new(100.0),
            2,
            LaneSide::Constant(second_left),
            LaneSide::Constant(second_right),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut creator = CommonJunctionCreator::new(100, "automatic", 100);
        creator
            .add_incoming_road_cartesian_geometry(
                &mut first,
                0.0,
                0.0,
                0.0,
                Some(RoadConnection::Successor),
            )
            .unwrap();
        creator
            .add_incoming_road_cartesian_geometry(
                &mut second,
                20.0,
                0.0,
                PI,
                Some(RoadConnection::Predecessor),
            )
            .unwrap();
        creator.add_connection(1, 2, None, None).unwrap();
        let connecting = &creator.get_connecting_roads()[0];
        assert_close(connecting.planview().get_total_length(), 20.0, 1e-8);
        let section = &connecting.lanes().lane_sections()[0];
        assert_eq!(section.left_lanes().len(), expected_left);
        assert_eq!(section.right_lanes().len(), expected_right);
        assert_eq!(
            connecting.planview().raw_geometries().len(),
            3,
            "automatic connections must use a three-clothoid G2 fit"
        );
        assert_eq!(creator.junction().connections().len(), 2);
    }
}

#[test]
fn common_junction_lane_input_creates_one_connecting_road_per_lane_pair() {
    let mut first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(100.0),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut creator = CommonJunctionCreator::new(100, "lane input", 100);
    creator
        .add_incoming_road_circular_geometry(&mut first, 10.0, 0.0, Some(RoadConnection::Successor))
        .unwrap();
    creator
        .add_incoming_road_circular_geometry(
            &mut second,
            10.0,
            PI,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator
        .add_connection(
            1,
            2,
            Some(LaneSelection::Ids(vec![-2])),
            Some(LaneSelection::Ids(vec![-1])),
        )
        .unwrap();
    assert_eq!(creator.get_connecting_roads().len(), 1);
    let connecting = &creator.get_connecting_roads()[0];
    assert_close(
        connecting.planview().get_total_length(),
        20.369_876_884_169_454,
        1e-8,
    );
    let section = &connecting.lanes().lane_sections()[0];
    assert_eq!(section.left_lanes().len(), 0);
    assert_eq!(section.right_lanes().len(), 1);
    assert_eq!(connecting.lane_offset_predecessor(1), Some(-1));
    assert_eq!(connecting.lane_offset_successor(2), Some(0));
    assert_eq!(creator.junction().connections().len(), 1);
    assert_eq!(
        creator.junction().connections()[0].contact_point(),
        ContactPoint::Start
    );
    let mut network = OpenDrive::new("lane offsets", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(second).unwrap();
    network.add_junction_creator(&mut creator).unwrap();
    assert_eq!(network.road(1).unwrap().lane_offset_successor(100), Some(1));
    assert_eq!(
        network.road(2).unwrap().lane_offset_predecessor(100),
        Some(0)
    );

    let mut first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(100.0),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut creator = CommonJunctionCreator::new(100, "invalid direction", 100);
    creator
        .add_incoming_road_cartesian_geometry(
            &mut first,
            0.0,
            0.0,
            0.0,
            Some(RoadConnection::Successor),
        )
        .unwrap();
    creator
        .add_incoming_road_cartesian_geometry(
            &mut second,
            20.0,
            0.0,
            PI,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    let error = creator
        .add_connection(
            1,
            2,
            Some(LaneSelection::Ids(vec![-1])),
            Some(LaneSelection::Ids(vec![1])),
        )
        .unwrap_err();
    assert_eq!(
        error.detail(),
        Some(&ErrorDetail::NamedException {
            class_name: "MixingDrivingDirection".to_owned()
        })
    );
}

#[test]
fn common_junction_circular_connection_uses_three_reference_clothoids() {
    let mut first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(100.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut creator = CommonJunctionCreator::new(100, "circular", 100);
    creator
        .add_incoming_road_circular_geometry(
            &mut first,
            20.0,
            0.0,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator
        .add_incoming_road_circular_geometry(
            &mut second,
            20.0,
            FRAC_PI_2,
            Some(RoadConnection::Successor),
        )
        .unwrap();
    creator.add_connection(1, 2, None, None).unwrap();
    let connecting = &creator.get_connecting_roads()[0];
    let expected = [
        (1e-9, -0.069_094_846_446_234_6, 10.471_384_127_159_9),
        (
            -0.069_094_846_446_234_6,
            -0.069_094_846_446_234_7,
            12.262_530_456_304_4,
        ),
        (-0.069_094_846_446_234_7, 1e-9, 10.471_384_127_159_9),
    ];
    let geometries = connecting.planview().raw_geometries();
    assert_eq!(geometries.len(), 3);
    for (geometry, (start, end, length)) in geometries.iter().zip(expected) {
        let GeometryType::Spiral(spiral) = geometry else {
            panic!("expected spiral geometry, got {geometry:?}");
        };
        assert_close(spiral.curvstart(), start, 1e-8);
        assert_close(spiral.curvend(), end, 1e-8);
        assert_close(spiral.length(), length, 1e-6);
    }
}

#[test]
fn common_junction_elevation_applies_before_and_after_creation() {
    let mut first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(100.0),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut creator = CommonJunctionCreator::new(100, "elevation", 100);
    creator.add_constant_elevation(1.0);
    creator
        .add_incoming_road_circular_geometry(
            &mut first,
            10.0,
            0.0,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator
        .add_incoming_road_circular_geometry(
            &mut second,
            10.0,
            PI,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator
        .add_connection(
            1,
            2,
            Some(LaneSelection::Ids(vec![-1])),
            Some(LaneSelection::Ids(vec![1])),
        )
        .unwrap();
    let connecting = &creator.get_connecting_roads()[0];
    assert_eq!(connecting.elevation_profile().elevations().len(), 1);
    assert_close(
        connecting.elevation_profile().elevations()[0].a(),
        1.0,
        1e-12,
    );
    assert_eq!(connecting.lateral_profile().superelevations().len(), 1);

    creator.add_constant_elevation(2.0);
    let connecting = &creator.get_connecting_roads()[0];
    assert_eq!(connecting.elevation_profile().elevations().len(), 2);
    assert_close(
        connecting.elevation_profile().elevations()[1].a(),
        2.0,
        1e-12,
    );
}

#[test]
fn direct_junction_creator_adds_junction_connection() {
    let mut incoming = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(0),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut linked = create_road(
        Line::new(10.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(0),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    incoming
        .add_successor(ElementType::Junction, 100, None, 0)
        .unwrap();
    linked
        .add_predecessor(ElementType::Junction, 100, None, 0)
        .unwrap();
    let mut creator = DirectJunctionCreator::new(100, "direct");
    creator
        .add_connection(&mut incoming, &mut linked, None, None)
        .unwrap();
    assert_eq!(creator.junction().connections().len(), 1);
    assert_eq!(
        creator.junction().connections()[0].links()[0]
            .to_element()
            .to_xml()
            .unwrap(),
        "<laneLink from=\"1\" to=\"1\"/>"
    );
}

#[test]
fn direct_junction_creator_computes_lane_offsets() {
    let mut main = create_road(
        Line::new(20.0),
        1,
        LaneSide::Constant(3),
        LaneSide::Constant(3),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut small = create_road(
        Line::new(20.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    main.add_predecessor(ElementType::Junction, 100, None, 0)
        .unwrap();
    small
        .add_successor(ElementType::Junction, 100, None, 0)
        .unwrap();
    let mut creator = DirectJunctionCreator::new(100, "direct");
    creator
        .add_connection(
            &mut small,
            &mut main,
            Some(LaneSelection::from(1)),
            Some(LaneSelection::from(3)),
        )
        .unwrap();
    assert_eq!(main.pred_direct_junction_offset(2), Some(-2));
    assert_eq!(small.succ_direct_junction_offset(1), Some(2));
}

#[test]
fn direct_junction_offsets_and_automatic_links_match_reference_cases() {
    for (main_successor, small_successor, first_lane, second_lane, main_expected, small_expected) in [
        (false, true, 1, 3, -2, 2),
        (true, false, 1, 3, -2, 2),
        (true, true, 1, -3, 2, 2),
        (false, false, 1, -3, 2, 2),
    ] {
        let mut main = create_road(
            Line::new(200.0),
            1,
            LaneSide::Constant(3),
            LaneSide::Constant(3),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut small = create_road(
            Line::new(200.0),
            2,
            LaneSide::Constant(1),
            LaneSide::Constant(0),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        if main_successor {
            main.add_successor(ElementType::Junction, 400, None, 0)
                .unwrap();
        } else {
            main.add_predecessor(ElementType::Junction, 400, None, 0)
                .unwrap();
        }
        if small_successor {
            small
                .add_successor(ElementType::Junction, 400, None, 0)
                .unwrap();
        } else {
            small
                .add_predecessor(ElementType::Junction, 400, None, 0)
                .unwrap();
        }
        let mut creator = DirectJunctionCreator::new(400, "direct offsets");
        creator
            .add_connection(
                &mut small,
                &mut main,
                Some(LaneSelection::from(first_lane)),
                Some(LaneSelection::from(second_lane)),
            )
            .unwrap();
        let main_offset = if main_successor {
            main.succ_direct_junction_offset(2)
        } else {
            main.pred_direct_junction_offset(2)
        };
        let small_offset = if small_successor {
            small.succ_direct_junction_offset(1)
        } else {
            small.pred_direct_junction_offset(1)
        };
        assert_eq!(main_offset, Some(main_expected));
        assert_eq!(small_offset, Some(small_expected));
        let links = creator.junction().connections()[0].links();
        assert_eq!(links[0].from_lane(), first_lane);
        assert_eq!(links[0].to_lane(), second_lane);
    }

    for (main_successor, small_successor, expected_links) in [
        (false, true, vec![(-1, -1), (1, 1)]),
        (true, false, vec![(-1, -1), (1, 1)]),
        (true, true, vec![(1, -1), (-1, 1)]),
        (false, false, vec![(1, -1), (-1, 1)]),
    ] {
        let mut main = create_road(
            Line::new(200.0),
            1,
            LaneSide::Constant(3),
            LaneSide::Constant(3),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        let mut small = create_road(
            Line::new(200.0),
            2,
            LaneSide::Constant(1),
            LaneSide::Constant(1),
            -1,
            None,
            3.0,
            None,
        )
        .unwrap();
        if main_successor {
            main.add_successor(ElementType::Junction, 400, None, 0)
                .unwrap();
        } else {
            main.add_predecessor(ElementType::Junction, 400, None, 0)
                .unwrap();
        }
        if small_successor {
            small
                .add_successor(ElementType::Junction, 400, None, 0)
                .unwrap();
        } else {
            small
                .add_predecessor(ElementType::Junction, 400, None, 0)
                .unwrap();
        }
        let mut creator = DirectJunctionCreator::new(400, "automatic links");
        creator
            .add_connection(&mut main, &mut small, None, None)
            .unwrap();
        let actual: Vec<_> = creator.junction().connections()[0]
            .links()
            .iter()
            .map(|link| (link.from_lane(), link.to_lane()))
            .collect();
        assert_eq!(actual, expected_links);
    }
}

#[test]
fn create_junction_links_both_ends_with_side_aware_offsets() {
    let first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let second = create_road(
        Line::new(100.0),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut connecting = create_road(
        Line::new(20.0),
        100,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        100,
        Some(std_roadmark_solid()),
        3.0,
        None,
    )
    .unwrap();
    connecting
        .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    connecting
        .add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    let junction = create_junction(&[connecting], 100, &[first, second], "junction links").unwrap();
    assert_eq!(junction.connections().len(), 2);
    let successor = &junction.connections()[0];
    assert_eq!(successor.incoming_road(), 2);
    assert_eq!(successor.connecting_road(), 100);
    assert_eq!(successor.contact_point(), ContactPoint::End);
    let successor_links: Vec<_> = successor
        .links()
        .iter()
        .map(|link| (link.from_lane(), link.to_lane()))
        .collect();
    assert_eq!(successor_links, vec![(-1, -1), (-2, -2), (1, 1), (2, 2)]);
    let predecessor = &junction.connections()[1];
    assert_eq!(predecessor.incoming_road(), 1);
    assert_eq!(predecessor.contact_point(), ContactPoint::Start);
    let predecessor_links: Vec<_> = predecessor
        .links()
        .iter()
        .map(|link| (link.from_lane(), link.to_lane()))
        .collect();
    assert_eq!(predecessor_links, vec![(-1, -1), (-2, -2), (1, 1), (2, 2)]);
}

#[test]
fn crg_temporary_lanes_and_signals_serialize() {
    let mut road = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let crg = Crg::new(
        "surface.crg",
        0.0,
        10.0,
        Direction::Same,
        CrgMode::Global,
        None,
        None,
        None,
        Some(0.0),
        Some(-2.0),
        None,
        None,
        None,
    )
    .unwrap();
    road.add_crg(crg);
    let mut temporary = Lanes::new(Some(LaneLayer::Temporary));
    let mut center = Lane::new(LaneType::None);
    center.set_lane_id(0);
    let mut section = LaneSection::new(2.0, center).unwrap();
    let mut lane = Lane::with_width(LaneType::Driving, 3.0, 0.0, 0.0, 0.0, 0.0);
    lane.add_link("predecessor", -1, Some(LaneLayer::Permanent));
    section.add_right_lane(lane);
    temporary.add_lanesection(section);
    road.add_temporary_lanes(temporary).unwrap();
    let xml = road.to_element().unwrap().to_xml().unwrap();
    assert!(xml.contains("<lanes layer=\"temporary\"><laneSection s=\"2.0\">"));
    assert!(xml.contains("<predecessor id=\"-1\" layer=\"permanent\"/>"));
    assert!(xml.contains("<CRG file=\"surface.crg\""));
    assert!(xml.contains("xOffset=\"0.0\" yOffset=\"-2.0\""));

    let mut signal = Signal::new(
        5.0,
        1.0,
        "DE",
        "274",
        "-1",
        Dynamic::No,
        Some("s1".to_owned()),
    );
    let mut semantics = SignalSemantics::new();
    semantics.add_lane(SignalLaneSemantic::NoOvertakeCars);
    semantics
        .add_restriction(
            SignalRestrictionType::Prohibited,
            false,
            Vec::new(),
            vec![VehicleCategory::Car],
        )
        .unwrap();
    signal.set_semantics(semantics);
    let xml = signal.to_element().unwrap().to_xml().unwrap();
    assert!(xml.contains("country=\"DE\""));
    assert!(xml.contains("<semantics>"));
    assert!(xml.contains("<prohibited><vehicle><type>car</type></vehicle></prohibited>"));
}

#[test]
fn open_drive_writes_valid_xml_document() {
    let mut road = create_straight_road(1, 10.0, -1, 1, 3.0);
    road.add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
    road.add_superelevation(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
    road.add_object(RoadObjectKind::Object(RoadObject::from_type(
        2.0,
        -4.0,
        ObjectType::StreetLamp,
    )));
    let mut network = OpenDrive::new("doc", "1", "9", Some("WGS84"));
    network.add_road(road).unwrap();
    let xml = network.to_document_xml().unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml.contains("<geoReference>WGS84</geoReference>"));
    assert!(xml.contains("<elevationProfile>"));
    assert!(xml.contains("<lateralProfile>"));
    assert!(xml.contains("<objects><object"));
    let pretty = network
        .to_element()
        .unwrap()
        .to_pretty_document_xml("utf-8")
        .unwrap();
    assert!(pretty.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(pretty.contains("\n    <header "));
    assert!(pretty.contains("\n    <road "));
    assert!(pretty.ends_with('\n'));
    assert!(
        network
            .to_element()
            .unwrap()
            .to_pretty_document_xml("latin-1")
            .is_err()
    );
}

fn two_lane_road(id: i32) -> Road {
    create_road(
        Line::new(20.0),
        id,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid()),
        3.0,
        None,
    )
    .unwrap()
}

fn broken_mark(length: f64, space: f64, toffset: f64) -> RoadMark {
    let mut mark = RoadMark::new(RoadMarkType::Broken);
    mark.set_width(Some(0.2));
    mark.add_specific_road_line(RoadLine::new(0.15, length, space, toffset, 0.0, None, None));
    mark
}

fn broken_road(id: i32, length: f64, left: (f64, f64), right: (f64, f64)) -> Road {
    let mut road = create_road(
        Line::new(length),
        id,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_broken_broken()),
        3.0,
        None,
    )
    .unwrap();
    apply_broken_patterns(&mut road, left, right);
    road
}

fn apply_broken_patterns(road: &mut Road, left: (f64, f64), right: (f64, f64)) {
    for section in road.lanes_mut().lane_sections_mut() {
        for lane in section.left_lanes_mut() {
            *lane.roadmarks_mut() = vec![broken_mark(left.0, left.1, 0.0)];
        }
        for lane in section.right_lanes_mut() {
            *lane.roadmarks_mut() = vec![broken_mark(right.0, right.1, 0.0)];
        }
    }
}

fn roadmark_offset(network: &OpenDrive, road_id: i32) -> f64 {
    network.road(road_id).unwrap().lanes().lane_sections()[0].left_lanes()[0].roadmarks()[0].lines()
        [0]
    .soffset()
}

#[test]
fn lane_contact_helpers_use_python_end_index_convention() {
    let road = two_lane_road(1);
    assert_eq!(
        get_lane_sec_and_s_for_lane_calc(&road, ContactPoint::Start),
        (0, 0.0)
    );
    assert_eq!(
        get_lane_sec_and_s_for_lane_calc(&road, ContactPoint::End),
        (-1, 20.0)
    );
}

#[test]
fn roadmark_adjustment_continues_across_road_links() {
    let cases = [
        (
            ElementType::Road,
            2,
            Some(ContactPoint::Start),
            ElementType::Road,
            1,
            Some(ContactPoint::End),
            4.0,
        ),
        (
            ElementType::Road,
            2,
            Some(ContactPoint::End),
            ElementType::Road,
            1,
            Some(ContactPoint::Start),
            8.0,
        ),
        (
            ElementType::Road,
            2,
            Some(ContactPoint::Start),
            ElementType::Road,
            1,
            Some(ContactPoint::Start),
            9.0,
        ),
        (
            ElementType::Road,
            2,
            Some(ContactPoint::End),
            ElementType::Road,
            1,
            Some(ContactPoint::End),
            1.0,
        ),
    ];
    for (first_type, second_id, first_cp, second_type, first_id, second_cp, expected) in cases {
        let mut first = two_lane_road(1);
        let mut second = two_lane_road(2);
        if first_cp == Some(ContactPoint::Start) && second_cp == Some(ContactPoint::End) {
            first
                .add_successor(first_type, second_id, first_cp, 0)
                .unwrap();
            second
                .add_predecessor(second_type, first_id, second_cp, 0)
                .unwrap();
        } else if first_cp == Some(ContactPoint::End) && second_cp == Some(ContactPoint::Start) {
            first
                .add_predecessor(first_type, second_id, first_cp, 0)
                .unwrap();
            second
                .add_successor(second_type, first_id, second_cp, 0)
                .unwrap();
        } else if first_cp == Some(ContactPoint::Start) && second_cp == Some(ContactPoint::Start) {
            first
                .add_predecessor(first_type, second_id, first_cp, 0)
                .unwrap();
            second
                .add_predecessor(second_type, first_id, second_cp, 0)
                .unwrap();
        } else {
            first
                .add_successor(first_type, second_id, first_cp, 0)
                .unwrap();
            second
                .add_successor(second_type, first_id, second_cp, 0)
                .unwrap();
        }
        let mut network = OpenDrive::new("roadmarks", "1", "9", None::<String>);
        network.add_road(first).unwrap();
        network.add_road(second).unwrap();
        network.adjust_roads_and_lanes().unwrap();
        network.adjust_roadmarks().unwrap();
        assert_close(roadmark_offset(&network, 2), expected, 1e-9);
    }
}

#[test]
fn roadmark_adjustment_continues_through_direct_junctions() {
    for (first_successor, second_successor, expected) in [
        (true, false, 4.0),
        (false, true, 8.0),
        (false, false, 9.0),
        (true, true, 1.0),
    ] {
        let mut first = two_lane_road(1);
        let mut second = two_lane_road(2);
        if first_successor {
            first
                .add_successor(ElementType::Junction, 100, None, 0)
                .unwrap();
        } else {
            first
                .add_predecessor(ElementType::Junction, 100, None, 0)
                .unwrap();
        }
        if second_successor {
            second
                .add_successor(ElementType::Junction, 100, None, 0)
                .unwrap();
        } else {
            second
                .add_predecessor(ElementType::Junction, 100, None, 0)
                .unwrap();
        }
        let mut creator = DirectJunctionCreator::new(100, "direct");
        creator
            .add_connection(&mut first, &mut second, None, None)
            .unwrap();
        let mut network = OpenDrive::new("direct roadmarks", "1", "9", None::<String>);
        network.add_road(first).unwrap();
        network.add_road(second).unwrap();
        network.add_junction_creator(&mut creator).unwrap();
        network.adjust_roads_and_lanes().unwrap();
        network.adjust_roadmarks().unwrap();
        assert_close(roadmark_offset(&network, 2), expected, 1e-9);
    }
}

#[test]
fn roadmark_adjustment_continues_through_common_junctions() {
    let mut first = create_road(
        Line::new(20.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid_solid()),
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(20.0),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid_solid()),
        3.0,
        None,
    )
    .unwrap();
    let mut creator = CommonJunctionCreator::new(100, "common", 10);
    creator
        .add_incoming_road_cartesian_geometry(
            &mut first,
            0.0,
            0.0,
            0.0,
            Some(RoadConnection::Predecessor),
        )
        .unwrap();
    creator
        .add_incoming_road_cartesian_geometry(
            &mut second,
            24.0,
            0.0,
            std::f64::consts::PI,
            Some(RoadConnection::Successor),
        )
        .unwrap();
    creator.add_connection(1, 2, None, None).unwrap();
    let mut network = OpenDrive::new("common roadmarks", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(second).unwrap();
    network.add_junction_creator(&mut creator).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_roadmarks().unwrap();
    assert_close(roadmark_offset(&network, 2), 8.0, 1e-9);
}

#[test]
fn roadmark_contact_points_flip_patterns_and_continue_asymmetric_lines() {
    for (first_end, second_end, left_offset, right_offset) in [
        (true, false, 4.0, 4.0),
        (false, true, 5.0, 5.0),
        (false, false, 4.0, 9.0),
        (true, true, 5.0, 10.0),
    ] {
        let mut first = broken_road(1, 20.0, (3.0, 9.0), (2.0, 4.0));
        let mut second = if first_end == second_end {
            broken_road(2, 17.0, (2.0, 4.0), (3.0, 9.0))
        } else {
            broken_road(2, 17.0, (3.0, 9.0), (2.0, 4.0))
        };
        let first_contact = if first_end {
            ContactPoint::End
        } else {
            ContactPoint::Start
        };
        let second_contact = if second_end {
            ContactPoint::End
        } else {
            ContactPoint::Start
        };
        if first_end {
            first
                .add_successor(ElementType::Road, 2, Some(second_contact), 0)
                .unwrap();
        } else {
            first
                .add_predecessor(ElementType::Road, 2, Some(second_contact), 0)
                .unwrap();
        }
        if second_end {
            second
                .add_successor(ElementType::Road, 1, Some(first_contact), 0)
                .unwrap();
        } else {
            second
                .add_predecessor(ElementType::Road, 1, Some(first_contact), 0)
                .unwrap();
        }
        let mut network = OpenDrive::new("contact points", "1", "9", None::<String>);
        network.add_road(first).unwrap();
        network.add_road(second).unwrap();
        network.adjust_roads_and_lanes().unwrap();
        network.adjust_roadmarks().unwrap();
        assert!(network.warnings().is_empty());
        assert!(network.roads()[0].is_adjusted("roadmarks").unwrap());
        assert!(network.roads()[1].is_adjusted("roadmarks").unwrap());
        let second = network.road(2).unwrap();
        let section = &second.lanes().lane_sections()[0];
        assert_close(
            section.left_lanes()[0].roadmarks()[0].lines()[0].soffset(),
            left_offset,
            1e-9,
        );
        assert_close(
            section.right_lanes()[0].roadmarks()[0].lines()[0].soffset(),
            right_offset,
            1e-9,
        );
    }
}

#[test]
fn roadmark_loop_warns_only_when_phases_do_not_close() {
    for (circumference, expect_warning) in [(100.0, true), (96.0, false)] {
        let radius = circumference / (2.0 * PI);
        let mut first = create_road(
            Arc::from_angle(1.0 / radius, PI).unwrap(),
            1,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            Some(std_roadmark_broken_broken()),
            3.0,
            None,
        )
        .unwrap();
        apply_broken_patterns(&mut first, (3.0, 9.0), (2.0, 4.0));
        let mut second = create_road(
            Arc::from_angle(1.0 / radius, PI).unwrap(),
            2,
            LaneSide::Constant(2),
            LaneSide::Constant(2),
            -1,
            Some(std_roadmark_broken_broken()),
            3.0,
            None,
        )
        .unwrap();
        apply_broken_patterns(&mut second, (3.0, 9.0), (2.0, 4.0));
        first
            .add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
            .unwrap();
        second
            .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
            .unwrap();
        second
            .add_successor(ElementType::Road, 1, Some(ContactPoint::Start), 0)
            .unwrap();
        first
            .add_predecessor(ElementType::Road, 2, Some(ContactPoint::End), 0)
            .unwrap();
        let mut network = OpenDrive::new("ring", "1", "9", None::<String>);
        network.add_road(first).unwrap();
        network.add_road(second).unwrap();
        network.adjust_roads_and_lanes().unwrap();
        network.adjust_roadmarks().unwrap();
        let loop_warnings: Vec<_> = network
            .warnings()
            .iter()
            .filter(|warning| warning.contains("roadmarks") && warning.contains("loop"))
            .collect();
        assert_eq!(loop_warnings.len(), usize::from(expect_warning));
    }
}

#[test]
fn standalone_roadmark_adjuster_seeds_and_continues_roads() {
    let mut first = broken_road(1, 20.0, (3.0, 9.0), (2.0, 4.0));
    let mut second = broken_road(2, 17.0, (3.0, 9.0), (2.0, 4.0));
    first
        .add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    second
        .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    let mut roads = vec![first, second];
    let mut first_adjuster = RoadmarkRoadAdjuster::new(&roads[0], vec![2]);
    let mut second_adjuster = RoadmarkRoadAdjuster::new(&roads[1], vec![1]);
    assert_eq!(first_adjuster.seed(&mut roads), 1);
    assert_eq!(second_adjuster.adjust_roads(&mut roads), 1);
    assert_close(
        roads[1].lanes().lane_sections()[0].left_lanes()[0].roadmarks()[0].lines()[0].soffset(),
        4.0,
        1e-9,
    );
    assert!(second_adjuster.check(&roads).is_empty());
}

#[test]
fn elevation_adjustment_continues_profiles_along_a_chain() {
    let mut roads: Vec<Road> = (0..3)
        .map(|id| {
            create_road(
                Line::new(100.0),
                id,
                LaneSide::Constant(1),
                LaneSide::Constant(1),
                -1,
                None,
                3.0,
                None,
            )
            .unwrap()
        })
        .collect();
    for index in 0..2 {
        let next_id = roads[index + 1].id();
        let current_id = roads[index].id();
        roads[index]
            .add_successor(ElementType::Road, next_id, Some(ContactPoint::Start), 0)
            .unwrap();
        roads[index + 1]
            .add_predecessor(ElementType::Road, current_id, Some(ContactPoint::End), 0)
            .unwrap();
    }
    roads[0].add_elevation(0.0, 5.0, 0.02, 0.0, 0.0);
    roads[0]
        .add_superelevation(0.0, 0.05, 0.0, 0.0, 0.0)
        .unwrap();
    let mut network = OpenDrive::new("profiles", "1", "9", None::<String>);
    for road in roads {
        network.add_road(road).unwrap();
    }
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert!(
        network
            .roads()
            .iter()
            .all(|road| road.is_adjusted("elevation").unwrap())
    );
    assert!(
        network
            .roads()
            .iter()
            .all(|road| road.is_adjusted("superelevation").unwrap())
    );
    assert_close(
        network
            .road(1)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        7.0,
        1e-12,
    );
    assert_close(
        network
            .road(2)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        9.0,
        1e-12,
    );
    assert_close(
        network
            .road(2)
            .unwrap()
            .lateral_profile()
            .eval_superelevation_at_s(0.0)
            .unwrap(),
        0.05,
        1e-12,
    );
}

#[test]
fn elevation_adjustment_continues_backwards_and_reverses_on_end_to_end_links() {
    let mut first = create_straight_road(0, 100.0, -1, 1, 3.0);
    let mut second = create_straight_road(1, 50.0, -1, 1, 3.0);
    first
        .add_successor(ElementType::Road, 1, Some(ContactPoint::Start), 0)
        .unwrap();
    second
        .add_predecessor(ElementType::Road, 0, Some(ContactPoint::End), 0)
        .unwrap();
    second.add_elevation(0.0, 2.0, 0.05, 0.0, 0.0);
    let mut network = OpenDrive::new("backwards", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(second).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert_close(
        network
            .road(0)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        -3.0,
        1e-12,
    );
    assert_close(
        network
            .road(0)
            .unwrap()
            .elevation_profile()
            .eval_derivative_at_s(0.0)
            .unwrap(),
        0.05,
        1e-12,
    );

    let mut first = create_straight_road(0, 100.0, -1, 1, 3.0);
    let mut second = create_straight_road(1, 50.0, -1, 1, 3.0);
    first
        .add_successor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    second
        .add_successor(ElementType::Road, 0, Some(ContactPoint::End), 0)
        .unwrap();
    first.add_elevation(0.0, 1.0, 0.02, 0.0, 0.0);
    first.add_superelevation(0.0, 0.04, 0.0, 0.0, 0.0).unwrap();
    let mut network = OpenDrive::new("opposite", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(second).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    let second = network.road(1).unwrap();
    assert_close(
        second
            .elevation_profile()
            .eval_derivative_at_s(0.0)
            .unwrap(),
        -0.02,
        1e-12,
    );
    assert_close(
        second.elevation_profile().eval_at_s(50.0).unwrap(),
        3.0,
        1e-9,
    );
    assert_close(
        second
            .lateral_profile()
            .eval_superelevation_at_s(0.0)
            .unwrap(),
        -0.04,
        1e-12,
    );
}

#[test]
fn elevation_adjustment_fits_one_cubic_between_fixed_road_ends() {
    let mut roads: Vec<Road> = (0..4)
        .map(|id| create_straight_road(id, 100.0, -1, 1, 3.0))
        .collect();
    for index in 0..3 {
        let next = roads[index + 1].id();
        let current = roads[index].id();
        roads[index]
            .add_successor(ElementType::Road, next, Some(ContactPoint::Start), 0)
            .unwrap();
        roads[index + 1]
            .add_predecessor(ElementType::Road, current, Some(ContactPoint::End), 0)
            .unwrap();
    }
    roads[0].add_elevation(0.0, 0.0, 0.01, 0.0, 0.0);
    roads[3].add_elevation(0.0, 10.0, -0.02, 0.0, 0.0);
    let mut network = OpenDrive::new("fixed ends", "1", "9", None::<String>);
    for road in roads {
        network.add_road(road).unwrap();
    }
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert!(network.warnings().is_empty());
    for first in 0..3 {
        let left = network.road(first).unwrap();
        let right = network.road(first + 1).unwrap();
        assert_close(
            left.elevation_profile().eval_at_s(100.0).unwrap(),
            right.elevation_profile().eval_at_s(0.0).unwrap(),
            1e-9,
        );
        assert_close(
            left.elevation_profile()
                .eval_derivative_at_s(100.0)
                .unwrap(),
            right.elevation_profile().eval_derivative_at_s(0.0).unwrap(),
            1e-9,
        );
    }
    let cubics = [1, 2]
        .into_iter()
        .filter(|road_id| {
            network
                .road(*road_id)
                .unwrap()
                .elevation_profile()
                .elevations()[0]
                .d()
                .abs()
                > 1e-12
        })
        .count();
    assert_eq!(cubics, 1);
}

#[test]
fn elevation_adjustment_preserves_user_profiles_and_warns_unconnected_roads() {
    let mut roads: Vec<Road> = (0..3)
        .map(|id| create_straight_road(id, 100.0, -1, 1, 3.0))
        .collect();
    for index in 0..2 {
        let next = roads[index + 1].id();
        let current = roads[index].id();
        roads[index]
            .add_successor(ElementType::Road, next, Some(ContactPoint::Start), 0)
            .unwrap();
        roads[index + 1]
            .add_predecessor(ElementType::Road, current, Some(ContactPoint::End), 0)
            .unwrap();
    }
    roads[0].add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
    roads[1].add_elevation(0.0, 50.0, 0.0, 0.0, 0.0);
    let mut network = OpenDrive::new("user profiles", "1", "9", None::<String>);
    for road in roads {
        network.add_road(road).unwrap();
    }
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert_close(
        network
            .road(1)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        50.0,
        1e-12,
    );
    assert_close(
        network
            .road(2)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        50.0,
        1e-12,
    );

    let mut isolated = create_straight_road(10, 100.0, -1, 1, 3.0);
    let mut missing = create_straight_road(11, 100.0, -1, 1, 3.0);
    isolated.planview_mut().set_start_point(0.0, 0.0, 0.0);
    missing.planview_mut().set_start_point(0.0, 50.0, 0.0);
    isolated.add_elevation(0.0, 3.0, 0.0, 0.0, 0.0);
    let mut network = OpenDrive::new("isolated", "1", "9", None::<String>);
    network.add_road(isolated).unwrap();
    network.add_road(missing).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert!(!network.road(11).unwrap().is_adjusted("elevation").unwrap());
    assert!(
        network
            .warnings()
            .iter()
            .any(|warning| warning.contains("elevation of roads [11]"))
    );
}

#[test]
fn elevation_adjuster_reports_priority_for_adjusted_neighbors() {
    let mut roads: Vec<Road> = (0..3)
        .map(|id| create_straight_road(id, 100.0, -1, 1, 3.0))
        .collect();
    for index in 0..2 {
        let next = roads[index + 1].id();
        let current = roads[index].id();
        roads[index]
            .add_successor(ElementType::Road, next, Some(ContactPoint::Start), 0)
            .unwrap();
        roads[index + 1]
            .add_predecessor(ElementType::Road, current, Some(ContactPoint::End), 0)
            .unwrap();
    }
    let mut adjuster = ElevationRoadAdjuster::new("elevation", &roads[1], vec![0, 2]).unwrap();
    assert_eq!(adjuster.priority(&roads), None);
    roads[0].add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
    assert_eq!(adjuster.priority(&roads), Some(2));
    roads[2].add_elevation(0.0, 0.0, 0.0, 0.0, 0.0);
    assert_eq!(adjuster.priority(&roads), Some(1));
    assert_eq!(adjuster.adjust_roads(&mut roads).unwrap(), 1);
    assert!(roads[1].is_adjusted("elevation").unwrap());
    assert_eq!(adjuster.priority(&roads), None);
    assert!(ElevationRoadAdjuster::new("shape", &roads[1], Vec::new()).is_err());
}

#[test]
fn superelevation_with_direct_junction_offset_seeds_and_propagates_elevation() {
    let mut main = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut ramp = create_road(
        Line::new(100.0),
        3,
        LaneSide::Constant(0),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    main.add_successor(ElementType::Junction, 100, None, 0)
        .unwrap();
    ramp.add_predecessor(ElementType::Junction, 100, None, 0)
        .unwrap();
    let mut creator = DirectJunctionCreator::new(100, "exit");
    creator
        .add_connection(
            &mut main,
            &mut ramp,
            Some(LaneSelection::from(-3)),
            Some(LaneSelection::from(-1)),
        )
        .unwrap();
    ramp.add_superelevation(0.0, 0.05, 0.0, 0.0, 0.0).unwrap();
    let mut network = OpenDrive::new("offset profile", "1", "9", None::<String>);
    network.add_road(main).unwrap();
    network.add_road(ramp).unwrap();
    network.add_junction_creator(&mut creator).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    network.adjust_elevations().unwrap();
    assert!(
        network
            .roads()
            .iter()
            .all(|road| road.is_adjusted("superelevation").unwrap())
    );
    assert!(
        network
            .roads()
            .iter()
            .all(|road| road.is_adjusted("elevation").unwrap())
    );
    assert_close(
        network
            .road(1)
            .unwrap()
            .elevation_profile()
            .eval_at_s(0.0)
            .unwrap(),
        0.0,
        1e-12,
    );
}

#[test]
fn roadside_objects_repeat_on_requested_sides() {
    let mut road = create_straight_road(1, 20.0, -1, 1, 3.0);
    road.planview_mut().adjust_geometries(false);
    let prototype = RoadObject::from_type(0.0, 0.0, ObjectType::Barrier).with_name("guardrail");
    let mut options = RoadsideObjectOptions::new(4.0);
    options.side = RoadSide::Both;
    options.t_offset = 0.5;
    options.width_start = Some(0.2);
    options.width_end = Some(0.3);
    road.add_object_roadside_with_options(prototype, options)
        .unwrap();
    let xml = road.to_element().unwrap().to_xml().unwrap();
    assert_eq!(xml.matches("<object ").count(), 2);
    assert!(xml.contains("<repeat length=\"20.0\" distance=\"4.0\""));
    assert!(xml.contains("tStart=\"-3.5\""));
    assert!(xml.contains("tStart=\"3.5\""));
    assert!(xml.contains("widthStart=\"0.2\" widthEnd=\"0.3\""));
}

#[test]
fn roadside_objects_split_repeats_when_lane_section_widths_change() {
    let left_defs = LaneSide::Definitions(vec![
        LaneDef::new(0.0, 10.0, 1, 1, None, vec![3.0], vec![3.0]),
        LaneDef::new(10.0, 20.0, 1, 1, None, vec![4.0], vec![4.0]),
    ]);
    let mut road = create_road(
        Line::new(20.0),
        1,
        left_defs,
        LaneSide::Constant(1),
        -1,
        None,
        2.0,
        None,
    )
    .unwrap();
    road.planview_mut().set_start_point(0.0, 0.0, 0.0);
    road.planview_mut().adjust_geometries(false);
    let prototype = RoadObject::from_type(0.0, 0.0, ObjectType::Barrier).with_name("guardrail");
    let mut options = RoadsideObjectOptions::new(4.0);
    options.side = RoadSide::Left;
    options.s_offset = 2.0;
    options.t_offset = 0.5;
    road.add_object_roadside_with_options(prototype, options)
        .unwrap();
    let xml = road.to_element().unwrap().to_xml().unwrap();
    assert_eq!(xml.matches("<repeat ").count(), 2);
    assert!(xml.contains("length=\"8.0\" distance=\"4.0\" s=\"2.0\" tStart=\"3.5\""));
    assert!(xml.contains("length=\"10.0\" distance=\"4.0\" s=\"10.0\" tStart=\"4.5\""));

    let mut road = create_straight_road(2, 10.0, -1, 1, 3.0);
    road.planview_mut().adjust_geometries(false);
    let prototype = RoadObject::from_type(0.0, 0.0, ObjectType::Barrier).with_name("guardrail");
    let mut options = RoadsideObjectOptions::new(4.0);
    options.s_offset = 12.0;
    let error = road
        .add_object_roadside_with_options(prototype, options)
        .unwrap_err();
    assert_eq!(
        error.message(),
        "Calculated negative value for s-coordinate of roadside object with name 'guardrail'. \
         Ensure using sOffset < length of road."
    );
}

#[test]
fn road_builder_adjusters_place_a_linked_chain() {
    let mut pre = create_straight_road(0, 10.0, -1, 1, 3.0);
    let mut main = create_straight_road(1, 10.0, -1, 1, 3.0);
    let mut suc = create_straight_road(2, 10.0, -1, 1, 3.0);
    pre.add_predecessor(ElementType::Road, 1, Some(ContactPoint::Start), 0)
        .unwrap();
    main.add_predecessor(ElementType::Road, 0, Some(ContactPoint::Start), 0)
        .unwrap();
    main.add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    suc.add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    pre.planview_mut()
        .set_start_point(0.0, 0.0, -std::f64::consts::PI);
    pre.planview_mut().adjust_geometries(false);
    let mut roads = vec![pre, main, suc];
    let builder = RoadBuilder::new(&roads);
    let mut adjusters: Vec<_> = builder
        .create_factories()
        .into_iter()
        .flat_map(|factory| factory.create_road_adjusters())
        .collect();
    let mut total = 0;
    loop {
        let adjusted: usize = adjusters
            .iter_mut()
            .map(|adjuster| adjuster.adjust_roads(&mut roads))
            .sum();
        total += adjusted;
        if adjusted == 0 {
            break;
        }
    }
    assert!(total >= 2);
    assert!(roads.iter().all(|road| road.planview().is_adjusted()));
    assert_close(roads[1].planview().start_pose().0, 0.0, 1e-9);
    assert_close(roads[2].planview().start_pose().0, 10.0, 1e-9);
}

#[test]
fn open_drive_reports_pose_mismatch_and_validates_versioned_features() {
    let mut first = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut second = create_road(
        Line::new(10.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    first
        .add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    second
        .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    first.planview_mut().set_start_point(0.0, 0.0, 0.0);
    second.planview_mut().set_start_point(13.0, 4.0, 0.0);
    let mut network = OpenDrive::new("mismatch", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(second).unwrap();
    network.adjust_startpoints().unwrap();
    assert_eq!(network.warnings().len(), 1);
    assert!(network.warnings()[0].contains("5 m apart"));

    assert!(
        Crg::new(
            "surface.crg",
            10.0,
            5.0,
            Direction::Same,
            CrgMode::Attached,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        Crg::new(
            "surface.crg",
            0.0,
            10.0,
            Direction::Same,
            CrgMode::Attached,
            None,
            None,
            None,
            Some(0.0),
            None,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(Junction::new("virtual", 1, JunctionType::Virtual, None, None, None, None,).is_err());
}

#[test]
fn object_outlines_markings_parking_and_skeleton_validate() {
    let mut outline = Outline::new().with_attributes(Some(true), None, None, Some(true), Some(1));
    outline
        .add_corner(Corner::Local(CornerLocal::new(0.0, 0.0, 0.0, 2.0, Some(1))))
        .unwrap();
    outline
        .add_corner(Corner::Local(CornerLocal::new(1.0, 0.0, 0.0, 2.0, Some(2))))
        .unwrap();
    assert!(
        outline
            .add_corner(Corner::Local(
                CornerLocal::new(2.0, 0.0, 0.0, 2.0, Some(3),)
            ))
            .is_ok()
    );

    let mut marking = Marking::new(
        RoadMarkColor::White,
        1.0,
        SideType::Left,
        1.0,
        0.0,
        1.0,
        Some(RoadMarkWeight::Standard),
        Some(0.1),
        Some(0.01),
    );
    marking.add_corner_reference(99);
    assert!(
        RoadObject::from_type(0.0, 0.0, ObjectType::ParkingSpace)
            .add_outline(outline.clone())
            .add_marking(marking)
            .to_element()
            .is_err()
    );

    let mut polygon = SkeletonPolyline::new(Some(1));
    polygon
        .add_vertex(SkeletonVertex::Local {
            u: Some(0.0),
            v: Some(0.0),
            z: Some(0.0),
            id: Some(1),
            radius: None,
            intersection: None,
        })
        .unwrap();
    polygon
        .add_vertex(SkeletonVertex::Local {
            u: Some(1.0),
            v: Some(0.0),
            z: Some(0.0),
            id: Some(2),
            radius: None,
            intersection: None,
        })
        .unwrap();
    let mut skeleton = Skeleton::new();
    skeleton.add_polyline(polygon);
    let object = RoadObject::from_type(0.0, 0.0, ObjectType::Barrier)
        .with_id("barrier")
        .add_outline(outline)
        .add_parking_space(ParkingSpace::new(
            Some(Access::Car),
            Some("none".to_owned()),
        ))
        .set_skeleton(skeleton)
        .to_element()
        .unwrap();
    let xml = object.to_xml().unwrap();
    assert!(xml.contains("<outlines><outline closed=\"true\" outer=\"true\" id=\"1\">"));
    assert!(xml.contains("<cornerLocal"));
    assert!(xml.contains("<parkingSpace access=\"car\" restrictions=\"none\"/>"));
    assert!(xml.contains("<skeleton><polyline id=\"1\"><vertexLocal"));
    let tunnel = Tunnel::new(
        0.0,
        50.0,
        "tunnel",
        "main tunnel",
        TunnelType::Underpass,
        0.5,
        0.5,
    );
    assert!(
        tunnel
            .to_element()
            .to_xml()
            .unwrap()
            .contains("type=\"underpass\"")
    );
}

#[test]
fn adjustable_plan_view_fits_between_fixed_roads() {
    let mut first = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid_solid()),
        3.0,
        None,
    )
    .unwrap();
    let mut middle = create_road(
        AdjustablePlanview::default(),
        2,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid_solid()),
        3.0,
        None,
    )
    .unwrap();
    let mut last = create_road(
        Line::new(100.0),
        3,
        LaneSide::Constant(2),
        LaneSide::Constant(2),
        -1,
        Some(std_roadmark_solid_solid()),
        3.0,
        None,
    )
    .unwrap();
    first.planview_mut().set_start_point(0.0, 0.0, 0.0);
    last.planview_mut().set_start_point(300.0, 50.0, 0.4);
    first
        .add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    middle
        .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    middle
        .add_successor(ElementType::Road, 3, Some(ContactPoint::Start), 0)
        .unwrap();
    last.add_predecessor(ElementType::Road, 2, Some(ContactPoint::End), 0)
        .unwrap();
    let mut network = OpenDrive::new("adjustable", "1", "9", None::<String>);
    network.add_road(first).unwrap();
    network.add_road(middle).unwrap();
    network.add_road(last).unwrap();
    network.adjust_roads_and_lanes().unwrap();
    let middle = network.road(2).unwrap();
    let (sx, sy, sh) = middle.planview().start_pose();
    assert_close(sx, 100.0, 1e-6);
    assert_close(sy, 0.0, 1e-6);
    assert_close(sh, 0.0, 1e-6);
    let (ex, ey, eh) = middle.planview().end_pose();
    assert_close(ex, 300.0, 1e-6);
    assert_close(ey, 50.0, 1e-6);
    assert_close(eh, 0.4, 1e-6);
}

#[test]
fn elevation_calculator_preserves_cross_section_surface() {
    let mut road = create_road(
        Line::new(10.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    let mut neighbor = create_road(
        Line::new(10.0),
        2,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        None,
        3.0,
        None,
    )
    .unwrap();
    road.add_successor(ElementType::Road, 2, Some(ContactPoint::Start), 0)
        .unwrap();
    neighbor
        .add_predecessor(ElementType::Road, 1, Some(ContactPoint::End), 0)
        .unwrap();
    neighbor
        .add_superelevation(0.0, 0.1, 0.0, 0.0, 0.0)
        .unwrap();
    let mut strips = CrossSectionSurfaceStrips::new();
    strips.add_strip(CrossSectionStrip::default());
    let surface = CrossSectionSurface::new(strips);
    road.lateral_profile_mut()
        .set_cross_section_surface(surface)
        .unwrap();
    let mut calculator = ElevationCalculator::new(&road);
    calculator.add_successor(&neighbor).unwrap();
    calculator.create_profile("superelevation").unwrap();
    assert_eq!(
        calculator
            .main_road()
            .lateral_profile()
            .cross_section_surface(),
        road.lateral_profile().cross_section_surface()
    );
    assert!(
        calculator
            .main_road()
            .lateral_profile()
            .superelevations()
            .is_empty()
    );
    assert!(!calculator.super_elevation_needed());
}

#[test]
fn connection_junction_and_group_serialize_expected_attributes() {
    let mut connection = Connection::new(1, 2, ContactPoint::Start);
    connection.add_lanelink(1, -1);
    connection.add_lanelink(2, -2);
    let xml = connection
        .to_element(JunctionType::Direct)
        .to_xml()
        .unwrap();
    assert!(xml.contains("incomingRoad=\"1\" id=\"None\" contactPoint=\"start\" linkedRoad=\"2\""));
    assert!(xml.find("from=\"2\"").unwrap() < xml.find("from=\"1\"").unwrap());

    let mut junction = Junction::default_junction("junction", 1);
    junction.add_connection(connection);
    assert!(junction.to_element().to_xml().unwrap().contains("id=\"0\""));
    let group = JunctionGroup::new("roundabout", 5, JunctionGroupType::Roundabout);
    assert!(
        group
            .to_element()
            .to_xml()
            .unwrap()
            .contains("type=\"roundabout\"")
    );
}

#[test]
fn validates_generated_documents_against_the_embedded_opendrive_schema() {
    let mut open_drive = OpenDrive::new("schema", "1", "9", None::<String>);
    let road = create_road(
        Line::new(100.0),
        1,
        LaneSide::Constant(1),
        LaneSide::Constant(1),
        -1,
        Some(std_roadmark_solid()),
        3.0,
        None,
    )
    .unwrap();
    open_drive.add_road(road).unwrap();
    open_drive.adjust_startpoints().unwrap();
    let xml = open_drive.to_element().unwrap().to_xml().unwrap();
    assert!(validate_schema_xml(&xml).unwrap());
    let xml_with_hint = xml.replacen(
        "<OpenDRIVE",
        "<OpenDRIVE xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"OpenDRIVE.xsd\"",
        1,
    );
    assert!(validate_schema_xml(&xml_with_hint).unwrap());
    assert!(!validate_schema_xml("<OpenDRIVE/>").unwrap());
}
