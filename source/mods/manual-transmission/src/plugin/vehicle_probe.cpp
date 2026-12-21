#include "plugin/vehicle_probe.hpp"

#include <bit>
#include <cstdint>
#include <string_view>

#include "core/game_facts.hpp"
#include "plugin/host_log.hpp"
#include "plugin/plugin_state.hpp"
#include "plugin/vise_util.hpp"

namespace mt::plugin {
namespace {

using namespace mt::game;

const vise_host_api_v1* g_host = nullptr;
vise_handle_t g_tick{};
bool g_natives_live = false;
InVehicle g_last = InVehicle::Unknown;
bool g_last_hidden = false;

bool call(std::uint64_t hash, vise_native_ctx_v1& c) { return call_native(g_host, hash, c); }

// A ped is two 64-bit cells (lo, hi). False when the call failed.
bool ask_about_ped(std::uint64_t hash, std::uint64_t lo, std::uint64_t hi, bool& out) {
    vise_native_ctx_v1 c{};
    c.arg_count = 2;
    c.args[0] = lo;
    c.args[1] = hi;
    if (!call(hash, c) || c.return_count < 1) return false;
    out = static_cast<std::uint32_t>(c.returns[0]) != 0;
    return true;
}

// The ped's speed in m/s (it follows the car it sits in, S4); 0 when the call fails.
float ped_speed(std::uint64_t lo, std::uint64_t hi) {
    vise_native_ctx_v1 c{};
    c.arg_count = 2;
    c.args[0] = lo;
    c.args[1] = hi;
    if (!call(native::kGetEntitySpeed, c) || c.return_count < 1) return 0.0f;
    const float v = std::bit_cast<float>(static_cast<std::uint32_t>(c.returns[0]));
    return v >= 0.0f && v < 1000.0f ? v : 0.0f;
}

// A native with no arguments that returns a bool; false when the call fails.
bool ask_flag(std::uint64_t hash, bool& out) {
    vise_native_ctx_v1 c{};
    if (!call(hash, c) || c.return_count < 1) return false;
    out = static_cast<std::uint32_t>(c.returns[0]) != 0;
    return true;
}

// Whether the game shows a loading screen or has faded the screen out. A call
// that fails counts as not hidden.
bool screen_hidden() {
    bool loading = false, faded = false;
    const bool l = ask_flag(native::kGetIsLoadingScreenActive, loading);
    const bool f = ask_flag(native::kIsScreenFadedOut, faded);
    static bool said = false;
    if ((!l || !f) && !said) {
        said = true;
        MT_WARN("vehicle probe: %s failed; the gauge may show over it",
                !l ? "GET_IS_LOADING_SCREEN_ACTIVE" : "IS_SCREEN_FADED_OUT");
    }
    return (l && loading) || (f && faded);
}

// PLAYER::IS_PLAYER_CONTROL_ON(PLAYER::PLAYER_ID()), both looked up by name in VISE's map of
// this build's natives. True (control on) when either is missing or a call fails, so the mod
// works as before rather than giving every button to the game.
std::uint64_t g_player_id = 0, g_control_on = 0;
bool g_control_looked_up = false;
// The check is only believed once it has said "on" (a native that answers "off" every time, say
// from a different argument layout on this build, never takes the buttons away), and never
// again this session once it says "off" while the player is plainly driving the car.
bool g_control_seen_on = false;
bool g_control_distrusted = false;
bool g_control_first_logged = false;
std::uint64_t g_control_off_driving_since = 0;
constexpr std::uint64_t kControlDisagreeMs = 1500;

std::uint64_t resolve(std::string_view name) {
    std::uint64_t h = 0;
    if (g_host->resolve_native_name == nullptr ||
        g_host->resolve_native_name(g_host->ctx, sv(name), &h) != VISE_OK)
        return 0;
    return h;
}

bool player_has_control() {
    if (!g_control_looked_up) {
        g_control_looked_up = true;
        g_player_id = resolve("PLAYER::PLAYER_ID");
        g_control_on = resolve("PLAYER::IS_PLAYER_CONTROL_ON");
        if (g_player_id == 0 || g_control_on == 0)
            MT_WARN("vehicle probe: %s isn't in this build's native map; the buttons stay the mod's in shops",
                    g_player_id == 0 ? "PLAYER_ID" : "IS_PLAYER_CONTROL_ON");
        else
            MT_INFO("vehicle probe: player control check live (shops and cutscenes get the buttons)");
    }
    if (g_player_id == 0 || g_control_on == 0) return true;
    vise_native_ctx_v1 id{};
    if (!call(g_player_id, id) || id.return_count < 1) return true;
    vise_native_ctx_v1 c{};
    c.arg_count = id.return_count < 4 ? id.return_count : 4;  // the player as PLAYER_ID gave it, cell for cell
    for (std::uint32_t i = 0; i < c.arg_count; ++i) c.args[i] = id.returns[i];
    if (!call(g_control_on, c) || c.return_count < 1) return true;
    const bool on = static_cast<std::uint32_t>(c.returns[0]) != 0;
    if (!g_control_first_logged) {
        g_control_first_logged = true;
        MT_INFO("player control check: first answer %s (player cells %u, first %llx; answer %llx)", on ? "on" : "off",
                id.return_count, static_cast<unsigned long long>(id.returns[0]),
                static_cast<unsigned long long>(c.returns[0]));
    }
    return on;
}

InVehicle probe() {
    vise_native_ctx_v1 c{};
    if (!call(native::kPlayerPedId, c) || c.return_count < 2) return InVehicle::Unknown;
    const std::uint64_t lo = c.returns[0], hi = c.returns[1];
    if (lo == 0 && hi == 0) return InVehicle::Unknown;
    shared().road_speed.store(ped_speed(lo, hi));
    bool sitting = false, on_foot = false;
    if (!ask_about_ped(native::kIsPedSittingInAnyVehicle, lo, hi, sitting) ||
        !ask_about_ped(native::kIsPedOnFoot, lo, hi, on_foot))
        return InVehicle::Unknown;
    return in_vehicle_from(sitting, on_foot);
}

void VISE_CALL tick(void* /*user*/, double /*dt*/) {
    if (!g_natives_live) {
        // The script thread hook may come up after init: wait for it.
        int32_t live = 0;
        if (g_host->query_capability(g_host->ctx, sv("natives"), &live) != VISE_OK || !live)
            return;
        g_natives_live = true;
        MT_INFO("vehicle probe: natives live");
    }
    const bool hidden = screen_hidden();
    shared().screen_hidden.store(hidden, std::memory_order_relaxed);
    if (hidden != g_last_hidden) {
        if (config().log) MT_INFO("screen hidden (loading or faded out): %s", hidden ? "yes" : "no");
        g_last_hidden = hidden;
    }
    bool control = true;
    if (!g_control_distrusted) {
        const bool said = player_has_control();
        if (said) g_control_seen_on = true;
        control = said || !g_control_seen_on;
        // "Off" while the player plainly drives the car (found, moving, trigger down): the check is wrong here.
        const SharedState& s = shared();
        const std::uint64_t t = now_ms();
        if (!said && g_control_seen_on && s.player.load(std::memory_order_relaxed) != 0 &&
            s.driving_ignoring_control(t) && s.road_speed.load() > 4.0f && s.rt.load() > 0.2f) {
            if (g_control_off_driving_since == 0) g_control_off_driving_since = t;
            if (t - g_control_off_driving_since >= kControlDisagreeMs) {
                g_control_distrusted = true;
                control = true;
                MT_WARN("player control check says off while you drive; ignoring it for this session");
            }
        } else {
            g_control_off_driving_since = 0;
        }
    }
    if (control != shared().control.load(std::memory_order_relaxed)) {
        shared().control.store(control, std::memory_order_relaxed);
        MT_INFO("player control: %s", control ? "on" : "off (shift and clutch buttons are the game's, automatic)");
    }
    const InVehicle now = probe();
    if (now == InVehicle::Yes) shared().seated_ms.store(now_ms(), std::memory_order_relaxed);
    shared().in_vehicle.store(static_cast<std::int8_t>(now), std::memory_order_relaxed);
    if (now != g_last) {
        if (config().log)
            MT_INFO("in a vehicle: %s", now == InVehicle::Yes ? "yes" : now == InVehicle::No ? "no" : "unknown");
        g_last = now;
    }
}

}  // namespace

void vehicle_probe_install(const vise_host_api_v1* host) {
    if (vise_handle_valid(g_tick)) return;
    if (host->invoke_native == nullptr) {
        MT_WARN("vehicle probe: host can't call natives; finding the car from the throttle alone");
        return;
    }
    g_host = host;
    g_natives_live = false;
    g_control_looked_up = false;
    g_control_seen_on = false;
    g_control_distrusted = false;
    g_control_first_logged = false;
    g_control_off_driving_since = 0;
    g_last = InVehicle::Unknown;
    if (const vise_status_t st = host->register_tick(host->ctx, &tick, nullptr, &g_tick); st != VISE_OK) {
        MT_WARN("vehicle probe: register_tick failed (%s); finding the car from the throttle alone",
                vise_status_name(st));
        g_host = nullptr;
        return;
    }
    // Hidden until the probe can ask the game (the game loads before its scripts run).
    shared().screen_hidden.store(true, std::memory_order_relaxed);
    g_last_hidden = true;
}

void vehicle_probe_shutdown(const vise_host_api_v1* host) {
    if (vise_handle_valid(g_tick)) host->unregister_tick(host->ctx, g_tick);
    g_tick = {};
    g_host = nullptr;
    shared().in_vehicle.store(static_cast<std::int8_t>(InVehicle::Unknown), std::memory_order_relaxed);
    shared().screen_hidden.store(false, std::memory_order_relaxed);
}

}  // namespace mt::plugin
