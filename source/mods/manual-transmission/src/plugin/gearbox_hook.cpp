#include "plugin/gearbox_hook.hpp"

#include <windows.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cstdint>
#include <span>
#include <cwchar>

#include <vise.hpp>

#include "core/clutch_kick.hpp"
#include "core/game_facts.hpp"
#include "core/gear_logic.hpp"
#include "core/hud.hpp"
#include "core/player_detect.hpp"
#include "plugin/host_log.hpp"
#include "plugin/plugin_state.hpp"

extern "C" __declspec(dllexport) float vitrainer_mt_torque_scale();

namespace mt::plugin {
namespace {

namespace gb = game::gearbox;
constexpr auto kRelaxed = std::memory_order_relaxed;

// The gearbox update's full signature, read from its only caller (the
// drivetrain update, call at RVA 0x5198b80 through the wrapper at 0x51998f0,
// which tail-jumps here). That caller ignores rax and xmm0, so: void.
// Meanings of a6..a14: docs/facts/gearbox-update.md.
using GearboxUpdateFn = void(void* gearbox, float throttle, float idle, float top, float speed, std::uint8_t a6,
                             float a7, float a8, float a9, float a10, float a11, float a12, float a13, float a14);

GearboxUpdateFn* g_original = nullptr;
vise_handle_t g_hook{};
vise_handle_t g_tick{};

constexpr std::int32_t kMaxGears = 16;  // ratio table entries we read at most

// Finding the player's car. PlayerDetect is single-threaded: whoever holds the
// flag observes; an update on another thread at that moment never waits and
// just compares against the player found so far.
PlayerDetect g_detect;
std::atomic_flag g_detect_busy = ATOMIC_FLAG_INIT;

// The clutch: the drive state it replaced after the player's last update, put
// back at that gearbox's next entry so the gearbox's own logic never sees ours.
std::atomic<std::uintptr_t> g_saved_gearbox{0};
std::atomic<std::int32_t> g_saved_drive{0};

// The player's gearbox as last updated, for the log (relaxed: a line may mix two steps).
struct Reading {
    std::atomic<std::int32_t> engaged{}, wanted{}, count{}, highest{}, lowest{}, drive{};
    AtomicFloat throttle, top, speed;
} g_reading;

// The clutch kick: followed on the player's updates only, one thread at a time.
ClutchKick g_kick;
std::atomic_flag g_kick_busy = ATOMIC_FLAG_INIT;
std::uintptr_t g_kick_car = 0;

void follow_kick(std::uintptr_t key, const GearboxView& b, const EngineReading& e, std::uint64_t now) {
    if (g_kick_busy.test_and_set(std::memory_order_acquire)) return;
    SharedState& s = shared();
    if (g_kick_car != key) {
        g_kick.reset();
        g_kick_car = key;
    }
    const bool on = config().clutch_kick && s.active.load(kRelaxed) && s.input_ready.load(kRelaxed) &&
                    s.manual.load(kRelaxed);
    // The driver's own throttle: the trigger when it's pressed further than the game passes on
    // (the limiter cuts the update's throttle while the engine revs against it with the clutch in).
    const KickReading r{s.clutch.load(kRelaxed), e.speed, e.idle, e.top, std::max(e.throttle, s.rt.load()),
                        s.road_speed.load(), b.engaged, b.engaged != b.wanted};
    if (g_kick.update(r, now, on ? config().clutch_kick_strength / 100.0f : 0.0f)) s.kicks.fetch_add(1, kRelaxed);
    s.kick_ms.store(g_kick.started(), kRelaxed);
    s.kick_extra.store(g_kick.extra());
    g_kick_busy.clear(std::memory_order_release);
}

// Which threads run the update (a fact for the docs, logged once each).
std::array<std::atomic<std::uint32_t>, 4> g_threads{};

template <typename T>
T field(const void* base, std::uint32_t off) {
    return *reinterpret_cast<const T*>(static_cast<const std::uint8_t*>(base) + off);
}
template <typename T>
void set_field(void* base, std::uint32_t off, T v) {
    *reinterpret_cast<T*>(static_cast<std::uint8_t*>(base) + off) = v;
}

bool pointer_ok(std::uintptr_t at) { return at >= 0x10000 && (at >> 47) == 0 && (at & 7) == 0; }

void note_thread() {
    const std::uint32_t id = GetCurrentThreadId();
    for (auto& t : g_threads) {
        std::uint32_t seen = t.load(kRelaxed);
        if (seen == id) return;
        if (seen == 0 && t.compare_exchange_strong(seen, id, kRelaxed)) return;
        if (seen == id) return;
    }
}

// The game's word on the seat, steadied: "out" only once it has said so for half a
// second (a single odd answer mid-drive must not make the mod forget the car).
PlayerDetect::Seat seat_now(const SharedState& s, std::uint64_t now) {
    switch (s.seat(now)) {
    case InVehicle::Yes: return PlayerDetect::Seat::Yes;
    case InVehicle::No: return PlayerDetect::Seat::No;
    default: return PlayerDetect::Seat::Unknown;
    }
}

bool observe(std::uintptr_t key, float throttle, float rt, bool cut, std::uint64_t now) {
    if (g_detect_busy.test_and_set(std::memory_order_acquire)) return shared().player.load(kRelaxed) == key;
    const bool player = g_detect.observe(key, throttle, rt, cut, now, seat_now(shared(), now));
    g_detect_busy.clear(std::memory_order_release);
    return player;
}

// After the update: the clutch held takes the torque off the wheels for the
// rest of this step (the drivetrain after the update reads the drive state).
void clutch_after(void* gearbox, std::uintptr_t key) {
    SharedState& s = shared();
    if (!s.clutch.load(kRelaxed) || s.player.load(kRelaxed) != key) return;
    const auto own = field<std::int32_t>(gearbox, gb::kDriveState);
    if (!clutch_may_replace(own)) return;
    g_saved_drive.store(own, kRelaxed);
    g_saved_gearbox.store(key, std::memory_order_release);
    set_field<std::int32_t>(gearbox, gb::kDriveState, gb::kDriveStateNone);
}

// Physics thread, every geared car, every step: no locks, no logging.
void detour(void* gearbox, float throttle, float idle, float top, float speed, std::uint8_t a6, float a7, float a8,
            float a9, float a10, float a11, float a12, float a13, float a14) {
    const auto key = reinterpret_cast<std::uintptr_t>(gearbox);
    if (!pointer_ok(key)) {
        g_original(gearbox, throttle, idle, top, speed, a6, a7, a8, a9, a10, a11, a12, a13, a14);
        return;
    }
    note_thread();

    // The game's own drive state back first, if the clutch replaced it last step.
    if (g_saved_gearbox.load(kRelaxed) == key) {
        std::uintptr_t expected = key;
        if (g_saved_gearbox.compare_exchange_strong(expected, 0, std::memory_order_acquire))
            set_field<std::int32_t>(gearbox, gb::kDriveState, g_saved_drive.load(kRelaxed));
    }

    const GearboxView b{field<std::int32_t>(gearbox, gb::kEngaged), field<std::int32_t>(gearbox, gb::kWanted),
                        field<std::int32_t>(gearbox, gb::kCount),   field<std::int32_t>(gearbox, gb::kHighest),
                        field<std::int32_t>(gearbox, gb::kLowest),  field<std::int32_t>(gearbox, gb::kReverse),
                        field<std::int32_t>(gearbox, gb::kFirst)};
    const EngineReading e{throttle, idle, top, speed};
    SharedState& s = shared();
    const std::uint64_t now = now_ms();

    const bool player = observe(key, throttle, s.rt.load(), throttle_may_be_cut(b, e), now);
    if (player) {
        if (s.player.load(kRelaxed) != key) s.new_player(key);
        s.player_seen_ms.store(now, kRelaxed);
        g_reading.engaged.store(b.engaged, kRelaxed);
        g_reading.wanted.store(b.wanted, kRelaxed);
        g_reading.count.store(b.count, kRelaxed);
        g_reading.highest.store(b.highest, kRelaxed);
        g_reading.lowest.store(b.lowest, kRelaxed);
        g_reading.drive.store(field<std::int32_t>(gearbox, gb::kDriveState), kRelaxed);
        g_reading.throttle.store(throttle);
        g_reading.top.store(top);
        g_reading.speed.store(speed);
        s.gear.store(driver_gear(b), kRelaxed);
        s.rpm.store(speed * kRadPerSecToRpm);
        s.top_rpm.store(top * kRadPerSecToRpm);
        follow_kick(key, b, e, now);
    }

    // Without player control (a shop, a cutscene) the buttons are the game's, so the gearbox is too:
    // a held gear the driver can't change is never left in place.
    const bool act = player && s.player.load(kRelaxed) == key && s.active.load(kRelaxed) &&
                     s.control.load(kRelaxed) &&
                     s.input_ready.load(kRelaxed) && s.manual.load(kRelaxed) && s.seat(now) != InVehicle::No &&
                     is_sane(b) && b.count <= kMaxGears;
    const auto* table = act ? field<const float*>(gearbox, gb::kRatios) : nullptr;
    if (table == nullptr || !pointer_ok(reinterpret_cast<std::uintptr_t>(table) & ~std::uintptr_t{7})) {
        g_original(gearbox, throttle, idle, top, speed, a6, a7, a8, a9, a10, a11, a12, a13, a14);
        clutch_after(gearbox, key);
        return;
    }

    std::array<float, kMaxGears> ratios{};
    std::copy_n(table, b.count, ratios.begin());
    const std::int32_t pending = s.pending.exchange(0, kRelaxed);
    const bool stopped = s.road_speed.load() < kStoppedSpeed;
    const GearChoice c = decide(b, s.held.load(kRelaxed), pending, config().over_rev_limit,
                                std::span<const float>(ratios.data(), static_cast<std::size_t>(b.count)), e, stopped);
    if (c.refused > 0) s.refused.fetch_add(static_cast<std::uint32_t>(c.refused), kRelaxed);
    s.held.store(c.gear, kRelaxed);

    const GearLimits limits = limits_for(b, c.gear);
    set_field<std::int32_t>(gearbox, gb::kHighest, limits.highest);
    set_field<std::int32_t>(gearbox, gb::kLowest, limits.lowest);
    g_original(gearbox, throttle, idle, top, speed, a6, a7, a8, a9, a10, a11, a12, a13, a14);
    set_field<std::int32_t>(gearbox, gb::kHighest, b.highest);
    set_field<std::int32_t>(gearbox, gb::kLowest, b.lowest);
    clutch_after(gearbox, key);
}

// ---- Script tick: the log -------------------------------------------------------

struct Seen {
    std::uint32_t toggles = 0, refused = 0, players = 0, active_toggles = 0, kicks = 0;
    bool clutch = false;
    std::uint64_t player = 0;
    bool driving = false;
    std::array<std::uint32_t, 4> threads{};
} g_seen;
double g_since_line = 0;

void VISE_CALL log_tick(void* /*user*/, double dt) {
    SharedState& s = shared();
    const bool log = config().log;

    for (std::size_t i = 0; i < g_threads.size(); ++i) {
        const std::uint32_t id = g_threads[i].load(kRelaxed);
        if (id != 0 && id != g_seen.threads[i]) {
            g_seen.threads[i] = id;
            if (log) MT_INFO("gearbox update runs on thread %lu", static_cast<unsigned long>(id));
        }
    }
    if (const auto a = s.active_toggles.load(kRelaxed); a != g_seen.active_toggles) {
        g_seen.active_toggles = a;
        MT_INFO("LB + RB + Right Stick: mod switched %s", s.active.load(kRelaxed) ? "ON" : "OFF (automatic, buttons are the game's)");
    }
    if (const auto k = s.kicks.load(kRelaxed); k != g_seen.kicks) {
        g_seen.kicks = k;
        if (log) MT_INFO("clutch kick: +%.0f%% torque", static_cast<double>(s.kick_extra.load() * 100.0f));
    }
    if (const auto t = s.toggles.load(kRelaxed); t != g_seen.toggles) {
        g_seen.toggles = t;
        MT_INFO("switched to %s", s.manual.load(kRelaxed) ? "MANUAL" : "automatic");
    }
    if (const auto p = s.players_found.load(kRelaxed); p != g_seen.players) {
        g_seen.players = p;
        MT_INFO("the player's car found: gearbox %llx, %d gear indices",
                static_cast<unsigned long long>(s.player.load(kRelaxed)), g_reading.count.load(kRelaxed));
    }
    if (const auto r = s.refused.load(kRelaxed); r != g_seen.refused) {
        MT_INFO("downshift refused (over-rev), held gear index %d", s.held.load(kRelaxed));
        g_seen.refused = r;
    }
    const bool driving = s.driving(now_ms());
    if (driving != g_seen.driving) {
        g_seen.driving = driving;
        if (log) MT_INFO("driving: %s", driving ? "yes" : "no");
    }
    if (const bool clutch = s.clutch.load(kRelaxed); clutch != g_seen.clutch) {
        g_seen.clutch = clutch;
        if (log) MT_INFO("clutch %s", clutch ? "in" : "out");
    }

    g_since_line += dt;
    if (!log || !driving || g_since_line < 0.5) return;
    g_since_line = 0;
    const float top = g_reading.top.load();
    const float speed = g_reading.speed.load();
    MT_INFO("gb=%llx %s gear=%d->%d held=%d count=%d hi=%d lo=%d drive=%d thr=%.2f rt=%.2f rpm=%.0f top=%.0f "
            "(%.0f%%) speed=%.0f %.*s clutch=%d in_vehicle=%d",
            static_cast<unsigned long long>(s.player.load(kRelaxed)), s.manual.load(kRelaxed) ? "manual" : "auto",
            g_reading.engaged.load(kRelaxed), g_reading.wanted.load(kRelaxed), s.held.load(kRelaxed),
            g_reading.count.load(kRelaxed), g_reading.highest.load(kRelaxed), g_reading.lowest.load(kRelaxed),
            g_reading.drive.load(kRelaxed), static_cast<double>(g_reading.throttle.load()),
            static_cast<double>(s.rt.load()), static_cast<double>(speed * kRadPerSecToRpm),
            static_cast<double>(top * kRadPerSecToRpm),
            top > 0.0f ? 100.0 * speed / top : 0.0,
            static_cast<double>(speed_in(config().speed_unit, s.road_speed.load())),
            static_cast<int>(speed_unit_name(config().speed_unit).size()), speed_unit_name(config().speed_unit).data(),
            s.clutch.load(kRelaxed),
            static_cast<int>(s.vehicle()));
}

// Tells VITrainer where the clutch kick's multiplier is (or that it's gone).
void publish_kick(bool on) {
    wchar_t text[32] = L"";
    if (on && config().clutch_kick)
        swprintf(text, 32, L"%llx", static_cast<unsigned long long>(reinterpret_cast<std::uintptr_t>(&vitrainer_mt_torque_scale)));
    SetEnvironmentVariableW(L"VITRAINER_MT_TORQUE_SCALE", text[0] != 0 ? text : nullptr);
}

}  // namespace

bool gearbox_install(const vise_host_api_v1* host) {
    const vise::Host api(host);
    const vise_status_t st = api.register_hook<GearboxUpdateFn>(
        game::kGearboxUpdateRva, &detour, &g_original, &g_hook,
        std::span<const std::uint8_t>(game::kGearboxUpdatePrologue));
    if (st != VISE_OK) {
        MT_WARN("gearbox hook not registered (%s); staying idle", vise_status_name(st));
        return false;
    }
    host->register_tick(host->ctx, &log_tick, nullptr, &g_tick);
    publish_kick(true);
    MT_INFO("gearbox hook registered");
    return true;
}

void gearbox_shutdown(const vise_host_api_v1* host) {
    publish_kick(false);
    if (vise_handle_valid(g_tick)) host->unregister_tick(host->ctx, g_tick);
    g_tick = {};
    // A drive state the clutch replaced and the game hasn't had back yet: put it
    // back, but only if that car was updated a moment ago (so it still exists).
    SharedState& s = shared();
    const std::uintptr_t saved = g_saved_gearbox.exchange(0, std::memory_order_acquire);
    if (saved != 0 && s.player.load(kRelaxed) == saved && now_ms() - s.player_seen_ms.load(kRelaxed) < 1000)
        set_field<std::int32_t>(reinterpret_cast<void*>(saved), gb::kDriveState, g_saved_drive.load(kRelaxed));
}

}  // namespace mt::plugin

// The clutch kick's torque multiplier right now (1 = none), for VITrainer's engine torque hook,
// which applies it to the player's engine. Any thread; lock-free. VITrainer finds it through the
// VITRAINER_MT_TORQUE_SCALE environment variable (this module's address of it, in hex), which
// stays right across VISE's hot reloads.
extern "C" __declspec(dllexport) float vitrainer_mt_torque_scale() {
    using namespace mt;
    const SharedState& s = plugin::shared();
    const float extra = s.kick_extra.load();
    if (!(extra > 0.0f) || !s.active.load(std::memory_order_relaxed) || !s.manual.load(std::memory_order_relaxed))
        return 1.0f;
    const std::uint64_t now = plugin::now_ms(), start = s.kick_ms.load(std::memory_order_relaxed);
    if (now < start || !s.driving(now)) return 1.0f;
    return kick_scale(extra, now - start);
}
