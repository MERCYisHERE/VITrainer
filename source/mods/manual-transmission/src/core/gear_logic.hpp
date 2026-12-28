// Gear decisions, as pure functions of numbers read from the game.
// Ported from Manual-6's mod.rs (decide, limits, Box_::sane) by jackonick,
// GPL-3.0-or-later. What the numbers mean: docs/facts/manual-6-method.md.
#pragma once

#include <cstdint>
#include <optional>
#include <span>

namespace mt {

// A gearbox as read at the gearbox update's entry (gear indices, not driver gears).
struct GearboxView {
    std::int32_t engaged = 0;   // index in gear now
    std::int32_t wanted = 0;    // index the game is shifting to
    std::int32_t count = 0;     // number of indices (reverse + forwards)
    std::int32_t highest = 0;   // highest allowed (the game's own, mission caps)
    std::int32_t lowest = 0;    // lowest allowed
    std::int32_t reverse = -1;  // reverse index, -1 for none
    std::int32_t first = 0;     // first forward index

    std::int32_t top() const { return count - 1; }
};

// The gearbox update's engine arguments. Speeds in rad/s.
struct EngineReading {
    float throttle = 0.0f;  // xmm1, 0..1
    float idle = 0.0f;      // xmm2
    float top = 0.0f;       // xmm3: the rev limiter ("redline")
    float speed = 0.0f;     // 5th argument: engine speed now
};

// Whether this looks like a gearbox with a forward range to pick in.
bool is_sane(const GearboxView& b);

// The gear a driver reads: -1 reverse, 0 neutral, 1.. forward gears.
std::int32_t driver_gear(const GearboxView& b);

// Whether the engine numbers look like an engine turning in a forward gear,
// so revs after a shift can be predicted from them.
bool is_trusted(const EngineReading& e, float engaged_ratio);

// Revs in gear `to` at the present road speed, as a share of top: they scale
// with the ratio (the wheels turn as fast in either gear). nullopt when the
// numbers are untrusted, `to` is out of range or its ratio is not forward.
std::optional<float> revs_share_after(const GearboxView& b, std::span<const float> ratios,
                                      const EngineReading& e, std::int32_t to);

struct GearChoice {
    std::int32_t gear = 0;     // index to hold
    std::int32_t refused = 0;  // downshifts refused for over-revving
    bool operator==(const GearChoice&) const = default;
};

// Whether the gearbox has a reverse the mod may hold: below first, inside what the game allows.
inline bool can_hold_reverse(const GearboxView& b) {
    return b.reverse >= 0 && b.reverse < b.first && b.lowest <= b.reverse;
}

// Under this road speed (m/s, about 2 mph) the car stands still: one downshift is first gear.
inline constexpr float kStoppedSpeed = 0.9f;
// Under this one (about 10 mph) a downshift from first is reverse.
inline constexpr float kReverseSpeed = 4.5f;
// A road speed that is neither.
inline constexpr float kRolling = 1000.0f;

// The gear to hold after `pending` shifts (+ up, - down). `held` is the gear
// held so far, or anything outside [first, top] (and not reverse) for none
// (then the engaged gear, at least first). One gear at a time: R, 1, 2 .. top.
// Below first is reverse, taken only under kReverseSpeed; standing still, one
// downshift from any higher gear is first. A downshift landing above
// `over_rev_limit` x top revs is refused. `road_speed` is in m/s. `revs(g)`
// gives gear g's revs share (std::optional<float>, nullopt = unknown = allowed).
template <class RevsFn>
GearChoice decide(const GearboxView& b, std::int32_t held, std::int32_t pending, float over_rev_limit,
                  RevsFn&& revs, float road_speed = kRolling) {
    GearChoice c;
    const bool reverse_ok = can_hold_reverse(b);
    const bool held_reverse = reverse_ok && held == b.reverse;
    c.gear = held_reverse || (held >= b.first && held <= b.top()) ? held
                                                                  : (b.engaged > b.first ? b.engaged : b.first);
    for (; pending > 0; --pending) {
        if (reverse_ok && c.gear == b.reverse) c.gear = b.first;
        else if (c.gear < b.top()) ++c.gear;
    }
    for (; pending < 0; ++pending) {
        if (reverse_ok && c.gear == b.reverse) continue;
        if (c.gear <= b.first) {
            if (reverse_ok && road_speed < kReverseSpeed) c.gear = b.reverse;
            continue;
        }
        if (road_speed < kStoppedSpeed) {
            c.gear = b.first;
            continue;
        }
        const std::optional<float> r = revs(c.gear - 1);
        if (r && *r > over_rev_limit) {
            ++c.refused;
        } else {
            --c.gear;
        }
    }
    return c;
}

// decide() with revs predicted from the ratio table and engine reading.
GearChoice decide(const GearboxView& b, std::int32_t held, std::int32_t pending, float over_rev_limit,
                  std::span<const float> ratios, const EngineReading& e, float road_speed = kRolling);

struct GearLimits {
    std::int32_t highest = 0;
    std::int32_t lowest = 0;
    bool operator==(const GearLimits&) const = default;
};

// The limits to write for the update: the held gear inside what the game
// itself allows (mission caps win). Reverse held: reverse only. `game_reverse`:
// the brake still reverses the car (the pedals couldn't be taken over), so in
// first, reverse stays reachable for the game.
GearLimits limits_for(const GearboxView& b, std::int32_t gear, bool game_reverse = false);

}  // namespace mt
