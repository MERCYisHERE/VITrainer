#pragma once

#include <filesystem>

namespace vise::offline::detail {

enum class PluginBinary { unreadable, invalid, plain, sdk, shvi };

// Inspect only the file's own exports, without running loader entry points.
PluginBinary inspect_plugin_binary(const std::filesystem::path& path);

#ifdef _WIN32
enum class ViceHookBinary { other, external, vise_bridge };

ViceHookBinary inspect_vicehook_binary(const std::filesystem::path& path);
bool imports_vicehook(const std::filesystem::path& plugin,
                      const std::filesystem::path& source);
#else
inline bool imports_vicehook(const std::filesystem::path&,
                             const std::filesystem::path&) noexcept {
    return false;
}
#endif

} // namespace vise::offline::detail
