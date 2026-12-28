#pragma once

#include "planner.hpp"

#include <algorithm>
#include <cstdint>
#include <cstring>
#include <span>
#include <string>
#include <utility>
#include <vector>

namespace vise_textures {

// A planned pool as one file: what a reader of the stock .ttpf has to see so that it
// finds the replaced textures by itself. It is the stock file but for three places:
//
//   - the start: the RDS5 header with the longer chunk table and the 16 bytes after it.
//     A longer table can reach into the stock directory's place. Nobody reads the
//     directory there: the table's first word says where it is, and it has not moved.
//     So a read that starts before the directory gets the table, any other one what
//     the file has.
//   - the records: the replaced textures' point to their new data
//   - the end: the new data follows the stock file
//
// Adding textures needs a longer directory, which has no room in such a file.
class PoolFileView {
public:
    // Empty on success, otherwise why the plan cannot be shown as a file.
    static std::string make(PoolPlan plan, PoolFileView& out) {
        if (plan.added != 0u) {
            return "it adds textures";
        }
        if (plan.new_chunks.size() < 3u || plan.new_chunks.size() > 0xFFFFFFFFu ||
            plan.etpf > plan.file_size || plan.records.size() > plan.file_size - plan.etpf) {
            return "its plan does not fit the file";
        }
        std::vector<std::uint8_t> start(16u + plan.new_chunks.size() * 8u + plan.after_chunks.size());
        const auto count = static_cast<std::uint32_t>(plan.new_chunks.size());
        const std::uint64_t size_word = (plan.size_word & ~0x00FFFFFFFFFFFFFFull) | plan.new_virtual_size;
        std::memcpy(start.data(), "RDS5", 4u);
        std::memcpy(start.data() + 4u, &count, 4u);
        std::memcpy(start.data() + 8u, &size_word, 8u);
        std::memcpy(start.data() + 16u, plan.new_chunks.data(), plan.new_chunks.size() * 8u);
        std::memcpy(start.data() + 16u + plan.new_chunks.size() * 8u, plan.after_chunks.data(),
                    plan.after_chunks.size());
        out.start_ = std::move(start);
        out.plan_ = std::move(plan);
        return {};
    }

    [[nodiscard]] const PoolPlan& plan() const noexcept { return plan_; }
    [[nodiscard]] std::uint64_t stock_size() const noexcept { return plan_.file_size; }
    [[nodiscard]] std::uint64_t size() const noexcept { return plan_.file_size + plan_.region.size(); }

    // Whether [at, at + bytes) differs from the stock file, or lies behind its end.
    [[nodiscard]] bool changes(std::uint64_t at, std::uint64_t bytes) const noexcept {
        if (bytes == 0u) {
            return false;
        }
        return at < plan_.etpf || bytes > stock_size() - (std::min)(at, stock_size()) ||
               overlaps(at, bytes, records_at(), plan_.records.size());
    }

    // Puts the changed bytes over the stock ones in `out`, which starts at `at`. The
    // caller has read whatever part of it the stock file has. Returns how many bytes of
    // `out` the file has.
    std::uint64_t apply(std::uint64_t at, std::span<std::uint8_t> out) const noexcept {
        if (at >= size()) {
            return 0u;
        }
        const std::uint64_t bytes = (std::min<std::uint64_t>)(out.size(), size() - at);
        put(at, out.first(static_cast<std::size_t>(bytes)), records_at(), plan_.records);
        put(at, out.first(static_cast<std::size_t>(bytes)), stock_size(), plan_.region);
        if (at < plan_.etpf) {
            put(at, out.first(static_cast<std::size_t>(bytes)), 0u, start_);
        }
        return bytes;
    }

    [[nodiscard]] bool has_new_data(std::uint64_t at, std::uint64_t bytes) const noexcept {
        return overlaps(at, bytes, stock_size(), plan_.region.size());
    }

private:
    [[nodiscard]] std::uint64_t records_at() const noexcept { return plan_.etpf + 16u; }

    static bool overlaps(std::uint64_t a, std::uint64_t a_bytes, std::uint64_t b,
                         std::uint64_t b_bytes) noexcept {
        return a < b ? b - a < a_bytes && b_bytes != 0u : a - b < b_bytes && a_bytes != 0u;
    }

    static void put(std::uint64_t at, std::span<std::uint8_t> out, std::uint64_t from,
                    std::span<const std::uint8_t> bytes) noexcept {
        if (!overlaps(at, out.size(), from, bytes.size())) {
            return;
        }
        const std::uint64_t begin = (std::max)(at, from);
        const std::uint64_t end = (std::min)(at + out.size(), from + bytes.size());
        std::memcpy(out.data() + (begin - at), bytes.data() + (begin - from),
                    static_cast<std::size_t>(end - begin));
    }

    PoolPlan plan_;
    std::vector<std::uint8_t> start_;
};

}  // namespace vise_textures
