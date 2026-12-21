#pragma once

#include <cstddef>
#include <cstdint>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#endif

namespace vise::core {

struct ScriptProgramInfo {
    bool loaded = false;
    bool first_entry_valid = false;
    uint32_t script_hash = 0;
    uint32_t entry_count = 0;
    uint32_t first_entry_hash = 0;
    uint32_t first_entry_pc = 0;
    uint32_t first_entry_arg_count = 0;
};

#if defined(_WIN32) && defined(_MSC_VER)
// Sorted table of loaded programs in the 1.0.2.1 image.
inline constexpr uintptr_t kLoadedScrProgramsArrayRva = 0x0AB76980u;
inline constexpr uintptr_t kLoadedScrProgramsCountRva = 0x0AB76988u;

[[nodiscard]] inline bool script_program_readable(uintptr_t addr, size_t len) noexcept {
    if (addr < 0x10000u || len == 0u) {
        return false;
    }
    MEMORY_BASIC_INFORMATION mbi{};
    if (VirtualQuery(reinterpret_cast<const void*>(addr), &mbi, sizeof(mbi)) == 0) {
        return false;
    }
    if (mbi.State != MEM_COMMIT) {
        return false;
    }
    const DWORD prot = mbi.Protect & 0xFFu;
    const bool readable =
        prot == PAGE_READONLY || prot == PAGE_READWRITE ||
        prot == PAGE_WRITECOPY || prot == PAGE_EXECUTE_READ ||
        prot == PAGE_EXECUTE_READWRITE || prot == PAGE_EXECUTE_WRITECOPY;
    if (!readable || (mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0u) {
        return false;
    }
    const uintptr_t region_end = reinterpret_cast<uintptr_t>(mbi.BaseAddress) + mbi.RegionSize;
    return addr < region_end && len <= region_end - addr;
}

struct LoadedProgramSlot {
    uint32_t hash;
    uint32_t pad;
    uintptr_t program_ptr;
};
static_assert(sizeof(LoadedProgramSlot) == 16u);

struct ProgramEntryRecord {
    uint32_t hash;
    uint32_t pc;
    uint32_t arg_count;
};
static_assert(sizeof(ProgramEntryRecord) == 12u);

inline bool inspect_loaded_program_1021(uintptr_t base, uint32_t script_hash, ScriptProgramInfo& out_info) noexcept {
    out_info = {};
    if (base == 0u || script_hash == 0u) {
        return false;
    }
    __try {
        const uintptr_t table_ptr_addr = base + kLoadedScrProgramsArrayRva;
        const uintptr_t count_addr = base + kLoadedScrProgramsCountRva;
        if (!script_program_readable(table_ptr_addr, sizeof(uintptr_t)) ||
            !script_program_readable(count_addr, sizeof(uint16_t))) {
            return false;
        }
        const uintptr_t table_ptr = *reinterpret_cast<const uintptr_t*>(table_ptr_addr);
        const uint16_t count = *reinterpret_cast<const uint16_t*>(count_addr);
        if (table_ptr == 0u || count == 0u || count > 4096u) {
            return false;
        }
        if (!script_program_readable(table_ptr, static_cast<size_t>(count) * sizeof(LoadedProgramSlot))) {
            return false;
        }
        const auto* slots = reinterpret_cast<const LoadedProgramSlot*>(table_ptr);
        uint32_t lo = 0u;
        uint32_t hi = count;
        uintptr_t prog = 0u;
        while (lo < hi) {
            const uint32_t mid = lo + ((hi - lo) >> 1u);
            const uint32_t h = slots[mid].hash;
            if (h == script_hash) {
                prog = slots[mid].program_ptr;
                break;
            }
            if (h < script_hash) {
                lo = mid + 1u;
            } else {
                hi = mid;
            }
        }
        if (prog == 0u || !script_program_readable(prog, 0x108u)) {
            return false;
        }
        const uint32_t hdr_hash = *reinterpret_cast<const uint32_t*>(prog + 0x10u);
        if (hdr_hash != script_hash) {
            return false;
        }
        const uint32_t entry_count = *reinterpret_cast<const uint32_t*>(prog + 0xC8u);
        const uintptr_t entry_table = *reinterpret_cast<const uintptr_t*>(prog + 0x100u);
        out_info.loaded = true;
        out_info.script_hash = hdr_hash;
        out_info.entry_count = entry_count;
        if (entry_count > 0u && entry_count <= 4096u &&
            entry_table != 0u && script_program_readable(entry_table, sizeof(ProgramEntryRecord))) {
            const auto* first = reinterpret_cast<const ProgramEntryRecord*>(entry_table);
            out_info.first_entry_valid = true;
            out_info.first_entry_hash = first->hash;
            out_info.first_entry_pc = first->pc;
            out_info.first_entry_arg_count = first->arg_count;
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        out_info = {};
        return false;
    }
}
#else
inline bool inspect_loaded_program_1021(uintptr_t, uint32_t, ScriptProgramInfo& out) noexcept {
    out = {};
    return false;
}
#endif

} // namespace vise::core
