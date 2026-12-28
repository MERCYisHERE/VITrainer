#pragma once

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include <array>
#include <atomic>
#include <cstdint>

namespace vise::core {

// VirtualQuery that remembers readable regions for half a second.
//
// Windows measures the whole region an address is in, which inside the game's image and heaps walks
// gigabytes of page tables while holding the address space lock. The entity lists used to ask that for
// every ped, vehicle and object a mod looked at, and one mod scanning peds took most of every frame.
//
// Only for "is this address the game's code", which nothing reads through. A check made right before a read
// uses query_page_now below: the game's runner sees a fault before invoke_guarded does. Never use it to
// decide how to patch or restore memory. Unreadable memory is not remembered, so a new commit is seen at
// once. Writable pages of a loaded image are not either: that may be code a mod is patching this instant.
inline SIZE_T query_region_cached(const void* address, MEMORY_BASIC_INFORMATION& out) noexcept
{
    struct Slot {
        MEMORY_BASIC_INFORMATION region{};
        ULONGLONG until = 0u;
        uint64_t used = 0u;
    };
    constexpr ULONGLONG kKeepMs = 500u;
    static std::array<Slot, 48> slots{};
    static uint64_t turn = 0u;
    static std::atomic_flag busy = ATOMIC_FLAG_INIT;

    const auto addr = reinterpret_cast<uintptr_t>(address);
    const ULONGLONG now = ::GetTickCount64();
    // A thread that finds the slots in use asks Windows instead of waiting.
    if (!busy.test_and_set(std::memory_order_acquire)) {
        for (Slot& slot : slots) {
            if (addr - reinterpret_cast<uintptr_t>(slot.region.BaseAddress) < slot.region.RegionSize &&
                now < slot.until) {
                out = slot.region;
                slot.used = ++turn;
                busy.clear(std::memory_order_release);
                return sizeof(out);
            }
        }
        busy.clear(std::memory_order_release);
    }

    const SIZE_T got = ::VirtualQuery(address, &out, sizeof(out));
    constexpr DWORD kReadMask = PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READ |
                                PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    const bool readable = got == sizeof(out) && out.State == MEM_COMMIT &&
                          (out.Protect & (PAGE_GUARD | PAGE_NOACCESS)) == 0u &&
                          (out.Protect & kReadMask) != 0u;
    const bool maybe_patching =
        out.Type == MEM_IMAGE && (out.Protect & (PAGE_READWRITE | PAGE_WRITECOPY)) != 0u;
    if (readable && !maybe_patching && !busy.test_and_set(std::memory_order_acquire)) {
        Slot* oldest = &slots[0];
        for (Slot& slot : slots) {
            if (slot.used < oldest->used)
                oldest = &slot;
        }
        oldest->region = out;
        oldest->until = now + kKeepMs;
        oldest->used = ++turn;
        busy.clear(std::memory_order_release);
    }
    return got;
}

// The state of one page right now. A one-byte copy by the system fails quietly on unreadable memory and does
// not measure the region, so `out` covers only the page. Anything it cannot copy gets VirtualQuery's answer.
inline SIZE_T query_page_now(const void* address, MEMORY_BASIC_INFORMATION& out) noexcept
{
    // Wine's copy succeeds on pages that cannot be read.
    static const bool on_windows = [] {
        const HMODULE ntdll = ::GetModuleHandleW(L"ntdll.dll");
        return ntdll != nullptr && ::GetProcAddress(ntdll, "wine_get_version") == nullptr;
    }();
    uint8_t byte = 0u;
    SIZE_T copied = 0u;
    if (on_windows && ::ReadProcessMemory(::GetCurrentProcess(), address, &byte, 1u, &copied) &&
        copied == 1u) {
        out = {};
        out.BaseAddress = reinterpret_cast<void*>(reinterpret_cast<uintptr_t>(address) & ~uintptr_t{0xFFFu});
        out.RegionSize = 0x1000u;
        out.State = MEM_COMMIT;
        out.Protect = PAGE_READWRITE;
        return sizeof(out);
    }
    return ::VirtualQuery(address, &out, sizeof(out));
}

} // namespace vise::core
#endif
