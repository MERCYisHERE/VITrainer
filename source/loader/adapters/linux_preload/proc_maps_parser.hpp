#pragma once

#include <vise/process_scanner.hpp>
#include <vise/profile.hpp>

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace vise::linux_preload {

struct ProcMapEntry {
    uint64_t start = 0;
    uint64_t end = 0;
    bool readable = false;
    bool writable = false;
    bool executable = false;
    bool is_private = false;
    uint64_t offset = 0;
    uint32_t dev_major = 0;
    uint32_t dev_minor = 0;
    uint64_t inode = 0;
    std::string pathname;

    uint64_t size() const noexcept
    {
        return (end > start) ? (end - start) : 0u;
    }

    bool is_anonymous() const noexcept
    {
        return pathname.empty();
    }

    bool contains(uint64_t address, uint64_t length = 1u) const noexcept
    {
        if (length == 0u || end <= start)
            return false;
        if (address < start || address >= end)
            return false;
        return length <= (end - address);
    }
};

// Callback used to safely copy `length` bytes from `address` into `out`.
// Returns true iff all `length` bytes were successfully read.
using MemoryReaderFn = bool (*)(uint64_t address,
                                std::byte* out,
                                std::size_t length,
                                void* user) noexcept;

// Parses a single line from `/proc/<pid>/maps`.
// Returns std::nullopt on empty or malformed lines.
std::optional<ProcMapEntry> parse_proc_maps_line(std::string_view line);

// Parses the full text of `/proc/<pid>/maps`, ignoring empty or invalid lines.
std::vector<ProcMapEntry> parse_proc_maps(std::string_view maps_text);

// Returns true iff the entire byte range [address, address + length) is covered
// by readable and executable (`r-xp` / `rwxp`) mappings in `maps`.
bool is_range_executable(const std::vector<ProcMapEntry>& maps,
                         uint64_t address,
                         uint64_t length) noexcept;

// Returns true iff at least one executable mapping in `maps` overlaps
// [image_base, image_base + image_size).
bool has_executable_mapping_in_range(const std::vector<ProcMapEntry>& maps,
                                     uint64_t image_base,
                                     uint64_t image_size) noexcept;

// Scans parsed `/proc/self/maps` entries for a mapped PE64 image matching `profile`.
// Rejects non-executable heap/staging buffers (`rw-p`) and verifies SizeOfImage,
// COFF TimeDateStamp, executable code coverage, and optional script_tick prologue bytes.
std::optional<vise::core::MappedImageMatch> find_mapped_pe_in_maps(
    const std::vector<ProcMapEntry>& maps,
    const vise::core::Profile& profile,
    MemoryReaderFn reader,
    void* reader_user = nullptr) noexcept;

// Reads `/proc/self/maps` into `out_text` on Linux. Returns false on non-Linux hosts.
bool read_proc_self_maps(std::string& out_text);

// Live Linux helper: reads `/proc/self/maps` and scans the current process address space
// using safe memory reads (`process_vm_readv` on Linux). Returns std::nullopt on non-Linux.
std::optional<vise::core::MappedImageMatch> find_live_mapped_pe_for_profile(
    const vise::core::Profile& profile) noexcept;

} // namespace vise::linux_preload
