#pragma once

#include <cstdint>
#include <filesystem>
#include <string>
#include <vector>

namespace vise::core {

// Built-in game UI backdrop presets decoded from data/ttdb/ui/ttdb_ui.ttpf.
constexpr uint32_t kGameBackdropSettingsPalms = 0u;  // 0x7186C9C8F9D86E69 (2048x1024 BC7, native Settings 3-palm silhouette)
constexpr uint32_t kGameBackdropAlertPalms = 1u;     // 0xAA0AB9DB55F68AC8 (2048x1024 BC7, warning halftone palms)
constexpr uint32_t kGameBackdropFence = 2u;          // 0x0F5DBED6896C69C7 (2048x1024 BC7)
constexpr uint32_t kGameBackdropPool = 3u;           // 0xD4F2E0FD0B83F7DD (2048x1024 BC7)
constexpr uint32_t kGameBackdropFlamingos = 4u;      // 0x79A450A2AB8566A4 (2048x1024 BC7)
constexpr uint32_t kGameBackdropPresetCount = 5u;

struct GameBackdropTexture {
    uint32_t preset = 0u;
    uint32_t width = 0u;
    uint32_t height = 0u;
    uint32_t dxgi_format = 0u;  // 98 = DXGI_FORMAT_BC7_UNORM
    std::vector<uint8_t> linear_blocks;
};

// Locates the title's data/ttdb/ui/ttdb_ui.ttpf pool across standalone and runner layouts.
std::filesystem::path find_ui_texture_pool(const std::filesystem::path& vise_root);

// Reads, decompresses (zlib), and untiles (Gfx10) a preset backdrop from ttdb_ui.ttpf.
bool load_game_backdrop_from_pool(const std::filesystem::path& pool_path,
                                  uint32_t preset,
                                  GameBackdropTexture& out,
                                  std::string& error_out);

}  // namespace vise::core
