// VISE Clean-Room ScriptHook-VI Compatibility Sample (.asi / .so)
//
// Demonstrates how a ScriptHook-VI plugin compiles against VISE's clean-room
// MIT compatibility headers (`sdk/compat/shvi/`) and loads directly from VISE's
// `plugins/` directory with zero external DLL dependencies:
//   - Validates the host `shvi_api` table via `shvi_api_compatible()` and
//     `SHVI_API_HAS()` before registering callbacks
//   - Registers a per-frame tick callback (`tick_register`), a cooperative
//     script fiber (`script_register` + `shvi::wait`), and a keyboard handler
//   - Invokes safe natives through the SHVI bridge (`STRING_HASH` pure fallback,
//     `GET_CLOCK_HOURS` engine hash, and verified GTA VI 1.0.2.1 hashes when bound)
//   - Draws a toggleable 2D status strip via synthetic `UI_DRAW_RECT`/`UI_DRAW_TEXT`
//   - Unregisters all module callbacks cleanly on `shvi_plugin_unload`

#include <shvi/shvi.hpp>

#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>

namespace {

// Verified GTA VI 1.0.2.1 (Scarlett) 64-bit native hashes
constexpr std::uint64_t kHashPlayerPedId    = 0x6471F11FF69D8A77ULL; // PLAYER::PLAYER_PED_ID
constexpr std::uint64_t kHashGetEntitySpeed = 0x5ACC207E04945AEFULL; // ENTITY::GET_ENTITY_SPEED

constexpr std::uint32_t kVkF6 = 0x75u; // Toggle HUD strip
constexpr std::uint32_t kVkF7 = 0x76u; // Show subtitle / notification banner

struct SampleState {
    std::atomic<bool> shutting_down{false};
    std::atomic<bool> hud_enabled{true};
    std::atomic<bool> banner_requested{false};
    std::atomic<std::uint32_t> tick_count{0u};
    std::atomic<std::int32_t> clock_hours{-1};
    std::atomic<std::uint32_t> speed_tenths_kmh{0u};
    std::atomic<std::uint32_t> string_hash_probe{0u};
};

SampleState g_state{};

void on_keyboard(std::uint32_t vk, int is_down, void* /*user*/)
{
    if (is_down == 0)
        return;

    if (vk == kVkF6) {
        const bool next = !g_state.hud_enabled.load(std::memory_order_relaxed);
        g_state.hud_enabled.store(next, std::memory_order_relaxed);
    } else if (vk == kVkF7) {
        g_state.banner_requested.store(true, std::memory_order_relaxed);
    }
}

void on_tick(void* /*user*/)
{
    if (g_state.shutting_down.load(std::memory_order_acquire))
        return;

    const std::uint32_t ticks = g_state.tick_count.fetch_add(1u, std::memory_order_relaxed) + 1u;

    if (!g_state.hud_enabled.load(std::memory_order_relaxed))
        return;

    // Synthetic SHVI overlay primitives routed to VISE's ABI 1.4 HUD renderer.
    shvi::invoke<void>(shvi::sdk::EngineHash("UI_DRAW_RECT"),
                       0.015f, 0.080f, 0.275f, 0.052f, std::uint32_t{0x0E1119D4u});

    const std::int32_t hours = g_state.clock_hours.load(std::memory_order_relaxed);
    const double speed_kmh =
        static_cast<double>(g_state.speed_tenths_kmh.load(std::memory_order_relaxed)) / 10.0;

    std::array<char, 112> label{};
    if (hours >= 0) {
        std::snprintf(label.data(), label.size(),
                      "SHVI Compat [F6]  |  %02d:00  |  %.1f km/h  (#%u)",
                      static_cast<int>(hours), speed_kmh, static_cast<unsigned>(ticks));
    } else {
        std::snprintf(label.data(), label.size(),
                      "SHVI Compat [F6]  |  offline  |  hash=0x%08X  (#%u)",
                      static_cast<unsigned>(g_state.string_hash_probe.load(std::memory_order_relaxed)),
                      static_cast<unsigned>(ticks));
    }

    shvi::invoke<void>(shvi::sdk::EngineHash("UI_DRAW_TEXT"),
                       label.data(), 0.024f, 0.096f, 0.024f, std::int32_t{0},
                       std::uint32_t{0x74C0FCFFu}, std::int32_t{0});
}

void script_main(void* /*user*/)
{
    // Safe offline/online native invocation via SHVI's pure STRING_HASH fallback.
    const std::uint32_t probe =
        shvi::invoke<std::uint32_t>(shvi::sdk::EngineHash("STRING_HASH"), "player_zero");
    g_state.string_hash_probe.store(probe, std::memory_order_relaxed);

    const bool has_clock = shvi::native_exists("GET_CLOCK_HOURS");
    const bool has_ped = shvi::native_exists(kHashPlayerPedId);
    const bool has_speed = shvi::native_exists(kHashGetEntitySpeed);

    while (!g_state.shutting_down.load(std::memory_order_acquire)) {
        if (has_clock) {
            const std::int32_t hour =
                shvi::invoke<std::int32_t>(shvi::sdk::EngineHash("GET_CLOCK_HOURS"));
            g_state.clock_hours.store(hour, std::memory_order_relaxed);
        }

        if (has_ped && has_speed) {
            const shvi_entity_ref ped = shvi::invoke<shvi_entity_ref>(kHashPlayerPedId);
            if (ped.lo != 0u || ped.hi != 0u) {
                // Pass 16-byte entity handle as two 8-byte script VM cells.
                const float mps = shvi::invoke<float>(kHashGetEntitySpeed, ped.lo, ped.hi);
                if (std::isfinite(mps) && mps >= 0.0f) {
                    const auto tenths = static_cast<std::uint32_t>(std::lround(mps * 36.0f));
                    g_state.speed_tenths_kmh.store(tenths, std::memory_order_relaxed);
                }
            }
        }

        if (g_state.banner_requested.exchange(false, std::memory_order_relaxed)) {
            if (shvi::hud_subtitle_show("SHVI Compat Sample: bridge active", 2500) != SHVI_OK) {
                (void)shvi::notify("SHVI Compat Sample: bridge active (offline HUD)", 2500);
            }
        }

        shvi::wait(250u);
    }
}

} // namespace

extern "C" {

SHVI_PLUGIN_EXPORT int shvi_plugin_load(const shvi_api* api)
{
    if (!api || !shvi_api_compatible(api))
        return SHVI_E_ABI_MISMATCH;

    // Reset state cleanly on every load/reload cycle.
    g_state.shutting_down.store(false, std::memory_order_release);
    g_state.hud_enabled.store(true, std::memory_order_relaxed);
    g_state.banner_requested.store(false, std::memory_order_relaxed);
    g_state.tick_count.store(0u, std::memory_order_relaxed);
    g_state.clock_hours.store(-1, std::memory_order_relaxed);
    g_state.speed_tenths_kmh.store(0u, std::memory_order_relaxed);
    g_state.string_hash_probe.store(0u, std::memory_order_relaxed);

    shvi::api() = api;

    if (api->log) {
        const char* game = api->game_name ? api->game_name() : "unknown";
        const std::uint32_t build = api->game_build ? api->game_build() : 0u;
        std::array<char, 160> line{};
        std::snprintf(line.data(), line.size(),
                      "compat-shvi-sample: loaded on %s (build=%u, host_abi=%u.%u)",
                      game ? game : "unknown",
                      static_cast<unsigned>(build),
                      static_cast<unsigned>(api->abi_major),
                      static_cast<unsigned>(api->abi_minor));
        api->log(line.data());
    }

    if (api->script_register(SHVI_THIS_MODULE, &script_main, nullptr) != SHVI_OK) {
        shvi::api() = nullptr;
        return SHVI_E_FAILED;
    }

    if (SHVI_API_HAS(api, tick_register) && api->tick_register) {
        if (api->tick_register(SHVI_THIS_MODULE, &on_tick, nullptr) != SHVI_OK) {
            api->module_unregister(SHVI_THIS_MODULE);
            shvi::api() = nullptr;
            return SHVI_E_FAILED;
        }
    }

    if (api->keyboard_register) {
        (void)api->keyboard_register(&on_keyboard, nullptr);
    }

    if (SHVI_API_HAS(api, notify)) {
        (void)shvi::notify("SHVI Compat Sample loaded under VISE (F6 HUD, F7 Banner)", 3500);
    }

    return SHVI_OK;
}

SHVI_PLUGIN_EXPORT void shvi_plugin_unload(void)
{
    g_state.shutting_down.store(true, std::memory_order_release);
    if (const shvi_api* a = shvi::api(); a && a->module_unregister) {
        a->module_unregister(SHVI_THIS_MODULE);
    }
    shvi::api() = nullptr;
}

} // extern "C"
