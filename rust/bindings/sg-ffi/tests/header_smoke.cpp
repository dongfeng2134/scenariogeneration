#include <string>

#include <sg/sg.hpp>

int main() {
    const auto document = sg::Document::parse(
        "<FileHeader description=\"smoke\" author=\"tester\" "
        "revMajor=\"1\" revMinor=\"4\" date=\"2026-12-29T12:34:56.789000\"/>");
    const std::string xml = document.serialize_xml();
    return xml.empty() ? 1 : 0;
}
