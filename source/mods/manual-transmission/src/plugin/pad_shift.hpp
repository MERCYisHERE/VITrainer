// The pad's buttons turned into shifts, once, whichever way they come in (SDL3's answers or the
// game's own GameInput readings): one ShiftInput, one lock, and PadRouter to say who drives.
#pragma once

#include <cstdint>

namespace mt::plugin {

// From the settings; before any hook is enabled.
void pad_shift_configure();

// The buttons the plugin looks at (button:: bits).
std::uint32_t pad_watched();

// SDL's answer for one watched button of the player's pad. Returns whether its caller gets it as down.
bool pad_from_sdl(std::uint32_t bit, bool down);
void pad_trigger_from_sdl(float rt);

// One GameInput reading: every button (button:: bits) and the right trigger. Returns the buttons the
// game gets.
std::uint32_t pad_from_title(std::uint32_t buttons, float rt);

// The pad the game reads is gone: nothing is held any more.
void pad_title_gone();

// Whether the game's own readings drive now (for the log).
bool pad_title_drives();

}  // namespace mt::plugin
