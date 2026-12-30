#pragma once

// Byte-range overrides of title files (`packages/<id>/ranges/ranges.json`,
// schema `vise.byte_ranges.v1`). Header-only, C++20, portable: manifest parsing
// and validation, overlap resolution, splicing into a read window, and the
// loader that turns active packages into one immutable snapshot. Serving the
// snapshot to the game's reads lives in `range_reads.cpp` (Win64 only).

#include "package_paths.hpp"
#include "xml_patch_engine.hpp"

#include <vise/mod_package.hpp>

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <exception>
#include <initializer_list>
#include <iterator>
#include <limits>
#include <memory>
#include <set>
#include <span>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

namespace vise_vfs::byte_ranges {

inline constexpr char kSchemaId[] = "vise.byte_ranges.v1";
inline constexpr char kManifestName[] = "ranges.json";
inline constexpr std::size_t kMaxManifestBytes = 1u << 20;
inline constexpr std::size_t kMaxRangesPerManifest = 4096u;
inline constexpr std::uint64_t kMaxRangeBytes = 64ull << 20;
inline constexpr std::uint64_t kMaxTotalBytes = 512ull << 20;
inline constexpr std::size_t kMaxExpectBytes = 4096u;
using package_paths::kMaxPathBytes;
inline constexpr std::size_t kMaxMessages = 64u;

using Sha256 = std::array<std::uint8_t, 32>;

// ---- SHA-256 (FIPS 180-4) ------------------------------------------------------------------

class Sha256Hasher {
public:
    void update(const std::uint8_t* data, std::size_t size) noexcept {
        total_ += size;
        while (size > 0u) {
            const std::size_t take = std::min<std::size_t>(size, 64u - used_);
            std::memcpy(block_.data() + used_, data, take);
            used_ += take;
            data += take;
            size -= take;
            if (used_ == 64u) {
                compress();
                used_ = 0u;
            }
        }
    }

    [[nodiscard]] Sha256 finish() noexcept {
        const std::uint64_t bits = total_ * 8u;
        const std::uint8_t one = 0x80u;
        update(&one, 1u);
        const std::uint8_t zero = 0u;
        while (used_ != 56u) {
            update(&zero, 1u);
        }
        std::array<std::uint8_t, 8> length{};
        for (std::size_t i = 0; i < 8u; ++i) {
            length[i] = static_cast<std::uint8_t>(bits >> (56u - 8u * i));
        }
        update(length.data(), length.size());
        Sha256 out{};
        for (std::size_t i = 0; i < 8u; ++i) {
            for (std::size_t k = 0; k < 4u; ++k) {
                out[i * 4u + k] = static_cast<std::uint8_t>(state_[i] >> (24u - 8u * k));
            }
        }
        return out;
    }

private:
    static constexpr std::uint32_t rotr(std::uint32_t x, unsigned n) noexcept {
        return (x >> n) | (x << (32u - n));
    }

    void compress() noexcept {
        static constexpr std::array<std::uint32_t, 64> k = {
            0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u,
            0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u,
            0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau,
            0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u,
            0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u,
            0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u,
            0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
            0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u,
        };
        std::array<std::uint32_t, 64> w{};
        for (std::size_t i = 0; i < 16u; ++i) {
            w[i] = (static_cast<std::uint32_t>(block_[i * 4u]) << 24u) |
                   (static_cast<std::uint32_t>(block_[i * 4u + 1u]) << 16u) |
                   (static_cast<std::uint32_t>(block_[i * 4u + 2u]) << 8u) |
                   static_cast<std::uint32_t>(block_[i * 4u + 3u]);
        }
        for (std::size_t i = 16u; i < 64u; ++i) {
            const std::uint32_t s0 = rotr(w[i - 15u], 7u) ^ rotr(w[i - 15u], 18u) ^ (w[i - 15u] >> 3u);
            const std::uint32_t s1 = rotr(w[i - 2u], 17u) ^ rotr(w[i - 2u], 19u) ^ (w[i - 2u] >> 10u);
            w[i] = w[i - 16u] + s0 + w[i - 7u] + s1;
        }
        std::array<std::uint32_t, 8> v = state_;
        for (std::size_t i = 0; i < 64u; ++i) {
            const std::uint32_t s1 = rotr(v[4], 6u) ^ rotr(v[4], 11u) ^ rotr(v[4], 25u);
            const std::uint32_t ch = (v[4] & v[5]) ^ (~v[4] & v[6]);
            const std::uint32_t t1 = v[7] + s1 + ch + k[i] + w[i];
            const std::uint32_t s0 = rotr(v[0], 2u) ^ rotr(v[0], 13u) ^ rotr(v[0], 22u);
            const std::uint32_t maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            const std::uint32_t t2 = s0 + maj;
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3] + t1;
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1 + t2;
        }
        for (std::size_t i = 0; i < 8u; ++i) {
            state_[i] += v[i];
        }
    }

    std::array<std::uint32_t, 8> state_ = {0x6a09e667u, 0xbb67ae85u, 0x3c6ef372u, 0xa54ff53au,
                                           0x510e527fu, 0x9b05688cu, 0x1f83d9abu, 0x5be0cd19u};
    std::array<std::uint8_t, 64> block_{};
    std::size_t used_ = 0u;
    std::uint64_t total_ = 0u;
};

[[nodiscard]] inline Sha256 sha256(std::span<const std::uint8_t> bytes) noexcept {
    Sha256Hasher hasher;
    hasher.update(bytes.data(), bytes.size());
    return hasher.finish();
}

[[nodiscard]] inline std::string to_hex(std::span<const std::uint8_t> bytes) {
    static constexpr char kDigits[] = "0123456789abcdef";
    std::string out;
    out.reserve(bytes.size() * 2u);
    for (const std::uint8_t b : bytes) {
        out.push_back(kDigits[b >> 4u]);
        out.push_back(kDigits[b & 0x0Fu]);
    }
    return out;
}

// Hex digits, optionally separated by spaces, as an author copies them from a hex editor.
[[nodiscard]] inline bool parse_hex_bytes(std::string_view text, std::vector<std::uint8_t>& out) {
    out.clear();
    int high = -1;
    for (const char ch : text) {
        if (ch == ' ') {
            if (high >= 0) {
                return false;  // a byte split by a space
            }
            continue;
        }
        const int v = xml_patch::detail::hex_value(static_cast<unsigned char>(ch));
        if (v < 0) {
            return false;
        }
        if (high < 0) {
            high = v;
        } else {
            out.push_back(static_cast<std::uint8_t>((high << 4) | v));
            high = -1;
        }
    }
    return high < 0 && !out.empty();
}

// ---- paths ---------------------------------------------------------------------------------

using package_paths::normalize_relative;

inline char fold_char(char ch) noexcept {
    if (ch >= 'A' && ch <= 'Z') {
        return static_cast<char>(ch - 'A' + 'a');
    }
    return ch == '\\' ? '/' : ch;
}

// ASCII case fold with `/` separators: how two title-relative paths are compared.
[[nodiscard]] inline std::string fold_key(std::string_view path) {
    std::string out(path);
    for (char& ch : out) {
        ch = fold_char(ch);
    }
    return out;
}

inline wchar_t fold_wchar(wchar_t ch) noexcept {
    if (ch >= L'A' && ch <= L'Z') {
        return static_cast<wchar_t>(ch - L'A' + L'a');
    }
    return ch == L'/' ? L'\\' : ch;
}

// How a path the game opens is compared with a title file: ASCII case fold, `\`
// separators, without a `\\?\` prefix, with `.` steps dropped and `..` steps
// applied. The Win32 hooks make the path absolute (GetFullPathNameW) first; this
// keeps the comparison right for whatever is left.
[[nodiscard]] inline std::wstring fold_open_path(std::wstring_view path) {
    std::wstring in;
    in.reserve(path.size());
    for (const wchar_t ch : path) {
        in.push_back(fold_wchar(ch));
    }
    if (in.rfind(L"\\\\?\\", 0) == 0u) {
        in.erase(0, 4);
    }
    // Leading separators (root or UNC `\\`) and a drive (`c:`) stay as they are.
    std::size_t start = 0u;
    while (start < in.size() && in[start] == L'\\') {
        ++start;
    }
    std::wstring head = in.substr(0, start);
    bool rooted = start > 0u;
    if (start == 0u && in.size() >= 2u && in[1] == L':') {
        head = in.substr(0, 2);
        start = 2u;
        rooted = in.size() > 2u && in[2] == L'\\';
        while (start < in.size() && in[start] == L'\\') {
            head.push_back(L'\\');
            ++start;
        }
    }
    std::vector<std::wstring_view> segs;
    const std::wstring_view rest = std::wstring_view(in).substr(start);
    std::size_t at = 0u;
    while (at <= rest.size()) {
        std::size_t end = rest.find(L'\\', at);
        if (end == std::wstring_view::npos) {
            end = rest.size();
        }
        const std::wstring_view seg = rest.substr(at, end - at);
        if (seg == L"..") {
            if (!segs.empty() && segs.back() != L"..") {
                segs.pop_back();
            } else if (!rooted) {
                segs.push_back(seg);
            }
        } else if (!seg.empty() && seg != L".") {
            segs.push_back(seg);
        }
        at = end + 1u;
    }
    std::wstring out = head;
    for (std::size_t i = 0; i < segs.size(); ++i) {
        if (i > 0u) {
            out.push_back(L'\\');
        }
        out.append(segs[i]);
    }
    return out;
}

// ---- manifest ------------------------------------------------------------------------------

struct RangeDecl {
    std::string file;  // title-relative, `/` separators, author's case
    std::uint64_t offset = 0u;
    std::string data;  // relative to the manifest's folder, `/` separators
    bool has_expect_sha256 = false;
    Sha256 expect_sha256{};
    std::vector<std::uint8_t> expect;  // stock bytes of the replaced range; empty when absent
    std::size_t index = 0u;            // position in "ranges"
};

struct ParseResult {
    bool ok = false;
    std::string error;
    std::vector<RangeDecl> ranges;
};

namespace detail {

using JsonValue = xml_patch::detail::JsonValue;

[[nodiscard]] inline bool only_keys(const JsonValue& object, std::initializer_list<std::string_view> allowed,
                                    std::string& bad) {
    for (const auto& field : object.object) {
        if (std::find(allowed.begin(), allowed.end(), std::string_view(field.first)) == allowed.end()) {
            bad = field.first;
            return false;
        }
    }
    return true;
}

[[nodiscard]] inline const JsonValue* field(const JsonValue& object, std::string_view key) {
    return xml_patch::detail::object_field(object, key);
}

// A non-negative JSON integer, or a string with a decimal or `0x` hex number.
[[nodiscard]] inline bool parse_offset(const JsonValue& value, std::uint64_t& out) {
    if (value.type == JsonValue::Type::Number) {
        if (!value.number_is_int || value.int_value < 0) {
            return false;
        }
        out = static_cast<std::uint64_t>(value.int_value);
        return true;
    }
    if (value.type != JsonValue::Type::String || value.text.empty()) {
        return false;
    }
    std::string_view text = value.text;
    int base = 10;
    if (text.size() > 2u && text[0] == '0' && (text[1] == 'x' || text[1] == 'X')) {
        text.remove_prefix(2u);
        base = 16;
    }
    return xml_patch::detail::parse_u64_digits(text, base, out);
}

}  // namespace detail

[[nodiscard]] inline ParseResult parse_manifest(std::string_view text) {
    using detail::JsonValue;
    ParseResult result;
    const auto fail = [&result](std::string message) {
        result.ok = false;
        result.error = std::move(message);
        result.ranges.clear();
        return result;
    };
    if (text.size() > kMaxManifestBytes) {
        return fail("manifest larger than 1 MiB");
    }
    if (text.size() >= 3u && static_cast<unsigned char>(text[0]) == 0xEFu &&
        static_cast<unsigned char>(text[1]) == 0xBBu && static_cast<unsigned char>(text[2]) == 0xBFu) {
        text.remove_prefix(3u);
    }
    xml_patch::detail::JsonParser parser;
    parser.input = text;
    JsonValue root;
    if (!parser.parse_value(root, 0u)) {
        return fail(parser.error);
    }
    parser.skip_ws();
    if (parser.index != text.size()) {
        return fail("JSON: trailing characters");
    }
    if (root.type != JsonValue::Type::Object) {
        return fail("the manifest must be a JSON object");
    }
    std::string bad;
    if (!detail::only_keys(root, {"schema", "description", "ranges"}, bad)) {
        return fail("unknown key '" + bad + "'");
    }
    const JsonValue* schema = detail::field(root, "schema");
    if (schema == nullptr || schema->type != JsonValue::Type::String || schema->text != kSchemaId) {
        return fail(std::string("schema must be \"") + kSchemaId + "\"");
    }
    const JsonValue* ranges = detail::field(root, "ranges");
    if (ranges == nullptr || ranges->type != JsonValue::Type::Array || ranges->array.empty()) {
        return fail("ranges must be a non-empty array");
    }
    if (ranges->array.size() > kMaxRangesPerManifest) {
        return fail("more than 4096 ranges");
    }
    result.ranges.reserve(ranges->array.size());
    for (std::size_t i = 0; i < ranges->array.size(); ++i) {
        const JsonValue& item = ranges->array[i];
        const std::string where = "ranges[" + std::to_string(i) + "]: ";
        if (item.type != JsonValue::Type::Object) {
            return fail(where + "must be an object");
        }
        if (!detail::only_keys(item, {"file", "offset", "data", "expect", "expect_sha256", "note"}, bad)) {
            return fail(where + "unknown key '" + bad + "'");
        }
        RangeDecl decl;
        decl.index = i;
        std::string error;
        const JsonValue* file = detail::field(item, "file");
        if (file == nullptr || file->type != JsonValue::Type::String ||
            !normalize_relative(file->text, decl.file, error)) {
            return fail(where + "file: " + (file == nullptr || file->type != JsonValue::Type::String
                                                ? std::string("must be a string")
                                                : error));
        }
        // A texture pool's reads belong to vise-textures, which answers them itself and
        // installs the pool's extended chunk table off them; a range over one would take
        // those reads away from it, so pools are not ranged.
        if (const std::string folded = fold_key(decl.file);
            folded.size() >= 5u && folded.compare(folded.size() - 5u, 5u, ".ttpf") == 0) {
            return fail(where + "file: a .ttpf texture pool belongs to vise-textures; ranges do not change it");
        }
        const JsonValue* offset = detail::field(item, "offset");
        if (offset == nullptr || !detail::parse_offset(*offset, decl.offset)) {
            return fail(where + "offset: must be a non-negative integer or a \"0x...\" string");
        }
        const JsonValue* data = detail::field(item, "data");
        if (data == nullptr || data->type != JsonValue::Type::String ||
            !normalize_relative(data->text, decl.data, error)) {
            return fail(where + "data: " + (data == nullptr || data->type != JsonValue::Type::String
                                                ? std::string("must be a string")
                                                : error));
        }
        if (const JsonValue* expect = detail::field(item, "expect"); expect != nullptr) {
            if (expect->type != JsonValue::Type::String || !parse_hex_bytes(expect->text, decl.expect)) {
                return fail(where + "expect: must be hex bytes");
            }
            if (decl.expect.size() > kMaxExpectBytes) {
                return fail(where + "expect: more than 4096 bytes; use expect_sha256");
            }
        }
        if (const JsonValue* sha = detail::field(item, "expect_sha256"); sha != nullptr) {
            std::vector<std::uint8_t> digest;
            if (sha->type != JsonValue::Type::String || sha->text.size() != 64u ||
                !parse_hex_bytes(sha->text, digest) || digest.size() != 32u) {
                return fail(where + "expect_sha256: must be 64 hex digits");
            }
            std::copy(digest.begin(), digest.end(), decl.expect_sha256.begin());
            decl.has_expect_sha256 = true;
        }
        if (const JsonValue* note = detail::field(item, "note");
            note != nullptr && note->type != JsonValue::Type::String) {
            return fail(where + "note: must be a string");
        }
        result.ranges.push_back(std::move(decl));
    }
    result.ok = true;
    return result;
}

// Whether `stock` (the title file's bytes the range replaces) is what the range expects.
[[nodiscard]] inline bool stock_matches(const RangeDecl& decl, std::span<const std::uint8_t> stock) {
    if (!decl.expect.empty() &&
        (decl.expect.size() != stock.size() || !std::equal(stock.begin(), stock.end(), decl.expect.begin()))) {
        return false;
    }
    if (decl.has_expect_sha256 && sha256(stock) != decl.expect_sha256) {
        return false;
    }
    return true;
}

// ---- range sets ----------------------------------------------------------------------------

struct Piece {
    std::uint64_t offset = 0u;  // file offset of the piece's first byte
    std::uint64_t size = 0u;
    std::shared_ptr<const std::vector<std::uint8_t>> bytes;
    std::uint64_t bytes_at = 0u;  // index in `bytes` of the piece's first byte
    std::uint32_t origin = 0u;

    [[nodiscard]] std::uint64_t end() const noexcept { return offset + size; }
};

struct Overlap {
    std::uint32_t earlier = 0u;
    std::uint32_t later = 0u;  // the winner
    std::uint64_t offset = 0u;
    std::uint64_t size = 0u;
};

// One declared range of a title file, before overlaps are resolved.
struct Layer {
    std::uint64_t offset = 0u;
    std::shared_ptr<const std::vector<std::uint8_t>> bytes;
    std::uint32_t origin = 0u;
};

// The ranges of one title file as sorted, non-overlapping pieces.
class RangeSet {
public:
    // Replaces the set with `layers`, given in priority order, lowest first: where
    // layers overlap the later one wins, exactly as adding them one by one with add()
    // does, but in one sweep (O(n log n)). Each stretch where a layer hides another is
    // reported once, as the winner over the layer that would show without it. Empty
    // layers and layers that would wrap the 64-bit offset are ignored.
    void build(const std::vector<Layer>& layers, std::vector<Overlap>* overlaps = nullptr) {
        struct Event {
            std::uint64_t at;
            std::size_t layer;
            bool start;
        };
        std::vector<Event> events;
        events.reserve(layers.size() * 2u);
        for (std::size_t i = 0; i < layers.size(); ++i) {
            const Layer& l = layers[i];
            if (!l.bytes || l.bytes->empty() ||
                l.offset > std::numeric_limits<std::uint64_t>::max() - l.bytes->size()) {
                continue;
            }
            events.push_back(Event{l.offset, i, true});
            events.push_back(Event{l.offset + l.bytes->size(), i, false});
        }
        std::sort(events.begin(), events.end(),
                  [](const Event& a, const Event& b) { return a.at < b.at; });
        pieces_.clear();
        std::set<std::size_t> active;
        std::size_t e = 0u;
        while (e < events.size()) {
            const std::uint64_t at = events[e].at;
            for (; e < events.size() && events[e].at == at; ++e) {
                if (events[e].start) {
                    active.insert(events[e].layer);
                } else {
                    active.erase(events[e].layer);
                }
            }
            if (active.empty() || e == events.size()) {
                continue;
            }
            const std::uint64_t to = events[e].at;
            const auto top = active.rbegin();
            const Layer& w = layers[*top];
            if (!pieces_.empty() && pieces_.back().origin == w.origin && pieces_.back().bytes == w.bytes &&
                pieces_.back().end() == at) {
                pieces_.back().size += to - at;
            } else {
                pieces_.push_back(Piece{at, to - at, w.bytes, at - w.offset, w.origin});
            }
            if (overlaps != nullptr && active.size() > 1u) {
                const std::uint32_t hidden = layers[*std::next(top)].origin;
                if (!overlaps->empty() && overlaps->back().later == w.origin && overlaps->back().earlier == hidden &&
                    overlaps->back().offset + overlaps->back().size == at) {
                    overlaps->back().size += to - at;
                } else {
                    overlaps->push_back(Overlap{hidden, w.origin, at, to - at});
                }
            }
        }
    }

    // SHA-256 over the range bytes inside [at, at + size) and where they sit: two
    // windows with the same digest over the same stock bytes read the same.
    [[nodiscard]] Sha256 window_digest(std::uint64_t at, std::uint64_t size) const noexcept {
        Sha256Hasher hasher;
        const std::uint64_t end = clamp_end(at, size);
        for (auto it = first_ending_after(at); size != 0u && it != pieces_.end() && it->offset < end; ++it) {
            const std::uint64_t from = std::max(it->offset, at);
            const std::uint64_t to = std::min(it->end(), end);
            std::array<std::uint8_t, 16> where{};
            for (std::size_t i = 0; i < 8u; ++i) {
                where[i] = static_cast<std::uint8_t>((from - at) >> (8u * i));
                where[8u + i] = static_cast<std::uint8_t>((to - from) >> (8u * i));
            }
            hasher.update(where.data(), where.size());
            hasher.update(it->bytes->data() + static_cast<std::size_t>(it->bytes_at + (from - it->offset)),
                          static_cast<std::size_t>(to - from));
        }
        return hasher.finish();
    }

    // Adds `bytes` at `offset`. Where it overlaps what is there, the new range wins: add
    // ranges in priority order, lowest first. Empty ranges and ranges that would wrap
    // the 64-bit offset are ignored and return false.
    bool add(std::uint64_t offset, std::shared_ptr<const std::vector<std::uint8_t>> bytes, std::uint32_t origin,
             std::vector<Overlap>* overlaps = nullptr) {
        if (!bytes || bytes->empty() || offset > std::numeric_limits<std::uint64_t>::max() - bytes->size()) {
            return false;
        }
        const std::uint64_t end = offset + bytes->size();
        std::vector<Piece> next;
        next.reserve(pieces_.size() + 2u);
        bool placed = false;
        for (const Piece& p : pieces_) {
            if (p.end() <= offset || p.offset >= end) {
                if (!placed && p.offset >= end) {
                    next.push_back(Piece{offset, bytes->size(), bytes, 0u, origin});
                    placed = true;
                }
                next.push_back(p);
                continue;
            }
            if (overlaps != nullptr) {
                const std::uint64_t from = std::max(p.offset, offset);
                const std::uint64_t to = std::min(p.end(), end);
                overlaps->push_back(Overlap{p.origin, origin, from, to - from});
            }
            if (p.offset < offset) {
                Piece left = p;
                left.size = offset - p.offset;
                next.push_back(std::move(left));
            }
            if (!placed) {
                next.push_back(Piece{offset, bytes->size(), bytes, 0u, origin});
                placed = true;
            }
            if (p.end() > end) {
                Piece right = p;
                right.bytes_at = p.bytes_at + (end - p.offset);
                right.offset = end;
                right.size = p.end() - end;
                next.push_back(std::move(right));
            }
        }
        if (!placed) {
            next.push_back(Piece{offset, bytes->size(), bytes, 0u, origin});
        }
        pieces_ = std::move(next);
        return true;
    }

    [[nodiscard]] const std::vector<Piece>& pieces() const noexcept { return pieces_; }
    [[nodiscard]] bool empty() const noexcept { return pieces_.empty(); }

    [[nodiscard]] std::uint64_t covered_bytes() const noexcept {
        std::uint64_t n = 0u;
        for (const Piece& p : pieces_) {
            n += p.size;
        }
        return n;
    }

    // Whether any range byte lies in [at, at + size).
    [[nodiscard]] bool touches(std::uint64_t at, std::uint64_t size) const noexcept {
        if (size == 0u) {
            return false;
        }
        const std::uint64_t end = clamp_end(at, size);
        const auto it = first_ending_after(at);
        return it != pieces_.end() && it->offset < end;
    }

    // `window` holds the file's bytes from offset `at`. Copies every range byte that
    // falls inside it over the stock byte. Returns how many bytes were replaced.
    std::uint64_t splice(std::uint64_t at, std::span<std::uint8_t> window) const noexcept {
        if (window.empty()) {
            return 0u;
        }
        const std::uint64_t end = clamp_end(at, window.size());
        std::uint64_t changed = 0u;
        for (auto it = first_ending_after(at); it != pieces_.end() && it->offset < end; ++it) {
            const std::uint64_t from = std::max(it->offset, at);
            const std::uint64_t to = std::min(it->end(), end);
            std::memcpy(window.data() + static_cast<std::size_t>(from - at),
                        it->bytes->data() + static_cast<std::size_t>(it->bytes_at + (from - it->offset)),
                        static_cast<std::size_t>(to - from));
            changed += to - from;
        }
        return changed;
    }

private:
    static std::uint64_t clamp_end(std::uint64_t at, std::uint64_t size) noexcept {
        return at > std::numeric_limits<std::uint64_t>::max() - size ? std::numeric_limits<std::uint64_t>::max()
                                                                       : at + size;
    }

    [[nodiscard]] std::vector<Piece>::const_iterator first_ending_after(std::uint64_t at) const noexcept {
        return std::upper_bound(pieces_.begin(), pieces_.end(), at,
                                [](std::uint64_t value, const Piece& p) { return value < p.end(); });
    }

    std::vector<Piece> pieces_;
};

// ---- snapshot and loader -------------------------------------------------------------------

struct TitleFile {
    std::string rel;              // as first declared, `/` separators
    std::vector<Layer> layers;    // as loaded, lowest priority first; `ranges` is built from them
    std::string key;              // fold_key(rel)
    std::wstring open_suffix;     // `\` + rel, folded as fold_open_path() folds
    std::filesystem::path path;   // title root / rel
    std::wstring open_full;       // path, folded
    std::uint64_t size = 0u;      // size when the ranges were loaded
    RangeSet ranges;
};

// Whether a DirectStorage request of a ranged file can be answered from memory. The
// ranges lie over the bytes on disk, so a zlib request gets its changed source bytes
// still compressed and is inflated as before. Another request whose sizes differ is
// packed in a way that is not known here, and is left alone.
[[nodiscard]] constexpr bool ds_request_servable(bool zlib, std::uint32_t source_size,
                                                 std::uint32_t destination_size) noexcept {
    return zlib || source_size == destination_size;
}

// Whether `opened` is `file` seen from the root of a drive: `G:\x64\a.rpf` for
// `x64/a.rpf`, not `G:\update\x64\a.rpf`, which match_open_path() accepts too.
[[nodiscard]] inline bool at_drive_root(std::wstring_view opened, const TitleFile& file) {
    const std::wstring folded = fold_open_path(opened);
    return !file.open_suffix.empty() && folded.size() == file.open_suffix.size() + 2u && folded[1] == L':' &&
           folded.compare(2u, std::wstring::npos, file.open_suffix) == 0;
}

// The path the stock bytes of `file` are read from when the title opened it as
// `opened`: that path, unless nothing is there and it is `file` at the root of a
// drive. Some runners show the title its folder as a drive of their own (`G:\`) that
// Windows does not know; the title file the ranges were checked against at load is
// read then.
template <typename Missing>
[[nodiscard]] std::wstring stock_read_path(const std::wstring& opened, const TitleFile& file, Missing&& missing) {
    return !file.path.empty() && at_drive_root(opened, file) && missing(opened) ? file.path.wstring() : opened;
}

// Whether stock bytes chosen earlier, from `stock`, still go with `file`, the file
// `opened` matches now: a Rescan can change that match while the file stays open.
[[nodiscard]] inline bool stock_path_holds(const std::wstring& opened, const std::wstring& stock,
                                           const TitleFile& file) {
    return stock == opened || at_drive_root(opened, file);
}

struct Origin {
    std::string package;
    std::size_t index = 0u;
    std::string data;
};

struct Snapshot {
    std::vector<TitleFile> files;
    std::vector<Origin> origins;
    std::uint64_t bytes = 0u;
    // Folded folder paths ending in `\` (mods/, packages/): a file opened below one of
    // them is a whole-file override or a mod's own file, never a title file.
    std::vector<std::wstring> excluded;

    [[nodiscard]] bool empty() const noexcept { return files.empty(); }

    [[nodiscard]] const TitleFile* find_key(std::string_view key) const noexcept {
        for (const TitleFile& f : files) {
            if (f.key == key) {
                return &f;
            }
        }
        return nullptr;
    }

    // The title file a path the game opens refers to: the same full path, or one that
    // ends in `\<title-relative path>` (the longest such path wins), or nullptr.
    [[nodiscard]] const TitleFile* match_open_path(std::wstring_view opened) const {
        const std::wstring folded = fold_open_path(opened);
        for (const std::wstring& prefix : excluded) {
            if (!prefix.empty() && folded.rfind(prefix, 0) == 0u) {
                return nullptr;
            }
        }
        const TitleFile* best = nullptr;
        for (const TitleFile& f : files) {
            if (!f.open_full.empty() && folded == f.open_full) {
                return &f;
            }
            if (folded.size() >= f.open_suffix.size() &&
                folded.compare(folded.size() - f.open_suffix.size(), f.open_suffix.size(), f.open_suffix) == 0 &&
                (best == nullptr || f.open_suffix.size() > best->open_suffix.size())) {
                best = &f;
            }
        }
        return best;
    }

    [[nodiscard]] std::string describe(std::uint32_t origin) const {
        if (origin >= origins.size()) {
            return "?";
        }
        const Origin& o = origins[origin];
        return o.package + " ranges[" + std::to_string(o.index) + "] (" + o.data + ")";
    }
};

// `ranges/` of one active package, in package order `(load_order, id)`.
struct PackageRanges {
    std::string id;
    std::filesystem::path dir;
};

struct LoadReport {
    std::size_t manifests = 0u;
    std::size_t bad_manifests = 0u;
    std::size_t loaded = 0u;
    std::size_t skipped = 0u;
    std::size_t overlaps = 0u;
    std::size_t files = 0u;
    std::uint64_t bytes = 0u;
    std::vector<std::string> messages;
    std::size_t dropped_messages = 0u;

    void note(std::string message) {
        if (messages.size() < kMaxMessages) {
            messages.push_back(std::move(message));
        } else {
            ++dropped_messages;
        }
    }
};

namespace detail {

using package_paths::contained_data_file;
using package_paths::path_utf8;
using package_paths::utf8_path;

inline std::wstring folded_wide(const std::filesystem::path& p) {
    try {
        return fold_open_path(p.wstring());
    } catch (...) {
        return {};
    }
}

// A regular file that is not a symbolic link, and its size.
[[nodiscard]] inline bool plain_file(const std::filesystem::path& p, std::uint64_t& size, bool allow_link) {
    std::error_code ec;
    const auto st = std::filesystem::symlink_status(p, ec);
    if (ec || (!allow_link && std::filesystem::is_symlink(st))) {
        return false;
    }
    if (!std::filesystem::is_regular_file(p, ec) || ec) {
        return false;
    }
    const auto n = std::filesystem::file_size(p, ec);
    if (ec) {
        return false;
    }
    size = static_cast<std::uint64_t>(n);
    return true;
}

[[nodiscard]] inline bool read_at(const std::filesystem::path& p, std::uint64_t offset, std::size_t size,
                                  std::vector<std::uint8_t>& out) {
    out.assign(size, 0u);
    std::ifstream in(p, std::ios::binary);
    if (!in.is_open()) {
        return false;
    }
    if (offset > static_cast<std::uint64_t>(std::numeric_limits<std::streamoff>::max())) {
        return false;
    }
    in.seekg(static_cast<std::streamoff>(offset), std::ios::beg);
    if (!in) {
        return false;
    }
    if (size > 0u) {
        in.read(reinterpret_cast<char*>(out.data()), static_cast<std::streamsize>(size));
        if (in.gcount() != static_cast<std::streamsize>(size)) {
            return false;
        }
    }
    return true;
}

}  // namespace detail

// Reads `ranges/ranges.json` of every package in `packages` (package order, lowest
// first) and builds the snapshot. Never writes. A manifest that does not parse is
// skipped whole; a range whose title file is missing, too short, or holds other
// bytes than `expect`/`expect_sha256` say is skipped alone. Each skip is one message.
//
// `exclude` names folders whose files are never title files (the `mods/` and
// `packages/` roots), so a loose whole-file override that ends in the same relative
// path is read as it is.
[[nodiscard]] inline std::shared_ptr<const Snapshot> load(const std::vector<PackageRanges>& packages,
                                                          const std::filesystem::path& title_root,
                                                          LoadReport& report,
                                                          const std::vector<std::filesystem::path>& exclude = {}) {
    auto snap = std::make_shared<Snapshot>();
    for (const std::filesystem::path& dir : exclude) {
        std::wstring folded = detail::folded_wide(dir);
        if (folded.empty()) {
            continue;
        }
        if (folded.back() != L'\\') {
            folded.push_back(L'\\');
        }
        snap->excluded.push_back(std::move(folded));
    }
    std::vector<Overlap> overlaps;
    for (const PackageRanges& pkg : packages) {
        const std::filesystem::path manifest = pkg.dir / kManifestName;
        std::uint64_t manifest_size = 0u;
        if (!detail::plain_file(manifest, manifest_size, false)) {
            std::error_code ec;
            if (std::filesystem::exists(manifest, ec)) {
                ++report.bad_manifests;
                report.note(pkg.id + ": ranges/ranges.json is not a plain file; skipped");
            }
            continue;
        }
        ++report.manifests;
        if (manifest_size > kMaxManifestBytes) {
            ++report.bad_manifests;
            report.note(pkg.id + ": ranges/ranges.json is larger than 1 MiB; skipped");
            continue;
        }
        std::vector<std::uint8_t> raw;
        if (!detail::read_at(manifest, 0u, static_cast<std::size_t>(manifest_size), raw)) {
            ++report.bad_manifests;
            report.note(pkg.id + ": ranges/ranges.json could not be read; skipped");
            continue;
        }
        const ParseResult parsed =
            parse_manifest(std::string_view(reinterpret_cast<const char*>(raw.data()), raw.size()));
        if (!parsed.ok) {
            ++report.bad_manifests;
            report.note(pkg.id + ": ranges/ranges.json: " + parsed.error);
            continue;
        }
        for (const RangeDecl& decl : parsed.ranges) {
            const std::string where = pkg.id + " ranges[" + std::to_string(decl.index) + "] " + decl.file + ": ";
            const auto skip = [&](const std::string& why) {
                ++report.skipped;
                report.note(where + why + "; skipped");
            };
            try {
                if (title_root.empty()) {
                    skip("no game folder found");
                    continue;
                }
                std::uint64_t data_size = 0u;
                const std::filesystem::path data_path = pkg.dir / detail::utf8_path(decl.data);
                if (!detail::contained_data_file(pkg.dir, decl.data, data_path) ||
                    !detail::plain_file(data_path, data_size, false)) {
                    skip("data file " + decl.data + " is missing, not a plain file, or reached through a link");
                    continue;
                }
                if (data_size == 0u || data_size > kMaxRangeBytes) {
                    skip("data file " + decl.data + " is empty or larger than 64 MiB");
                    continue;
                }
                if (report.bytes + data_size > kMaxTotalBytes) {
                    skip("range budget (512 MiB) full");
                    continue;
                }
                const std::filesystem::path title_path = title_root / detail::utf8_path(decl.file);
                std::uint64_t title_size = 0u;
                if (!detail::plain_file(title_path, title_size, true)) {
                    skip("title file not found");
                    continue;
                }
                if (decl.offset > title_size || data_size > title_size - decl.offset) {
                    skip("offset " + std::to_string(decl.offset) + " + " + std::to_string(data_size) +
                         " bytes runs past the end of the title file (" + std::to_string(title_size) + " bytes)");
                    continue;
                }
                if (!decl.expect.empty() && decl.expect.size() != data_size) {
                    skip("expect has " + std::to_string(decl.expect.size()) + " bytes, the data file " +
                         std::to_string(data_size));
                    continue;
                }
                if (!decl.expect.empty() || decl.has_expect_sha256) {
                    std::vector<std::uint8_t> stock;
                    if (!detail::read_at(title_path, decl.offset, static_cast<std::size_t>(data_size), stock)) {
                        skip("stock bytes could not be read");
                        continue;
                    }
                    if (!stock_matches(decl, stock)) {
                        skip("the title file differs from what the range expects (sha256 of the stock range " +
                             to_hex(sha256(stock)) + ")");
                        continue;
                    }
                }
                auto bytes = std::make_shared<std::vector<std::uint8_t>>();
                if (!detail::read_at(data_path, 0u, static_cast<std::size_t>(data_size), *bytes)) {
                    skip("data file " + decl.data + " could not be read");
                    continue;
                }
                const std::string key = fold_key(decl.file);
                TitleFile* file = nullptr;
                for (TitleFile& f : snap->files) {
                    if (f.key == key) {
                        file = &f;
                        break;
                    }
                }
                if (file == nullptr) {
                    TitleFile f;
                    f.rel = decl.file;
                    f.key = key;
                    f.path = title_path;
                    f.open_full = detail::folded_wide(title_path);
                    f.open_suffix = L"\\" + detail::folded_wide(detail::utf8_path(decl.file));
                    f.size = title_size;
                    snap->files.push_back(std::move(f));
                    file = &snap->files.back();
                }
                const auto origin = static_cast<std::uint32_t>(snap->origins.size());
                snap->origins.push_back(Origin{pkg.id, decl.index, decl.data});
                file->layers.push_back(Layer{decl.offset, std::move(bytes), origin});
                report.bytes += data_size;
                ++report.loaded;
            } catch (const std::exception& ex) {
                skip(std::string("could not be loaded (") + ex.what() + ")");
            }
        }
    }
    for (TitleFile& file : snap->files) {
        overlaps.clear();
        file.ranges.build(file.layers, &overlaps);
        file.layers.clear();
        file.layers.shrink_to_fit();
        for (const Overlap& o : overlaps) {
            ++report.overlaps;
            report.note(file.rel + " bytes " + std::to_string(o.offset) + "-" + std::to_string(o.offset + o.size) +
                        ": " + snap->describe(o.later) + " wins over " + snap->describe(o.earlier));
        }
    }
    std::sort(snap->files.begin(), snap->files.end(),
              [](const TitleFile& a, const TitleFile& b) { return a.key < b.key; });
    snap->bytes = report.bytes;
    report.files = snap->files.size();
    return snap;
}

// One summary line, as `vise.log` shows it.
[[nodiscard]] inline std::string format_summary(const LoadReport& report, std::string_view label) {
    std::string line = "[vise-vfs] byte ranges (" + std::string(label) + "): " + std::to_string(report.loaded) +
                       " loaded, " + std::to_string(report.skipped) + " skipped, " +
                       std::to_string(report.overlaps) + " overlap(s), " + std::to_string(report.files) +
                       " title file(s), " + std::to_string(report.bytes) + " bytes from " +
                       std::to_string(report.manifests) + " manifest(s)";
    if (report.bad_manifests > 0u) {
        line += ", " + std::to_string(report.bad_manifests) + " manifest(s) rejected";
    }
    return line;
}

}  // namespace vise_vfs::byte_ranges
