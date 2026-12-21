// VISE Clean-Room ViceHook Compatibility Sample (.asi)
//
// Demonstrates how an existing ViceHook-style plugin compiles against VISE's
// MIT compatibility headers (`sdk/compat/vicehook/`) and runs under VISE's
// `ViceHook.dll` bridge without rewriting the mod:
//   - DllMain registers a cooperative fiber (`scriptRegister`) and keyboard
//     handler (`keyboardHandlerRegister`), cleaning both up on detach
//   - Cooperative fiber polls GTA VI 1.0.2.1 natives via `vh::invoke<...>`
//   - F6 toggles a normalized-coordinate 2D HUD strip (`drawRect` / `drawText`)
//   - F7 grants story cash via `addStoryCash()` and shows a corner toast

#include <vicehook/main.h>
#include <vicehook/nativecaller.h>
#include <vicehook/types.h>

#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstdint>

namespace {

// Verified GTA VI 1.0.2.1 (Scarlett) 64-bit native hashes
constexpr uint64_t kHashPlayerPedId     = 0x6471F11FF69D8A77ULL; // PLAYER::PLAYER_PED_ID
constexpr uint64_t kHashGetEntitySpeed  = 0x5ACC207E04945AEFULL; // ENTITY::GET_ENTITY_SPEED

constexpr DWORD kVkF6 = 0x75u; // Toggle HUD banner
constexpr DWORD kVkF7 = 0x76u; // Trigger addStoryCash() + notification

std::atomic<bool> g_hud_enabled{true};
std::atomic<bool> g_cash_requested{false};

void on_keyboard(DWORD key,
                 WORD /*repeats*/,
                 BYTE /*scanCode*/,
                 BOOL /*isExtended*/,
                 BOOL /*isWithAlt*/,
                 BOOL wasDownBefore,
                 BOOL isUpNow)
{
    // Act on fresh key-down edges only.
    if (isUpNow || wasDownBefore)
        return;

    if (key == kVkF6) {
        const bool next = !g_hud_enabled.load(std::memory_order_relaxed);
        g_hud_enabled.store(next, std::memory_order_relaxed);
    } else if (key == kVkF7) {
        g_cash_requested.store(true, std::memory_order_relaxed);
    }
}

void script_main()
{
    std::array<char, 128> startup{};
    std::snprintf(startup.data(), startup.size(),
                  "compat-vicehook-sample: active (hook=0x%06X, game_ts=%u)",
                  static_cast<unsigned>(getHookVersion()),
                  static_cast<unsigned>(getGameVersion()));
    logLine(startup.data());
    showNotification("ViceHook Sample loaded under VISE (F6 HUD, F7 Cash)");

    const bool has_ped_native = nativeExists(kHashPlayerPedId) != FALSE;
    const bool has_speed_native = nativeExists(kHashGetEntitySpeed) != FALSE;

    for (;;) {
        if (g_cash_requested.exchange(false, std::memory_order_relaxed)) {
            if (addStoryCash() != FALSE) {
                showNotification("ViceHook Sample: Story cash added via VISE bridge");
            } else {
                showNotification("ViceHook Sample: addStoryCash() unavailable offline");
            }
        }

        if (g_hud_enabled.load(std::memory_order_relaxed)) {
            float speed_kmh = 0.0f;
            if (has_ped_native && has_speed_native) {
                const Ped ped = vh::invoke<Ped>(kHashPlayerPedId);
                if (ped.valid()) {
                    const float mps = vh::invoke<float>(kHashGetEntitySpeed, ped);
                    if (std::isfinite(mps) && mps > 0.0f)
                        speed_kmh = mps * 3.6f;
                }
            }

            // ViceHook uses normalized 0..1 screen coordinates and 0xRRGGBBAA colors.
            drawRect(0.015f, 0.020f, 0.240f, 0.052f, 0x0E1119D4u);
            std::array<char, 96> label{};
            std::snprintf(label.data(), label.size(),
                          "ViceHook Compat [F6]  |  %.1f km/h",
                          static_cast<double>(speed_kmh));
            drawText(label.data(), 0.024f, 0.036f, 0.34f, 0xF06595FFu, 0);
        }

        WAIT(0);
    }
}

} // namespace

#ifdef _WIN32
BOOL APIENTRY DllMain(HMODULE hModule, DWORD ul_reason_for_call, LPVOID /*lpReserved*/)
{
    if (ul_reason_for_call == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hModule);
        scriptRegister(hModule, &script_main);
        keyboardHandlerRegister(&on_keyboard);
    } else if (ul_reason_for_call == DLL_PROCESS_DETACH) {
        keyboardHandlerUnregister(&on_keyboard);
        scriptUnregister(hModule);
    }
    return TRUE;
}
#else
// Non-Windows reference hook to keep the translation unit clean under -Wall -Werror.
extern "C" void compat_vicehook_sample_ref(HMODULE module)
{
    scriptRegister(module, &script_main);
    keyboardHandlerRegister(&on_keyboard);
}
#endif
