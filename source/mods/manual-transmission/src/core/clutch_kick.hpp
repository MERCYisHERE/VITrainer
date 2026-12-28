// The clutch kick, as pure functions of numbers read from the game.
//
// A real clutch kick: with the throttle held, the clutch is dipped, the engine
// (now free of the drivetrain) revs up and its flywheel stores energy; the
// clutch is let go sharply, the friction plate grabs the fast flywheel and
// that stored energy reaches the driven wheels at once as a torque spike well
// above what the engine makes on its own. The rear tyres can't hold it and
// break traction: in a drift the slide is kept going or extended, at low speed
// it starts one. The spike lasts only while the flywheel's extra speed bleeds
// off into the wheels (a few tenths of a second), and lifting off the throttle
// kills it.
//
// GTA VI's drivetrain has no flywheel: once the clutch is out the engine just
// follows the wheels again, so the revs simply fall away. Here the energy the
// flywheel would have stored is worked out from the revs at the release and
// the revs the engine has to drop to (the road speed through the gear in), and
// handed to the engine as a short burst of extra torque that fades away.
#pragma once

#include <array>
#include <cstdint>

namespace mt {

namespace clutch_kick {
inline constexpr std::uint64_t kMinHeldMs = 40;     // a dip shorter than this is a bounce, not a kick
inline constexpr float kMinThrottle = 0.3f;         // the throttle must be held through the release
inline constexpr float kLiftThrottle = 0.1f;        // lifting off below this ends the kick
inline constexpr float kMinEnergyShare = 0.05f;     // less spare flywheel energy than this does nothing
inline constexpr float kEnergyToTorque = 1.6f;      // extra torque share per share of top-revs energy
inline constexpr float kMaxExtra = 2.5f;            // at most 3.5x torque at the moment of release
inline constexpr float kDecayMs = 220.0f;           // the burst fades with this time constant
inline constexpr std::uint64_t kLengthMs = 900;     // and is over after this
inline constexpr float kLearnMinSpeed = 3.0f;       // m/s: below this the revs-to-speed ratio isn't learnt
inline constexpr float kLearnRate = 0.05f;          // smoothing for the learnt ratio

// Letting the clutch go on the gas at a standstill with too few revs: the engine is dragged
// down and the car crawls off the line. It never stalls.
inline constexpr float kBogRevs = 0.22f;            // under this share of the way from idle to the limiter
inline constexpr float kBogMaxSpeed = 2.0f;         // m/s: only from a standstill
inline constexpr float kBogTorque = 0.3f;           // what is left of the torque at the release
inline constexpr std::uint64_t kBogMs = 900;        // back to all of it after this
}  // namespace clutch_kick

// One reading of the player's gearbox update.
struct KickReading {
    bool clutch = false;       // the clutch button is held
    float engine = 0.0f;       // engine speed, rad/s
    float idle = 0.0f;         // rad/s
    float top = 0.0f;          // the limiter, rad/s
    float throttle = 0.0f;     // 0..1
    float road_speed = 0.0f;   // m/s
    std::int32_t gear = -1;    // gear index in (0.. count-1), -1 unknown
    bool shifting = false;     // the game is mid-shift (engaged != wanted)
};

// The burst of extra torque a release earns: 0 for none. `peak` is the highest
// engine speed while the clutch was in, `match` the speed it has to come down
// to, `top` the limiter (all rad/s); `strength` is the setting (1 = 100%).
float kick_extra(float peak, float match, float top, float strength);

// The torque multiplier `elapsed_ms` after a kick earning `extra`.
float kick_scale(float extra, std::uint64_t elapsed_ms);

// Whether letting the clutch go now bogs the engine down.
bool bogs(const KickReading& r);

// The torque multiplier `elapsed_ms` after such a release.
float bog_scale(std::uint64_t elapsed_ms);

// Follows the player's gearbox updates and starts a kick at a sharp release.
// One thread at a time (the caller decides how updates reach it).
class ClutchKick {
public:
    // One update. `strength` is the setting (0 = off). Returns true when a kick starts now.
    bool update(const KickReading& r, std::uint64_t now_ms, float strength);

    // The last update was such a release.
    bool bogged() const { return bogged_; }

    // The torque multiplier now (1 = none).
    float scale(std::uint64_t now_ms) const;

    float extra() const { return extra_; }
    std::uint64_t started() const { return start_; }

    // A different car: forget what was learnt.
    void reset() { *this = ClutchKick{}; }

private:
    bool was_in_ = false;
    bool bogged_ = false;
    std::uint64_t in_since_ = 0;
    float peak_ = 0.0f;
    float extra_ = 0.0f;
    std::uint64_t start_ = 0;
    std::array<float, 16> ratio_{};  // engine rad/s per m/s, per gear index, learnt with the clutch out
};

}  // namespace mt
