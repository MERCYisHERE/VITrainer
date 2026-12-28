// State shared between the plugin's threads: the input thread (the runner's
// SDL thread), the physics thread(s) running the gearbox update, and the
// script tick. Atomics only: no locks anywhere, and nothing here blocks.
// What "driving" and "in a car" mean, as pure functions so they are tested.
#pragma once

#include <atomic>
#include <bit>
#include <cstdint>

#include "core/pedals.hpp"

namespace mt {

// The game's word on whether the player sits in a vehicle (spike S4), or
// unknown while the probe has no answer (natives not live, a call failed).
enum class InVehicle : std::int8_t { Unknown = -1, No = 0, Yes = 1 };

// The vehicle probe's answer from the two natives: seated and not on foot.
// Getting in or out, both read false: that counts as not in a vehicle.
inline InVehicle in_vehicle_from(bool sitting, bool on_foot) {
    return sitting && !on_foot ? InVehicle::Yes : InVehicle::No;
}

// A player gearbox not updated for this long no longer counts as driving.
inline constexpr std::uint64_t kPlayerFreshMs = 300;

// The game must say the player is out of the vehicle this long before the mod forgets the car.
inline constexpr std::uint64_t kSeatOutMs = 500;

// Whether the player drives a car with a gearbox right now: the game does
// not say they're out of a vehicle, and their gearbox was found and updated
// recently. (Manual-6's driving().)
inline bool is_driving(InVehicle in, std::uint64_t player, std::uint64_t player_seen_ms, std::uint64_t now_ms) {
    return in != InVehicle::No && player != 0 && now_ms >= player_seen_ms &&
           now_ms - player_seen_ms < kPlayerFreshMs;
}

// Whether the gauge shows: while driving, and not while the game shows a
// loading screen or has faded the screen out (spike S5: the player is seated
// and the car updating before the loading screen goes), and not when the
// player hid it (the gauge button in the hold-DOWN view).
inline bool gauge_shown(bool driving, bool screen_hidden, bool switched_on = true) {
    return driving && !screen_hidden && switched_on;
}

// Whether the player sits in a car, for the clutch button: the game's word
// when it has one, else whether they drive.
inline bool is_in_car(InVehicle in, bool driving) {
    return in == InVehicle::Unknown ? driving : in == InVehicle::Yes;
}

// The clutch replaces the gearbox's drive state only when it holds a state
// the game itself uses (0..4); anything else is left alone.
inline bool clutch_may_replace(std::int32_t drive_state) {
    return drive_state >= 0 && drive_state <= 4;
}

// A float in an atomic word (std::atomic<float> is fine too, but this keeps
// every field lock-free on every compiler).
class AtomicFloat {
public:
    void store(float v) { bits_.store(std::bit_cast<std::uint32_t>(v), std::memory_order_relaxed); }
    float load() const { return std::bit_cast<float>(bits_.load(std::memory_order_relaxed)); }

private:
    std::atomic<std::uint32_t> bits_{0};
};

struct SharedState {
    // Set once an input path hides buttons; without it the plugin never shifts.
    std::atomic<bool> input_ready{false};
    std::atomic<bool> menu_blocked{false};
    // The mod switched on (LB + RB + Right Stick click switches it off and on again).
    std::atomic<bool> active{true};
    std::atomic<std::uint64_t> active_changed_ms{0};  // when it was last switched, for the on-screen note
    std::atomic<std::uint32_t> active_toggles{0};
    // The game gives the player control (PLAYER::IS_PLAYER_CONTROL_ON); off in shops, menus
    // and cutscenes, where the shift and clutch buttons are the game's.
    std::atomic<bool> control{true};

    // Input thread → physics thread.
    std::atomic<bool> manual{false};
    std::atomic<std::int32_t> pending{0};  // shifts asked for and not yet applied: + up, - down
    std::atomic<bool> clutch{false};       // the clutch button is held (manual, in a car)
    AtomicFloat rt;                        // right trigger 0..1, for finding the player's car

    // Input thread → HUD (overlay thread).
    std::atomic<bool> gauge_on{true};       // the player hasn't hidden the gauge
    std::atomic<bool> gauge_prompt{false};  // hands-off is held in a car: show the gauge button's prompt

    // HUD → input thread.
    std::atomic<bool> gauge_ready{false};  // a gauge is registered, so the gauge button has a job

    // Physics thread → everyone.
    std::atomic<std::uint64_t> player{0};          // the player's gearbox (its address), 0 = none
    std::atomic<std::uint64_t> player_seen_ms{0};  // when it was last updated
    std::atomic<std::int32_t> held{-1};            // gear index held in manual, -1 = none yet
    std::atomic<std::int32_t> gear{0};             // the player's driver gear (-1 R, 0 N, 1..), for the HUD
    AtomicFloat rpm;                               // the player's engine speed, rpm, for the HUD
    AtomicFloat top_rpm;                           // the player's limiter (top speed), rpm, for the HUD

    // Script tick → everyone.
    std::atomic<std::int8_t> in_vehicle{static_cast<std::int8_t>(InVehicle::Unknown)};
    std::atomic<std::uint64_t> seated_ms{0};  // when the game last said the player sits in a vehicle
    AtomicFloat road_speed;  // the player's speed in m/s (GET_ENTITY_SPEED), 0 when unknown
    std::atomic<bool> screen_hidden{false};  // a loading screen is up or the screen is faded out

    // Clutch kick (physics thread → the trainer's engine torque hook): extra torque share at
    // the release and when it was released.
    AtomicFloat kick_extra;
    std::atomic<std::uint64_t> kick_ms{0};
    std::atomic<std::uint32_t> kicks{0};

    // A shift made without the clutch: no drive until then (the gears take a moment to mesh).
    std::atomic<std::uint64_t> grind_until{0};
    // A Race transmission is fitted (VITrainer says so): it shifts cleanly without the clutch.
    std::atomic<bool> race_gearbox{false};
    // A clutch let go at too few revs: the engine bogs down from here on.
    std::atomic<std::uint64_t> bog_ms{0};

    // Pedals (the game's thread) <-> physics thread.
    std::atomic<bool> pedals_on{false};            // the pedal hook is in: the brake never reverses
    std::atomic<std::uint64_t> pedal_car{0};       // the gearbox of the car the driver's pedals are read for
    std::atomic<std::uint64_t> pedal_ms{0};        // when they were last read
    std::atomic<std::uint64_t> held_car{0};        // the gearbox a gear is held for
    std::atomic<std::uint64_t> held_ms{0};         // when it last was
    std::atomic<bool> held_reverse{false};         // that gear is reverse

    // Event counters for the log (the script tick logs what changed).
    std::atomic<std::uint32_t> toggles{0};
    std::atomic<std::uint32_t> refused{0};
    std::atomic<std::uint32_t> players_found{0};

    // Whether the gear lever decides what the pedals of this car do right now.
    bool lever_drives(std::uint64_t car, std::uint64_t now_ms) const {
        const std::uint64_t at = held_ms.load(std::memory_order_relaxed);
        return car != 0 && held_car.load(std::memory_order_relaxed) == car && now_ms >= at &&
               now_ms - at < kHeldFreshMs && manual.load(std::memory_order_relaxed) &&
               active.load(std::memory_order_relaxed);
    }

    // The car the pedals say the player drives, 0 when they haven't been read lately.
    std::uint64_t pedal_car_now(std::uint64_t now_ms) const {
        const std::uint64_t at = pedal_ms.load(std::memory_order_acquire);
        return at != 0 && now_ms >= at && now_ms - at < kPedalCarFreshMs ? pedal_car.load(std::memory_order_relaxed) : 0;
    }

    InVehicle vehicle() const { return static_cast<InVehicle>(in_vehicle.load(std::memory_order_relaxed)); }

    // The game's word on the seat, steadied: "out" only once it has said so for kSeatOutMs.
    InVehicle seat(std::uint64_t now_ms) const {
        const InVehicle in = vehicle();
        if (in != InVehicle::No) return in;
        const std::uint64_t yes = seated_ms.load(std::memory_order_relaxed);
        return yes != 0 && now_ms >= yes && now_ms - yes < kSeatOutMs ? InVehicle::Yes : InVehicle::No;
    }

    // In the found car with the mod on, whatever the control check says.
    bool driving_ignoring_control(std::uint64_t now_ms) const { return driving(now_ms); }

    bool driving(std::uint64_t now_ms) const {
        return active.load(std::memory_order_relaxed) &&
               is_driving(seat(now_ms), player.load(std::memory_order_relaxed),
                          player_seen_ms.load(std::memory_order_relaxed), now_ms);
    }

    // The shift and clutch buttons are the game's: a VISE menu is open, the mod is switched
    // off, or the game has taken control away from the player (a shop, a cutscene).
    bool input_blocked() const {
        return menu_blocked.load(std::memory_order_relaxed) || !active.load(std::memory_order_relaxed) ||
               !control.load(std::memory_order_relaxed);
    }

    // LB + RB + Right Stick click: the mod off or on again, starting from the gear in.
    void toggle_active(std::uint64_t now_ms) {
        active.store(!active.load(std::memory_order_relaxed), std::memory_order_relaxed);
        held.store(-1, std::memory_order_relaxed);
        pending.store(0, std::memory_order_relaxed);
        clutch.store(false, std::memory_order_relaxed);
        kick_extra.store(0.0f);
        active_changed_ms.store(now_ms, std::memory_order_relaxed);
        active_toggles.fetch_add(1, std::memory_order_relaxed);
    }

    // The switch was pressed: flip manual and start from the gear in.
    void toggle() {
        manual.store(!manual.load(std::memory_order_relaxed), std::memory_order_relaxed);
        held.store(-1, std::memory_order_relaxed);
        pending.store(0, std::memory_order_relaxed);
        toggles.fetch_add(1, std::memory_order_relaxed);
    }

    // A different gearbox became the player's: start from its gear in.
    void new_player(std::uint64_t gearbox) {
        player.store(gearbox, std::memory_order_relaxed);
        held.store(-1, std::memory_order_relaxed);
        pending.store(0, std::memory_order_relaxed);
        players_found.fetch_add(1, std::memory_order_relaxed);
    }
};

}  // namespace mt
