#pragma once

#include <vise/offline_core.hpp>

namespace vise::core {
offline::Core::PauseInput sample_pause_input(const vise_draw_api_v1& draw) noexcept;
}
