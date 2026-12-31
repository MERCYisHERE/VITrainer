#include "plugin/input_title.hpp"

#include <windows.h>

#include <atomic>
#include <cstddef>
#include <cstring>

#include "core/game_facts.hpp"
#include "core/pad_router.hpp"
#include "plugin/host_log.hpp"
#include "plugin/pad_shift.hpp"
#include "plugin/plugin_state.hpp"

namespace mt::plugin {
namespace {

// The public GameInput interfaces, by slot (GameInput.h, v0; the game links ordinal 1).
using CreateFn = HRESULT(WINAPI*)(void** service);
using CurrentReadingFn = HRESULT(WINAPI*)(void* service, std::uint32_t kind, void* device, void** reading);
using ReleaseFn = ULONG(WINAPI*)(void* self);
using GamepadStateFn = bool(WINAPI*)(void* reading, void* state);
constexpr std::size_t kReleaseSlot = 2;
constexpr std::size_t kCurrentReadingSlot = 4;
constexpr std::size_t kGamepadStateSlot = 22;
constexpr std::uint32_t kGamepadKind = 0x40000;

struct GamepadState {
    std::uint32_t buttons;
    float left_trigger, right_trigger;
    float left_x, left_y, right_x, right_y;
};
static_assert(sizeof(GamepadState) == 28);

// One hooked class of readings: its table and what its slot held before.
struct Hooked {
    std::atomic<void**> table{nullptr};
    std::atomic<GamepadStateFn> original{nullptr};
};
Hooked g_hooks[8];
std::atomic<bool> g_on{false};             // off: every reading passes untouched
std::atomic<std::uint64_t> g_read_ms{0};   // when a reading last came by
void* g_service = nullptr;                 // the title's IGameInput; kept
std::uint64_t g_next_probe = 0;
bool g_dead = false;                       // it isn't what it should be: left alone

constexpr std::uint64_t kProbeMs = 1000;
constexpr std::uint64_t kQuietMs = 100;

bool usable(const void* at, std::size_t len, bool code = false) {
    const auto p = reinterpret_cast<std::uintptr_t>(at);
    MEMORY_BASIC_INFORMATION mbi{};
    if (p < 0x10000 || VirtualQuery(at, &mbi, sizeof(mbi)) == 0 || mbi.State != MEM_COMMIT ||
        (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0)
        return false;
    constexpr DWORD kCode = PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    if (code && (mbi.Protect & kCode) == 0) return false;
    return reinterpret_cast<std::uintptr_t>(mbi.BaseAddress) + mbi.RegionSize - p >= len;
}

GamepadStateFn original_of(void** table) {
    for (const Hooked& h : g_hooks)
        if (h.table.load(std::memory_order_acquire) == table) return h.original.load(std::memory_order_relaxed);
    return nullptr;
}

bool WINAPI state_detour(void* reading, void* state) {
    const GamepadStateFn original = original_of(*static_cast<void***>(reading));
    if (original == nullptr || !original(reading, state)) return false;
    if (state == nullptr || !g_on.load(std::memory_order_acquire)) return true;
    auto* pad = static_cast<GamepadState*>(state);
    g_read_ms.store(now_ms(), std::memory_order_relaxed);
    const std::uint32_t had = title_to_pad(pad->buttons);
    const std::uint32_t gets = pad_from_title(had, pad->right_trigger);
    pad->buttons = (pad->buttons & ~pad_to_title(had & ~gets)) | pad_to_title(gets & ~had);
    return true;
}

// The game's GameInputCreate, from its import table (which the loader may have cleared from the
// header): the one descriptor of this build, checked field by field.
CreateFn title_create(std::uint64_t base, std::uint64_t size) {
    const auto* desc = reinterpret_cast<const IMAGE_IMPORT_DESCRIPTOR*>(base + game::kGameInputImport);
    if (!usable(desc, sizeof(*desc)) || desc->Name != game::kGameInputName ||
        desc->FirstThunk != game::kGameInputThunk || desc->OriginalFirstThunk != game::kGameInputNames)
        return nullptr;
    const auto* name = reinterpret_cast<const char*>(base + desc->Name);
    if (!usable(name, sizeof("GameInput.dll")) || std::memcmp(name, "GameInput.dll", sizeof("GameInput.dll")) != 0)
        return nullptr;
    const auto* slot = reinterpret_cast<const std::uintptr_t*>(base + desc->FirstThunk);
    if (!usable(slot, sizeof(*slot))) return nullptr;
    const std::uintptr_t fn = *slot;
    if ((fn >= base && fn < base + size) || !usable(reinterpret_cast<const void*>(fn), 1, true)) return nullptr;
    return reinterpret_cast<CreateFn>(fn);
}

bool hook_table(void** table) {
    void** slot = &table[kGamepadStateSlot];
    void* const current = *slot;
    if (current == reinterpret_cast<void*>(&state_detour)) return true;
    if (!usable(current, 1, true)) return false;
    for (Hooked& h : g_hooks) {
        if (h.table.load(std::memory_order_relaxed) != nullptr) continue;
        // A thread of the game's may be in the detour whenever: this module stays in memory.
        HMODULE kept = nullptr;
        if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                                reinterpret_cast<LPCWSTR>(&state_detour), &kept))
            return false;
        DWORD before = 0, ignored = 0;
        if (!VirtualProtect(slot, sizeof(void*), PAGE_READWRITE, &before)) return false;
        h.original.store(reinterpret_cast<GamepadStateFn>(current), std::memory_order_relaxed);
        h.table.store(table, std::memory_order_release);
        const bool ours =
            InterlockedCompareExchangePointer(slot, reinterpret_cast<void*>(&state_detour), current) == current;
        VirtualProtect(slot, sizeof(void*), before, &ignored);
        if (!ours) h.table.store(nullptr, std::memory_order_release);
        return ours;
    }
    return false;
}

// Asks for the pad's reading now. Hooks its class if that is new; with `deliver`, runs it through
// the detour. Returns whether its class is hooked.
bool probe(bool deliver) {
    void** const service = *static_cast<void***>(g_service);
    if (!usable(service, sizeof(void*) * (kCurrentReadingSlot + 1))) {
        g_dead = true;
        return false;
    }
    void* reading = nullptr;
    const auto current = reinterpret_cast<CurrentReadingFn>(service[kCurrentReadingSlot]);
    if (FAILED(current(g_service, kGamepadKind, nullptr, &reading)) || reading == nullptr) {
        pad_title_gone();
        return false;
    }
    void** const table = usable(reading, sizeof(void*)) ? *static_cast<void***>(reading) : nullptr;
    if (!usable(table, sizeof(void*) * (kGamepadStateSlot + 1))) {
        g_dead = true;  // (nothing of it can be trusted, its Release neither)
        return false;
    }
    const bool hooked = original_of(table) != nullptr || hook_table(table);
    if (hooked && deliver) {
        GamepadState ignored{};
        state_detour(reading, &ignored);
    }
    reinterpret_cast<ReleaseFn>(table[kReleaseSlot])(reading);
    return hooked;
}

}  // namespace

InstallResult TitleInputSource::install() {
    if (g_dead) return InstallResult::Failed;
    if (base_ == 0) return InstallResult::NotYet;
    // JF Native Keyboard and Mouse is a pad of its own there, whose presses go to whoever reads first.
    if (GetModuleHandleW(L"native_input.dll") != nullptr) {
        MT_INFO("input: native_input.dll is loaded: the game's GameInput is left to it");
        return InstallResult::Failed;
    }
    const std::uint64_t now = now_ms();
    if (now < g_next_probe) return InstallResult::NotYet;
    g_next_probe = now + kProbeMs;
    if (g_service == nullptr) {
        const CreateFn create = title_create(base_, size_);
        void* made = nullptr;
        if (create == nullptr || FAILED(create(&made)) || made == nullptr) return InstallResult::NotYet;
        if (!usable(made, sizeof(void*))) {
            g_dead = true;
            return InstallResult::Failed;
        }
        g_service = made;
    }
    if (!probe(false)) return g_dead ? InstallResult::Failed : InstallResult::NotYet;
    g_on.store(true, std::memory_order_release);
    return InstallResult::Installed;
}

void TitleInputSource::tick() {
    if (g_dead || !g_on.load(std::memory_order_relaxed)) return;
    const std::uint64_t now = now_ms();
    const bool quiet = now - g_read_ms.load(std::memory_order_relaxed) > kQuietMs;
    if (!quiet && now < g_next_probe) return;
    g_next_probe = now + kProbeMs;
    probe(quiet);
}

void TitleInputSource::uninstall() {
    if (!g_on.exchange(false)) return;
    pad_title_gone();
    for (Hooked& h : g_hooks) {
        void** const table = h.table.load(std::memory_order_acquire);
        if (table == nullptr || !usable(table, sizeof(void*) * (kGamepadStateSlot + 1))) continue;
        // Someone hooked over it: then the detour stays, passing everything on.
        void** slot = &table[kGamepadStateSlot];
        DWORD before = 0, ignored = 0;
        if (!VirtualProtect(slot, sizeof(void*), PAGE_READWRITE, &before)) continue;
        InterlockedCompareExchangePointer(slot, reinterpret_cast<void*>(h.original.load(std::memory_order_relaxed)),
                                          reinterpret_cast<void*>(&state_detour));
        VirtualProtect(slot, sizeof(void*), before, &ignored);
    }
}

}  // namespace mt::plugin
