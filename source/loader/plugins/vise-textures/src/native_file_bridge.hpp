#pragma once

#include "runner_files.hpp"

#include <filesystem>

// The proxy is loaded synchronously by Darner before mods::file_reads::look().
// Keep the cache opt-in and the first pool open there; publish the actual views
// later, outside loader lock, from vise-textures' normal staging path.
namespace vise_textures {
struct NativeFileBridge {
    bool (*bind)(runner_files::ViewOf, runner_files::Log) noexcept;
    void (*remove)() noexcept;
    bool (*idle)() noexcept;
};

void prepare_native_file_bridge(HMODULE runner) noexcept;
void prepare_native_file_bridge_for_proxy(HMODULE proxy) noexcept;

// By path: Darner imports Windows' xinput1_4.dll too, and the name alone can find that one.
inline const NativeFileBridge* find_native_file_bridge(const std::filesystem::path& root) {
    const auto proxy = GetModuleHandleW((root / L"xinput1_4.dll").c_str());
    const auto get = proxy ? reinterpret_cast<const NativeFileBridge* (*)() noexcept>(
        GetProcAddress(proxy, "vise_native_file_bridge")) : nullptr;
    return get ? get() : nullptr;
}
}

extern "C" __declspec(dllexport) const vise_textures::NativeFileBridge*
vise_native_file_bridge() noexcept;
