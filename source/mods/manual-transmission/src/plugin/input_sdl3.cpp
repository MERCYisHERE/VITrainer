#include "plugin/input_sdl3.hpp"

#include <windows.h>

#include <MinHook.h>

#include <atomic>
#include <cstdint>

#include "core/pad.hpp"
#include "plugin/host_log.hpp"
#include "plugin/pad_shift.hpp"
#include "plugin/plugin_state.hpp"

namespace mt::plugin {
namespace {

// SDL3's own types: SDL_Gamepad* is opaque, buttons and axes are C enums (int),
// SDL_GetGamepadButton returns bool, SDL_GetGamepadAxis Sint16. Both cdecl.
using GetButtonFn = bool (*)(void* gamepad, int button);
using GetAxisFn = std::int16_t (*)(void* gamepad, int axis);

GetButtonFn g_button_original = nullptr;
GetAxisFn g_axis_original = nullptr;
void* g_button_target = nullptr;
void* g_axis_target = nullptr;
bool g_hooked = false;

// One pad is the player's: the first one read, until it goes quiet for a second
// (unplugged). Other pads pass through untouched.
constexpr std::uint64_t kPadQuietMs = 1000;
std::atomic<void*> g_pad{nullptr};
std::atomic<std::uint64_t> g_pad_seen{0};

bool is_player_pad(void* pad, std::uint64_t now) {
    void* owner = g_pad.load(std::memory_order_relaxed);
    if (owner != pad) {
        const std::uint64_t seen = g_pad_seen.load(std::memory_order_relaxed);
        if (owner != nullptr && now - seen < kPadQuietMs) return false;
        g_pad.compare_exchange_strong(owner, pad, std::memory_order_relaxed);
        if (g_pad.load(std::memory_order_relaxed) != pad) return false;
    }
    g_pad_seen.store(now, std::memory_order_relaxed);
    return true;
}

// The runner's SDL thread, ~10,000 calls a second: no waiting, no logging.
bool button_detour(void* gamepad, int sdl_button) {
    const bool down = g_button_original(gamepad, sdl_button);
    const std::uint32_t bit = sdl_button_bit(sdl_button);
    if ((bit & pad_watched()) == 0 || !is_player_pad(gamepad, now_ms())) return down;
    return pad_from_sdl(bit, down);
}

std::int16_t axis_detour(void* gamepad, int axis) {
    const std::int16_t v = g_axis_original(gamepad, axis);
    // Claims the pad too: with input = keyboard and no pad button watched, this is
    // the only way the player's pad is found (and the trigger finds their car).
    if (axis == kSdlAxisRightTrigger && is_player_pad(gamepad, now_ms()))
        pad_trigger_from_sdl(v > 0 ? static_cast<float>(v) / 32767.0f : 0.0f);
    return v;
}

}  // namespace

InstallResult Sdl3InputSource::install() {
    if (g_hooked) return InstallResult::Installed;
    HMODULE sdl = GetModuleHandleW(L"SDL3.dll");
    if (sdl == nullptr) return InstallResult::NotYet;  // the runner has not loaded it yet
    g_button_target = reinterpret_cast<void*>(GetProcAddress(sdl, "SDL_GetGamepadButton"));
    g_axis_target = reinterpret_cast<void*>(GetProcAddress(sdl, "SDL_GetGamepadAxis"));
    if (g_button_target == nullptr || g_axis_target == nullptr) {
        MT_WARN("input: SDL3.dll has no SDL_GetGamepadButton/Axis");
        return InstallResult::Failed;
    }

    MH_STATUS st = MH_Initialize();
    if (st != MH_OK && st != MH_ERROR_ALREADY_INITIALIZED) {
        MT_WARN("input: MinHook init failed (%s)", MH_StatusToString(st));
        return InstallResult::Failed;
    }
    if ((st = MH_CreateHook(g_button_target, reinterpret_cast<void*>(&button_detour),
                            reinterpret_cast<void**>(&g_button_original))) != MH_OK ||
        (st = MH_CreateHook(g_axis_target, reinterpret_cast<void*>(&axis_detour),
                            reinterpret_cast<void**>(&g_axis_original))) != MH_OK) {
        MT_WARN("input: SDL3 hook not created (%s)", MH_StatusToString(st));
        MH_RemoveHook(g_button_target);
        MH_RemoveHook(g_axis_target);
        return InstallResult::Failed;
    }
    if ((st = MH_EnableHook(MH_ALL_HOOKS)) != MH_OK) {
        MT_WARN("input: SDL3 hook not enabled (%s)", MH_StatusToString(st));
        MH_RemoveHook(g_button_target);
        MH_RemoveHook(g_axis_target);
        return InstallResult::Failed;
    }
    g_hooked = true;
    return InstallResult::Installed;
}

void Sdl3InputSource::uninstall() {
    if (!g_hooked) return;
    // Restore SDL's bytes. No MH_Uninitialize: a runner thread may still be in a
    // trampoline, and VISE keeps this module (and so our detours) loaded.
    MH_DisableHook(MH_ALL_HOOKS);
    g_hooked = false;
}

}  // namespace mt::plugin
