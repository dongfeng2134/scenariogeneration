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
    return 0;
}
