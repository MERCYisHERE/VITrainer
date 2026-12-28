#ifndef _WIN32
#error "early_hook_fixture.cpp is Windows-only"
#endif

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include <vise.hpp>

#include <atomic>
#include <cstdint>
#include <cstring>

namespace {

struct vise_early_hook_desc_v1 {
    uint32_t size;
    uint32_t flags;
    uint64_t target_rva;
    void* detour;
    void** original;
    const uint8_t* expected;
    uint32_t expected_len;
    uint32_t reserved;
};

using EarlyRegFn = int(VISE_CALL*)(const vise_early_hook_desc_v1*, uint32_t*);
using EarlyUnregFn = int(VISE_CALL*)(uint32_t);
using TargetFn = int64_t(int64_t);

constexpr uint64_t kEarlyFnARva = 0x1000u;
constexpr uint64_t kEarlyFnBRva = 0x1040u;
constexpr uint64_t kEarlyThunkRva = 0x1080u;

TargetFn* g_orig_a = nullptr;
TargetFn* g_orig_b = nullptr;
std::atomic<int> g_calls_a{0};
std::atomic<int> g_calls_b{0};

std::atomic<bool> g_early_ran{false};
std::atomic<bool> g_init_ran{false};
std::atomic<bool> g_init_before_early{false};
std::atomic<uint32_t> g_id_a{0u};
std::atomic<uint32_t> g_id_b{0u};
std::atomic<int> g_reg_a_status{-999};
std::atomic<int> g_reg_b_status{-999};
std::atomic<int> g_dup_status{-999};
std::atomic<int> g_mismatch_status{-999};
std::atomic<int> g_thunk_status{-999};

int64_t early_detour_a(int64_t x)
{
    g_calls_a.fetch_add(1, std::memory_order_relaxed);
    return g_orig_a(x) + 500;
}

int64_t early_detour_b(int64_t x)
{
    g_calls_b.fetch_add(1, std::memory_order_relaxed);
    return g_orig_b(x) + 700;
}

void* fn_to_void(TargetFn* fn) noexcept
{
    void* out = nullptr;
    std::memcpy(&out, &fn, sizeof(out));
    return out;
}

} // namespace

struct EarlyFixtureState {
    int early_ran;
    int init_ran;
    int init_before_early;
    uint32_t id_a;
    uint32_t id_b;
    int reg_a_status;
    int reg_b_status;
    int dup_status;
    int mismatch_status;
    int thunk_status;
    int calls_a;
    int calls_b;
};

VISE_PLUGIN_START_EARLY(const vise_target_image_info_v1* image)
{
    g_init_before_early.store(g_init_ran.load(std::memory_order_acquire), std::memory_order_release);
    HMODULE core = GetModuleHandleW(L"vise_core.dll");
    if (!core || !image || image->base_address == 0u) {
        g_early_ran.store(true, std::memory_order_release);
        return;
    }
    const auto reg_fn = reinterpret_cast<EarlyRegFn>(
        reinterpret_cast<void*>(GetProcAddress(core, "vise_core_early_register_hook_v1")));
    if (!reg_fn) {
        g_early_ran.store(true, std::memory_order_release);
        return;
    }

    const auto* base = reinterpret_cast<const uint8_t*>(static_cast<uintptr_t>(image->base_address));

    // 1. Register hook A with 16 expected bytes.
    vise_early_hook_desc_v1 desc_a{};
    desc_a.size = sizeof(desc_a);
    desc_a.target_rva = kEarlyFnARva;
    desc_a.detour = fn_to_void(&early_detour_a);
    desc_a.original = reinterpret_cast<void**>(&g_orig_a);
    desc_a.expected = base + kEarlyFnARva;
    desc_a.expected_len = 16u;
    uint32_t id_a = 0u;
    g_reg_a_status.store(reg_fn(&desc_a, &id_a), std::memory_order_release);
    g_id_a.store(id_a, std::memory_order_release);

    // 2. Duplicate RVA must fail with VISE_ERR_ALREADY_REGISTERED.
    vise_early_hook_desc_v1 dup{};
    dup.size = sizeof(dup);
    dup.target_rva = kEarlyFnARva;
    dup.detour = fn_to_void(&early_detour_b);
    uint32_t dup_id = 99u;
    g_dup_status.store(reg_fn(&dup, &dup_id), std::memory_order_release);

    // 3. Mismatched expected bytes on fn B must fail with VISE_ERR_NOT_FOUND.
    uint8_t wrong_b[16]{};
    std::memcpy(wrong_b, base + kEarlyFnBRva, sizeof(wrong_b));
    wrong_b[2] ^= 0x01u;
    vise_early_hook_desc_v1 mis{};
    mis.size = sizeof(mis);
    mis.target_rva = kEarlyFnBRva;
    mis.detour = fn_to_void(&early_detour_b);
    mis.expected = wrong_b;
    mis.expected_len = sizeof(wrong_b);
    uint32_t mis_id = 99u;
    g_mismatch_status.store(reg_fn(&mis, &mis_id), std::memory_order_release);

    // 4. E9 thunk must fail with VISE_ERR_NOT_SUPPORTED.
    vise_early_hook_desc_v1 thunk{};
    thunk.size = sizeof(thunk);
    thunk.target_rva = kEarlyThunkRva;
    thunk.detour = fn_to_void(&early_detour_b);
    uint32_t thunk_id = 99u;
    g_thunk_status.store(reg_fn(&thunk, &thunk_id), std::memory_order_release);

    // 5. Register hook B cleanly (left installed for shutdown cleanup verification).
    vise_early_hook_desc_v1 desc_b{};
    desc_b.size = sizeof(desc_b);
    desc_b.target_rva = kEarlyFnBRva;
    desc_b.detour = fn_to_void(&early_detour_b);
    desc_b.original = reinterpret_cast<void**>(&g_orig_b);
    uint32_t id_b = 0u;
    g_reg_b_status.store(reg_fn(&desc_b, &id_b), std::memory_order_release);
    g_id_b.store(id_b, std::memory_order_release);

    g_early_ran.store(true, std::memory_order_release);
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1* /*host*/, vise_plugin_info_v1* info)
{
    g_init_ran.store(true, std::memory_order_release);
    return vise::fill_info(info, "early-hook-fixture", "1.0.0", "VISE");
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* /*host*/)
{
}

extern "C" {

VISE_PLUGIN_EXPORT void VISE_CALL early_fixture_get_state(EarlyFixtureState* out)
{
    if (!out)
        return;
    out->early_ran = g_early_ran.load(std::memory_order_acquire) ? 1 : 0;
    out->init_ran = g_init_ran.load(std::memory_order_acquire) ? 1 : 0;
    out->init_before_early = g_init_before_early.load(std::memory_order_acquire) ? 1 : 0;
    out->id_a = g_id_a.load(std::memory_order_acquire);
    out->id_b = g_id_b.load(std::memory_order_acquire);
    out->reg_a_status = g_reg_a_status.load(std::memory_order_acquire);
    out->reg_b_status = g_reg_b_status.load(std::memory_order_acquire);
    out->dup_status = g_dup_status.load(std::memory_order_acquire);
    out->mismatch_status = g_mismatch_status.load(std::memory_order_acquire);
    out->thunk_status = g_thunk_status.load(std::memory_order_acquire);
    out->calls_a = g_calls_a.load(std::memory_order_relaxed);
    out->calls_b = g_calls_b.load(std::memory_order_relaxed);
}

VISE_PLUGIN_EXPORT int VISE_CALL early_fixture_unregister_a(void)
{
    HMODULE core = GetModuleHandleW(L"vise_core.dll");
    if (!core)
        return VISE_ERR_UNAVAILABLE;
    const auto unreg_fn = reinterpret_cast<EarlyUnregFn>(
        reinterpret_cast<void*>(GetProcAddress(core, "vise_core_early_unregister_hook_v1")));
    if (!unreg_fn)
        return VISE_ERR_NOT_SUPPORTED;
    // Prevent tail-call optimization so _ReturnAddress() stays inside this module.
    const int status = unreg_fn(g_id_a.load(std::memory_order_acquire));
    g_reg_a_status.store(status, std::memory_order_release);
    return status;
}

} // extern "C"
