// What the gas and brake triggers do in manual, as pure functions.
//
// The game has one pedal rule for every car: gas minus brake is how much the
// driver wants to go forward, and once the car stands still the brake becomes
// reverse. With a manual gearbox the gear decides the direction instead: gas
// always drives the way the gear in points, the brake is only ever a brake.
#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>

namespace mt {

struct Pedals {
    float gas = 0.0f;    // 0..1
    float brake = 0.0f;  // 0..1
    bool operator==(const Pedals&) const = default;
};

// What the car is told: throttle -1..1 (below 0 drives backwards), brake 0..1.
struct DriveInput {
    float throttle = 0.0f;
    float brake = 0.0f;
    bool operator==(const DriveInput&) const = default;
};

// The two pedals behind `forward` (gas minus brake), from where the game keeps
// them. When those don't add up to it, the pedal that's down further is all
// `forward` can tell.
inline Pedals pedals_from(float forward, float gas, float brake) {
    const auto sane = [](float v) { return v >= -0.001f && v <= 1.001f; };  // false for NaN too
    if (sane(gas) && sane(brake) && std::fabs(gas - brake - forward) < 0.002f)
        return {std::clamp(gas, 0.0f, 1.0f), std::clamp(brake, 0.0f, 1.0f)};
    if (!std::isfinite(forward)) return {};
    return {std::clamp(forward, 0.0f, 1.0f), std::clamp(-forward, 0.0f, 1.0f)};
}

inline DriveInput drive_input(Pedals p, bool reverse) {
    return {reverse && p.gas > 0.0f ? -p.gas : p.gas, p.brake};
}

// The pedal rule only takes over while the gearbox update holds a gear for this
// same car (or did a moment ago).
inline constexpr std::uint64_t kHeldFreshMs = 500;
// The car the pedals were last read for counts as the player's this long.
inline constexpr std::uint64_t kPedalCarFreshMs = 1000;

}  // namespace mt
