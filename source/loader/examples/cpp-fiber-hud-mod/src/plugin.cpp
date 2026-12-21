// VISE C++20 ABI 1.4 Starter Mod: Fibers + 2D Overlay HUD + Keyboard + Luau Events
//
// Demonstrates the full VISE ABI 1.3/1.4 public C++20 surface without <Windows.h>
// or Dear ImGui dependencies:
//   - Cooperative script fiber (`register_script` + `script_wait`) polling player state
//   - Per-frame 2D overlay HUD (`register_hud` + `vise_draw_api_v1`)
//   - Game-window keyboard callbacks (`register_key` — F7 toggles HUD, F8 emits event)
//   - Bidirectional host event bus (`subscribe_event` / `emit_event`) interoperating
//     directly with Luau scripts (`vise.events.on` / `vise.events.emit`)

#include <vise.hpp>
#include <vise_game.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <string_view>

namespace {

constexpr uint32_t kVkF7 = 0x76u; // Toggle HUD card visibility
constexpr uint32_t kVkF8 = 0x77u; // Broadcast current state to Luau listeners

constexpr std::string_view kEventFromLuau = "luau:hud_ping";
constexpr std::string_view kEventToLuau   = "cpp_fiber_hud:state";

struct HudSnapshot {
    bool natives_live = false;
    float speed_kmh = 0.0f;
    float heading_deg = 0.0f;
    int clock_hours = 0;
    int clock_minutes = 0;
    uint32_t fiber_steps = 0;
    uint32_t luau_pings = 0;
    std::array<char, 96> last_luau_payload{"Waiting for luau:hud_ping..."};
};

struct PluginState {
    vise::Host host{nullptr};
    vise_handle_t script_handle{};
    vise_handle_t hud_handle{};
    vise_handle_t key_handle{};
    vise_handle_t event_handle{};

    std::atomic<bool> shutting_down{false};
    std::atomic<bool> hud_visible{true};
    std::atomic<bool> emit_requested{false};

    std::mutex snapshot_mutex;
    HudSnapshot snapshot{};
};

PluginState g_mod{};

void copy_sanitized_label(std::string_view src, std::array<char, 96>& dst) noexcept
{
    const std::size_t max_copy = dst.size() - 1u;
    std::size_t out = 0;
    for (std::size_t i = 0; i < src.size() && out < max_copy; ++i) {
        const unsigned char ch = static_cast<unsigned char>(src[i]);
        if (ch >= 0x20u && ch != 0x7Fu) {
            dst[out++] = static_cast<char>(ch);
        } else if (ch == '\n' || ch == '\r' || ch == '\t') {
            dst[out++] = ' ';
        }
    }
    dst[out] = '\0';
    if (out == 0) {
        std::snprintf(dst.data(), dst.size(), "(empty payload)");
    }
}

void emit_state_event(const vise::Host& host, bool deferred) noexcept
{
    if (!host.has_events())
        return;

    HudSnapshot snap{};
    {
        std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
        snap = g_mod.snapshot;
    }

    std::array<char, 192> json{};
    const int n = std::snprintf(
        json.data(), json.size(),
        "{\"hud_visible\":%s,\"natives_live\":%s,\"speed_kmh\":%.1f,"
        "\"heading_deg\":%.1f,\"fiber_steps\":%u,\"luau_pings\":%u}",
        g_mod.hud_visible.load(std::memory_order_relaxed) ? "true" : "false",
        snap.natives_live ? "true" : "false",
        static_cast<double>(snap.speed_kmh),
        static_cast<double>(snap.heading_deg),
        static_cast<unsigned>(snap.fiber_steps),
        static_cast<unsigned>(snap.luau_pings));
    if (n <= 0)
        return;

    const std::size_t len =
        static_cast<std::size_t>(n) < json.size() ? static_cast<std::size_t>(n) : json.size() - 1u;
    uint32_t flags = VISE_EVENT_EMIT_EXCLUDE_SELF;
    if (deferred)
        flags |= VISE_EVENT_EMIT_DEFERRED;
    (void)host.emit_event(kEventToLuau, std::string_view(json.data(), len), flags);
}

// Runs on the script tick thread when any Luau script or C++ plugin emits "luau:hud_ping".
void VISE_CALL on_luau_ping(void* /*user*/, vise_str_view_t /*name*/, vise_str_view_t payload_json)
{
    try {
        const std::string_view payload = vise::view(payload_json);
        {
            std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
            ++g_mod.snapshot.luau_pings;
            copy_sanitized_label(payload, g_mod.snapshot.last_luau_payload);
        }

        // Reply back to Luau listeners with our live snapshot.
        emit_state_event(g_mod.host, /*deferred=*/false);
    } catch (...) {
    }
}

// May run on the game window thread: never invoke game natives directly here.
void VISE_CALL on_key_event(void* /*user*/, uint32_t vk_code, int32_t down, uint32_t modifiers)
{
    if (down == 0 || (modifiers & VISE_KEY_MOD_REPEAT) != 0u)
        return;

    if (vk_code == kVkF7) {
        const bool next = !g_mod.hud_visible.load(std::memory_order_relaxed);
        g_mod.hud_visible.store(next, std::memory_order_relaxed);
        g_mod.emit_requested.store(true, std::memory_order_relaxed);
    } else if (vk_code == kVkF8) {
        g_mod.emit_requested.store(true, std::memory_order_relaxed);
    }
}

// Cooperative fiber running on the script tick thread (full native access).
void VISE_CALL script_fiber_main(void* /*user*/)
{
    try {
        g_mod.host.log(VISE_LOG_INFO, "cpp-fiber-hud-mod: cooperative fiber started");

        while (!g_mod.shutting_down.load(std::memory_order_relaxed)) {
            HudSnapshot next{};
            {
                std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
                next = g_mod.snapshot;
            }
            ++next.fiber_steps;

            const vise::game::NativeInvoker inv(g_mod.host);
            if (inv.ready()) {
                next.natives_live = true;
                const vise::game::World world(inv);
                const auto clock = world.clock_time();
                next.clock_hours = clock.hours;
                next.clock_minutes = clock.minutes;

                const auto ped = vise::game::Player::local(inv).ped();
                if (ped.valid() && ped.exists()) {
                    const float mps = ped.speed();
                    const float hdg = ped.heading_deg();
                    next.speed_kmh = std::isfinite(mps) ? std::max(0.0f, mps * 3.6f) : 0.0f;
                    next.heading_deg = std::isfinite(hdg) ? hdg : 0.0f;
                }
            } else {
                next.natives_live = false;
            }

            {
                std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
                next.luau_pings = g_mod.snapshot.luau_pings;
                next.last_luau_payload = g_mod.snapshot.last_luau_payload;
                g_mod.snapshot = next;
            }

            if (g_mod.emit_requested.exchange(false, std::memory_order_relaxed)) {
                emit_state_event(g_mod.host, /*deferred=*/false);
            }

            // Yield cooperatively for 100 ms; exit cleanly if the host cancels the fiber.
            if (g_mod.host.script_wait(100.0) != VISE_OK)
                break;
        }
    } catch (...) {
    }
}

// Runs on the overlay render thread every frame (even while the VISE menu is closed).
// Never call game natives from this callback; read the lock-guarded snapshot only.
void VISE_CALL on_hud_draw(void* /*user*/, const vise_draw_api_v1* draw)
{
    if (!g_mod.hud_visible.load(std::memory_order_relaxed))
        return;
    if (!draw || draw->size < sizeof(vise_draw_api_v1))
        return;
    if (!draw->draw_rect || !draw->draw_rect_outline || !draw->draw_line || !draw->draw_text)
        return;

    HudSnapshot snap{};
    {
        std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
        snap = g_mod.snapshot;
    }

    const float pad = 20.0f;
    const float card_w = 312.0f;
    const float card_h = 104.0f;
    const float x = std::max(pad, draw->viewport_width - card_w - pad);
    const float y = pad;

    // Translucent dark card with Vice Dusk accent border
    draw->draw_rect(draw->ctx, x, y, card_w, card_h, 0.06f, 0.07f, 0.11f, 0.84f, 8.0f);
    draw->draw_rect_outline(draw->ctx, x, y, card_w, card_h, 0.84f, 0.20f, 0.42f, 0.85f, 8.0f, 1.5f);
    draw->draw_line(draw->ctx, x + 12.0f, y + 30.0f, x + card_w - 12.0f, y + 30.0f,
                    0.58f, 0.64f, 0.72f, 0.28f, 1.0f);

    constexpr std::string_view kTitle = "VISE ABI 1.4 FIBER HUD  [F7]";
    draw->draw_text(draw->ctx, x + 12.0f, y + 8.0f, vise::view(kTitle), 1.0f,
                    0.94f, 0.40f, 0.58f, 1.0f, VISE_TEXT_ALIGN_LEFT);

    std::array<char, 96> line1{};
    if (snap.natives_live) {
        std::snprintf(line1.data(), line1.size(), "Speed: %5.1f km/h  |  Hdg: %5.1f deg  |  %02d:%02d",
                      static_cast<double>(snap.speed_kmh),
                      static_cast<double>(snap.heading_deg),
                      snap.clock_hours, snap.clock_minutes);
    } else {
        std::snprintf(line1.data(), line1.size(), "Offline fiber active (step #%u)",
                      static_cast<unsigned>(snap.fiber_steps));
    }
    draw->draw_text(draw->ctx, x + 12.0f, y + 38.0f, vise::view(std::string_view(line1.data())),
                    0.95f, 0.93f, 0.95f, 0.97f, 1.0f, VISE_TEXT_ALIGN_LEFT);

    std::array<char, 128> line2{};
    std::snprintf(line2.data(), line2.size(), "Luau pings (%u): %s",
                  static_cast<unsigned>(snap.luau_pings), snap.last_luau_payload.data());
    draw->draw_text(draw->ctx, x + 12.0f, y + 60.0f, vise::view(std::string_view(line2.data())),
                    0.88f, 0.66f, 0.70f, 0.76f, 1.0f, VISE_TEXT_ALIGN_LEFT);

    constexpr std::string_view kHint = "F8 emit state -> Luau";
    float hint_w = 0.0f;
    float hint_h = 0.0f;
    if (draw->measure_text) {
        draw->measure_text(draw->ctx, vise::view(kHint), 0.82f, &hint_w, &hint_h);
    }
    const float hint_x = (hint_w > 0.0f) ? (x + card_w - 12.0f) : (x + 12.0f);
    const int32_t hint_align = (hint_w > 0.0f) ? VISE_TEXT_ALIGN_RIGHT : VISE_TEXT_ALIGN_LEFT;
    draw->draw_text(draw->ctx, hint_x, y + 82.0f, vise::view(kHint), 0.82f,
                    0.34f, 0.71f, 0.76f, 0.95f, hint_align);
}

void cleanup_registrations() noexcept
{
    if (!g_mod.host)
        return;
    if (vise_handle_valid(g_mod.key_handle)) {
        (void)g_mod.host.unregister_key(g_mod.key_handle);
        g_mod.key_handle = {};
    }
    if (vise_handle_valid(g_mod.hud_handle)) {
        (void)g_mod.host.unregister_hud(g_mod.hud_handle);
        g_mod.hud_handle = {};
    }
    if (vise_handle_valid(g_mod.event_handle)) {
        (void)g_mod.host.unsubscribe_event(g_mod.event_handle);
        g_mod.event_handle = {};
    }
    if (vise_handle_valid(g_mod.script_handle)) {
        (void)g_mod.host.unregister_script(g_mod.script_handle);
        g_mod.script_handle = {};
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    try {
        const vise::Host api(host);
        if (const auto status = api.check(); status != VISE_OK)
            return status;
        if (g_mod.host)
            return VISE_ERR_ALREADY_REGISTERED;
        if (!api.has_fibers())
            return VISE_ERR_NOT_SUPPORTED;
        if (const auto status = vise::fill_info(info, "cpp-fiber-hud-mod", "1.0.0", "VISE");
            status != VISE_OK) {
            return status;
        }

        g_mod.host = api;
        g_mod.shutting_down.store(false, std::memory_order_relaxed);
        g_mod.hud_visible.store(true, std::memory_order_relaxed);
        g_mod.emit_requested.store(false, std::memory_order_relaxed);
        {
            std::lock_guard<std::mutex> lock(g_mod.snapshot_mutex);
            g_mod.snapshot = HudSnapshot{};
        }

        if (const auto status = api.register_script(&script_fiber_main, nullptr, &g_mod.script_handle);
            status != VISE_OK) {
            cleanup_registrations();
            g_mod.host = vise::Host{nullptr};
            return status;
        }

        if (api.has_overlay_draw()) {
            (void)api.register_hud(&on_hud_draw, nullptr, &g_mod.hud_handle);
        }
        if (api.has_keyboard()) {
            (void)api.register_key(&on_key_event, nullptr, &g_mod.key_handle);
        }
        if (api.has_events()) {
            (void)api.subscribe_event(kEventFromLuau, &on_luau_ping, nullptr, &g_mod.event_handle);
            emit_state_event(api, /*deferred=*/true);
        }

        api.log(VISE_LOG_INFO,
                "cpp-fiber-hud-mod: initialized (ABI 1.4 fiber + HUD + keyboard + Luau events)");
        return VISE_OK;
    } catch (...) {
        cleanup_registrations();
        g_mod.host = vise::Host{nullptr};
        return VISE_ERR_INTERNAL;
    }
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    try {
        if (!g_mod.host || g_mod.host.get() != host)
            return;

        g_mod.shutting_down.store(true, std::memory_order_relaxed);
        cleanup_registrations();
        g_mod.host.log(VISE_LOG_INFO, "cpp-fiber-hud-mod: shutdown complete");
        g_mod.host = vise::Host{nullptr};
    } catch (...) {
        g_mod.host = vise::Host{nullptr};
    }
}
