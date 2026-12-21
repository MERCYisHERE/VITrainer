// Which gearbox is the player's: the one whose throttle follows the pad's RT.
// Ported from Manual-6's mod.rs (Finder) by jackonick, GPL-3.0-or-later.
//
// Each gearbox update is evidence: a partly pressed trigger the throttle
// follows is strong (+3), a full or released one it agrees with weak (+1:
// parked cars agree with a released trigger, cars on the gas with a full one),
// any disagreement costs kNeeded (the player only 4). The player keeps its
// place until its own evidence fails, so a moment where every car looks alike
// (a red light) changes nothing. Fixed storage: no allocation on the physics
// thread. Not thread-safe; the caller decides how updates reach it.
//
// Seated (the game says the player sits in a vehicle, `Seat::Yes`): the player
// is first picked only from a car that has followed a pressed trigger (a parked
// car agreeing with a released one never qualifies), and once picked it stays
// the player while the player stays seated, however much its throttle disagrees
// (traction control, a drift, the game easing the throttle): only a car that
// follows a partly pressed trigger kChallenge updates in a row while the player's
// own evidence has failed takes over (a seated warp into another car). Getting
// out (`Seat::No`) forgets everything. `Seat::Unknown` (no answer from the game)
// is the original behaviour.
#pragma once

#include <array>
#include <cstdint>

#include "core/gear_logic.hpp"

namespace mt {

class PlayerDetect {
public:
    static constexpr std::uint32_t kNeeded = 20;         // score that makes a candidate the player
    static constexpr std::uint32_t kPlayerCost = 4;      // what a disagreement costs the player
    static constexpr std::uint64_t kForgetMs = 2000;     // a gearbox not updated this long is dropped
    static constexpr std::size_t kCapacity = 128;        // gearboxes tracked at once
    static constexpr std::uint32_t kChallenge = 10;      // seated: partly-pressed matches in a row to take over

    enum class Seat : std::int8_t { Unknown = -1, No = 0, Yes = 1 };

    // `gearbox` identifies the gearbox (its address), `throttle` the update's,
    // `rt` the pad's right trigger, `cut` whether the game may be holding the
    // throttle shut itself (see throttle_may_be_cut). Whether it is the player's.
    bool observe(std::uint64_t gearbox, float throttle, float rt, bool cut, std::uint64_t now_ms,
                 Seat seat = Seat::Unknown);

    std::uint64_t player() const { return player_; }

private:
    struct Candidate {
        std::uint64_t gearbox = 0;  // 0 = empty slot
        std::uint32_t score = 0;
        std::uint64_t seen = 0;
        std::uint32_t streak = 0;  // partly-pressed matches in a row
        bool active = false;       // has agreed with a pressed trigger
    };
    std::array<Candidate, kCapacity> candidates_{};
    std::uint64_t player_ = 0;
};

// Whether the game may be holding the throttle shut itself: a shift under way
// or revs at the limiter (95% of top or more).
bool throttle_may_be_cut(const GearboxView& b, const EngineReading& e);

}  // namespace mt
