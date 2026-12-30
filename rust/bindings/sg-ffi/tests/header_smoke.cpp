#include <string>

#include <sg/sg.hpp>

int main() {
    const auto document = sg::Document::parse(
        "<FileHeader description=\"smoke\" author=\"tester\" "
        "revMajor=\"1\" revMinor=\"4\" date=\"2026-12-29T12:34:56.789000\"/>");
    const std::string xml = document.serialize_xml();
    if (xml.empty()) {
        return 1;
    }

    auto parameters = sg::Document::parameter_declarations();
    parameters.set_version(1, 2);
    parameters.add_parameter("p", "integer", "1");
    if (parameters.serialize_xml().empty() || parameters.warnings().size() != 1) {
        return 2;
    }

    auto variables = sg::Document::variable_declarations();
    variables.set_version(1, 2);
    variables.add_variable("v", "boolean", "True");
    if (variables.serialize_xml().empty()) {
        return 3;
    }

    const sg::Axle front{0.5, 0.65, 1.6, 2.8, 0.35};
    const sg::Axle rear{0.0, 0.65, 1.6, 0.0, 0.35};
    auto axles = sg::Document::axles(front, rear);
    axles.add_additional_axle(rear);
    if (axles.serialize_xml().empty()) {
        return 4;
    }

    auto entity = sg::Document::entity_by_types("ego", {"vehicle"});
    if (entity.serialize_xml().empty()) {
        return 5;
    }

    auto open_drive = sg::OpenDrive::create("smoke");
    open_drive.add_straight_road(1, 100.0, 1, 1);
    open_drive.add_straight_road(2, 50.0, 1, 1);
    open_drive.link_roads(1, 2);
    open_drive.adjust_roads_and_lanes();
    open_drive.set_road_superelevation(1, 0.0, 0.02, 0.0, 0.0, 0.0);
    open_drive.adjust_elevations();
    if (open_drive.road_count() != 2) {
        return 6;
    }
    const std::string open_drive_xml = open_drive.serialize_xml();
    if (!sg::validate_xodr_schema(open_drive_xml)) {
        return 7;
    }
    return 0;
}
