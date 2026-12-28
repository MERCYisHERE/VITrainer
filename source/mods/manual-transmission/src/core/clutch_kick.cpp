#include "core/clutch_kick.hpp"

#include <algorithm>
#include <cmath>

namespace mt {

using namespace clutch_kick;

float kick_extra(float peak, float match, float top, float strength) {
    if (!(strength > 0.0f) || !(top > 0.0f) || !std::isfinite(peak) || !std::isfinite(match)) return 0.0f;
    // A flywheel's energy goes with the square of its speed: what it holds above the
    // speed it must come down to, as a share of what it holds at the limiter.
    const float w = std::min(peak, top * 1.02f);
    const float m = std::clamp(match, 0.0f, w);
    const float share = (w * w - m * m) / (top * top);
    if (share < kMinEnergyShare) return 0.0f;
    return std::min(share * kEnergyToTorque, kMaxExtra) * strength;
}

float kick_scale(float extra, std::uint64_t elapsed_ms) {
    if (!(extra > 0.0f) || elapsed_ms >= kLengthMs) return 1.0f;
    return 1.0f + extra * std::exp(-static_cast<float>(elapsed_ms) / kDecayMs);
}

bool bogs(const KickReading& r) {
    return r.throttle >= kMinThrottle && r.road_speed < kBogMaxSpeed && r.top > r.idle &&
           r.engine < r.idle + kBogRevs * (r.top - r.idle);
}

float bog_scale(std::uint64_t elapsed_ms) {
    if (elapsed_ms >= kBogMs) return 1.0f;
    return kBogTorque + (1.0f - kBogTorque) * static_cast<float>(elapsed_ms) / static_cast<float>(kBogMs);
}

bool ClutchKick::update(const KickReading& r, std::uint64_t now, float strength) {
    const bool in_range = r.gear >= 0 && static_cast<std::size_t>(r.gear) < ratio_.size();

    // Learn how fast the engine turns per m/s in this gear while the clutch is out and
    // nothing is slipping on purpose (no shift under way, moving).
    if (!r.clutch && !r.shifting && in_range && r.road_speed > kLearnMinSpeed && r.engine > r.idle) {
        const float k = r.engine / r.road_speed;
        float& learnt = ratio_[static_cast<std::size_t>(r.gear)];
        learnt = learnt > 0.0f ? learnt + (k - learnt) * kLearnRate : k;
    }

    bool started = false;
    bogged_ = was_in_ && !r.clutch && now - in_since_ >= kMinHeldMs && bogs(r);
    if (r.clutch) {
        if (!was_in_) {
            in_since_ = now;
            peak_ = r.engine;
            extra_ = 0.0f;  // a new dip ends the last kick
        }
        peak_ = std::max(peak_, r.engine);
    } else if (was_in_) {
        // The release.
        const bool sharp_enough = now - in_since_ >= kMinHeldMs;
        if (sharp_enough && r.throttle >= kMinThrottle) {
            const float learnt = in_range ? ratio_[static_cast<std::size_t>(r.gear)] : 0.0f;
            const float match = learnt > 0.0f ? learnt * r.road_speed : r.idle;
            const float extra = kick_extra(peak_, std::max(match, r.idle), r.top, strength);
            if (extra > 0.0f) {
                extra_ = extra;
                start_ = now;
                started = true;
            }
        }
    }
    was_in_ = r.clutch;

    // Lifting off the throttle ends it, as in a real car.
    if (extra_ > 0.0f && !r.clutch && r.throttle < kLiftThrottle) extra_ = 0.0f;
    if (extra_ > 0.0f && now - start_ >= kLengthMs) extra_ = 0.0f;
    return started;
}

float ClutchKick::scale(std::uint64_t now) const {
    return extra_ > 0.0f && now >= start_ ? kick_scale(extra_, now - start_) : 1.0f;
}

}  // namespace mt
