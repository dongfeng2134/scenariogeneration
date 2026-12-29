#ifndef SCENARIOGENERATION_SG_HPP
#define SCENARIOGENERATION_SG_HPP

#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

#include <sg/sg.h>

namespace sg {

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

    std::string serialize_xml() const {
        Bytes bytes;
        detail::check(::sg_document_serialize_xml(handle_, bytes.raw()));
        return std::string(bytes.view());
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
