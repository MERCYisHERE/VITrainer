#pragma once

#include <cstdint>
#include <optional>

namespace vise::linux_preload {

// game_tick = frame in the Linux script-thread hook: which game frame the last tick ran in.
struct FrameTickState {
    bool frame_known = false;
    uint32_t last_frame = 0u;
};

// Whether a script-thread visit should tick in game_tick = frame mode.
//   deadline_due  the tick_interval deadline has passed (the fallback without a frame number)
//   game_frame    MISC::GET_FRAME_COUNT for this visit, when it could be read
//   gap_ok        at least the minimum gap has passed since the last tick
// With a frame number, a visit ticks only in a frame that has not had its tick yet; the first
// visit ticks at once (there is no earlier frame to compare with), later ones also need gap_ok.
// Without one, the deadline decides.
[[nodiscard]] constexpr bool frame_tick_due(bool deadline_due,
                                            std::optional<uint32_t> game_frame,
                                            const FrameTickState& state,
                                            bool gap_ok) noexcept
{
    if (!game_frame.has_value())
        return deadline_due;
    if (!state.frame_known)
        return true;
    return *game_frame != state.last_frame && gap_ok;
}

// After a tick: remember the frame it ran in (when known), so the frame does not tick again.
constexpr void note_frame_tick(FrameTickState& state, std::optional<uint32_t> game_frame) noexcept
{
    if (game_frame.has_value()) {
        state.last_frame = *game_frame;
        state.frame_known = true;
    }
}

} // namespace vise::linux_preload
