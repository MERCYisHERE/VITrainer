#pragma once

#include <cstdint>
#include <future>
#include <unordered_map>
#include <vector>

namespace vise::compat {

// An absent key means unknown. An explicit empty model list means universal.
using PartCatalog = std::unordered_map<uint32_t, std::vector<uint64_t>>;
PartCatalog read_part_catalog(uint32_t build) noexcept;

} // namespace vise::compat
