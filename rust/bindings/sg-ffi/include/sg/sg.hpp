#ifndef SCENARIOGENERATION_SG_HPP
#define SCENARIOGENERATION_SG_HPP

#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include <sg/sg.h>

namespace sg {

struct Axle {
    double max_steering;
    double wheel_diameter;
    double track_width;
    double position_x;
    double position_z;
};

namespace detail {

inline std::string last_error() {
    std::size_t len = 0;
    const std::uint8_t *data = ::sg_last_error_message(&len);
    if (data == nullptr || len == 0) {
        return {};
    }
    return {reinterpret_cast<const char *>(data), len};
}

inline void check(::sg_status status) {
    if (status == SG_STATUS_OK) {
        return;
    }
    const std::string message = last_error();
    throw std::runtime_error(message.empty() ? "scenariogeneration call failed" : message);
}

inline ::sg_axle raw_axle(const Axle &axle) noexcept {
    return {
        axle.max_steering,
        axle.wheel_diameter,
        axle.track_width,
        axle.position_x,
        axle.position_z,
    };
}

}  // namespace detail

class Bytes {
public:
    Bytes() : value_{nullptr, 0} {}
    Bytes(const Bytes &) = delete;
    Bytes &operator=(const Bytes &) = delete;

    Bytes(Bytes &&other) noexcept : value_(std::exchange(other.value_, {nullptr, 0})) {}

    Bytes &operator=(Bytes &&other) noexcept {
        if (this != &other) {
            reset();
            value_ = std::exchange(other.value_, {nullptr, 0});
        }
        return *this;
    }

    ~Bytes() {
        reset();
    }

    std::string_view view() const noexcept {
        if (value_.len == 0) {
            return {};
        }
        return {reinterpret_cast<const char *>(value_.data), value_.len};
    }

    ::sg_bytes *raw() noexcept {
        return &value_;
    }

private:
    void reset() noexcept {
        if (value_.data != nullptr) {
            ::sg_bytes_free(&value_);
        }
    }

    ::sg_bytes value_;
};

class Document {
public:
    Document() : handle_(nullptr) {}
    Document(const Document &) = delete;
    Document &operator=(const Document &) = delete;

    Document(Document &&other) noexcept
        : handle_(std::exchange(other.handle_, nullptr)) {}

    Document &operator=(Document &&other) noexcept {
        if (this != &other) {
            reset();
            handle_ = std::exchange(other.handle_, nullptr);
        }
        return *this;
    }

    ~Document() {
        reset();
    }

    static Document parse(std::string_view xml) {
        Document document;
        const auto *data = reinterpret_cast<const std::uint8_t *>(xml.data());
        detail::check(::sg_document_parse_xml(data, xml.size(), &document.handle_));
        return document;
    }

    static Document parse_with_profile(
        std::string_view xml,
        ::sg_compatibility_profile profile) {
        Document document;
        const auto *data = reinterpret_cast<const std::uint8_t *>(xml.data());
        detail::check(::sg_document_parse_xml_with_profile(
            data, xml.size(), profile, &document.handle_));
        return document;
    }

    static Document parameter_declarations() {
        Document document;
        detail::check(::sg_document_new_parameter_declarations(&document.handle_));
        return document;
    }

    static Document variable_declarations() {
        Document document;
        detail::check(::sg_document_new_variable_declarations(&document.handle_));
        return document;
    }

    static Document axles(const Axle &rear) {
        Document document;
        const auto raw = detail::raw_axle(rear);
        detail::check(::sg_document_new_axles(
            nullptr, &raw, &document.handle_));
        return document;
    }

    static Document axles(const Axle &front, const Axle &rear) {
        Document document;
        const auto raw_front = detail::raw_axle(front);
        const auto raw_rear = detail::raw_axle(rear);
        detail::check(::sg_document_new_axles(
            &raw_front, &raw_rear, &document.handle_));
        return document;
    }

    static Document entity_by_types(
        std::string_view name,
        const std::vector<std::string_view> &object_types) {
        Document document;
        std::vector<const std::uint8_t *> data;
        std::vector<std::size_t> lens;
        data.reserve(object_types.size());
        lens.reserve(object_types.size());
        for (const auto value : object_types) {
            data.push_back(
                reinterpret_cast<const std::uint8_t *>(value.data()));
            lens.push_back(value.size());
        }
        detail::check(::sg_document_new_entity_by_types(
            reinterpret_cast<const std::uint8_t *>(name.data()),
            name.size(),
            data.data(),
            lens.data(),
            data.size(),
            &document.handle_));
        return document;
    }

    static Document entity_by_refs(
        std::string_view name,
        const std::vector<std::string_view> &entity_refs) {
        Document document;
        std::vector<const std::uint8_t *> data;
        std::vector<std::size_t> lens;
        data.reserve(entity_refs.size());
        lens.reserve(entity_refs.size());
        for (const auto value : entity_refs) {
            data.push_back(
                reinterpret_cast<const std::uint8_t *>(value.data()));
            lens.push_back(value.size());
        }
        detail::check(::sg_document_new_entity_by_refs(
            reinterpret_cast<const std::uint8_t *>(name.data()),
            name.size(),
            data.data(),
            lens.data(),
            data.size(),
            &document.handle_));
        return document;
    }

    void set_version(std::int32_t major, std::int32_t minor) {
        detail::check(::sg_document_set_version(handle_, major, minor));
    }

    void add_parameter(
        std::string_view name,
        std::string_view parameter_type,
        std::string_view value) {
        const auto *name_data =
            reinterpret_cast<const std::uint8_t *>(name.data());
        const auto *type_data =
            reinterpret_cast<const std::uint8_t *>(parameter_type.data());
        const auto *value_data =
            reinterpret_cast<const std::uint8_t *>(value.data());
        detail::check(::sg_document_add_parameter_declaration(
            handle_,
            name_data,
            name.size(),
            type_data,
            parameter_type.size(),
            value_data,
            value.size()));
    }

    void add_variable(
        std::string_view name,
        std::string_view variable_type,
        std::string_view value) {
        const auto *name_data =
            reinterpret_cast<const std::uint8_t *>(name.data());
        const auto *type_data =
            reinterpret_cast<const std::uint8_t *>(variable_type.data());
        const auto *value_data =
            reinterpret_cast<const std::uint8_t *>(value.data());
        detail::check(::sg_document_add_variable_declaration(
            handle_,
            name_data,
            name.size(),
            type_data,
            variable_type.size(),
            value_data,
            value.size()));
    }

    void add_additional_axle(const Axle &axle) {
        const auto raw = detail::raw_axle(axle);
        detail::check(::sg_document_add_additional_axle(handle_, &raw));
    }

    std::string serialize_xml() const {
        Bytes bytes;
        detail::check(::sg_document_serialize_xml(handle_, bytes.raw()));
        return std::string(bytes.view());
    }

    std::vector<std::string> warnings() const {
        std::vector<std::string> result;
        const std::size_t count = ::sg_document_warning_count(handle_);
        result.reserve(count);
        for (std::size_t index = 0; index < count; ++index) {
            std::size_t len = 0;
            const auto *message =
                ::sg_document_warning_message(handle_, index, &len);
            result.emplace_back(reinterpret_cast<const char *>(message), len);
        }
        return result;
    }

    ::sg_document *raw() const noexcept {
        return handle_;
    }

private:
    void reset() noexcept {
        if (handle_ != nullptr) {
            ::sg_document_release(handle_);
            handle_ = nullptr;
        }
    }

    ::sg_document *handle_;
};

inline std::uint32_t abi_version() noexcept {
    return ::sg_abi_version();
}

}  // namespace sg

#endif
