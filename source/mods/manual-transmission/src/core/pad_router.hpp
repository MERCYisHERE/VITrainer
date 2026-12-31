// Which way the player's pad reaches the plugin, when two ways are listened to at once.
//
// SDL:   the runner's SDL3.dll (Xbox pads and most others on the larp runners).
// Title: the game's own GameInput reading (PlayStation pads, and every pad on a native
//        runner, where nobody reads SDL3).
//
// On a larp runner what SDL answers is handed on to the game's GameInput, so a press the
// plugin lets through (or gives back as a pulse) comes by a second time there: that echo
// must never count as another press. So one way drives at a time: SDL, until the game's
// reading shows a press SDL knows nothing about; SDL again once it reports a press itself.
// Pure logic; called with the plugin's input lock held.
#pragma once

#include <array>
#include <cstdint>

namespace mt {

// The game's GameInput button bits as ours (GameInputGamepadButtons, public GameInput.h), and back.
std::uint32_t title_to_pad(std::uint32_t title_buttons);
std::uint32_t pad_to_title(std::uint32_t buttons);

namespace pad_routing {
inline constexpr std::uint64_t kEchoMs = 200;     // how late the game may read what SDL reported
inline constexpr std::uint64_t kSettleMs = 10;    // a button can't change twice this fast: an older reading came late
inline constexpr float kPedalUsed = 0.5f;         // a trigger pulled on purpose
inline constexpr float kPedalSeen = 0.1f;
}  // namespace pad_routing

class PadRouter {
public:
    enum class Way : std::uint8_t { Sdl, Title };

    explicit PadRouter(std::uint32_t watched = 0) : watched_(watched) {}

    Way way() const { return way_; }

    // SDL's watched buttons as they are now. True: this reading drives.
    bool sdl_reading(std::uint32_t raw, std::uint64_t now);
    // What SDL's caller was given for that reading.
    void sdl_gave(std::uint32_t out, std::uint64_t now);
    // SDL's right trigger, 0..1. True: it counts.
    bool sdl_trigger(float rt, std::uint64_t now);

    // One GameInput reading, its watched buttons (our bits) and right trigger. True: this reading drives.
    bool title_reading(std::uint32_t raw, float rt, std::uint64_t now);
    // The buttons of the reading that drives, without the flicker of one taken earlier but handed in later.
    std::uint32_t title_steady(std::uint32_t raw, std::uint64_t now);

    // What the game may get of `raw`. `hidden`: the buttons the driving way holds back now,
    // `pulse`: those it gives although they are up (only where the game's reading drives).
    // A button held back stays so until the game's own reading shows it let go.
    std::uint32_t title_out(std::uint32_t raw, std::uint32_t hidden, std::uint32_t pulse);

private:
    void saw(std::uint32_t bits, std::uint64_t now);
    bool known_to_sdl(std::uint32_t bit, std::uint64_t now) const;

    std::uint32_t watched_;
    Way way_ = Way::Sdl;
    std::uint32_t sdl_raw_ = 0;
    std::uint32_t title_raw_ = 0;
    std::uint32_t steady_ = 0;
    std::uint32_t latched_ = 0;
    std::array<std::uint64_t, 32> sdl_seen_{};      // per bit: when SDL last had it down, or gave it
    std::array<std::uint64_t, 32> steady_since_{};  // per bit: when it last changed
    std::uint64_t sdl_pedal_ = 0;                   // when SDL last had the trigger pulled
    bool sdl_pedal_was_ = false;
};

}  // namespace mt
