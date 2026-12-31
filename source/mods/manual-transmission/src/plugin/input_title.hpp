// The second input path: the game's own GameInput. A native runner never asks SDL3, and a
// PlayStation pad may not go through it on the others, but every pad the game plays with is read
// through GameInput's gamepad reading. The slot of IGameInputReading::GetGamepadState is replaced
// (as VISE's and VITrainer's menus do; they stack, whoever comes first).
#pragma once

#include <cstdint>

#include "plugin/input_source.hpp"

namespace mt::plugin {

class TitleInputSource final : public InputSource {
public:
    // Where the game is; until then install() answers NotYet.
    void set_image(std::uint64_t base, std::uint64_t size) { base_ = base, size_ = size; }

    // From the script tick. NotYet while no pad has been read.
    InstallResult install() override;
    void uninstall() override;
    const char* name() const override { return "GameInput"; }

    // Every script tick once installed: looks after a pad of another kind plugged in later, and
    // reads the pad itself should the game not have done so for a moment.
    void tick();

private:
    std::uint64_t base_ = 0;
    std::uint64_t size_ = 0;
};

}  // namespace mt::plugin
