#pragma once
#include <windows.h>
#include <string>
#include "../../runner_paths.hpp"
namespace vise_menu::art {
using vise::launcher::env;

inline std::wstring under(std::wstring dir) {
    for (int i = 0; i < 5 && !dir.empty(); ++i) {
        auto p = dir + L"\\data\\ttdb\\ui\\ttdb_ui.ttpf";
        DWORD attr = GetFileAttributesW(p.c_str());
        if (attr != INVALID_FILE_ATTRIBUTES && !(attr & FILE_ATTRIBUTE_DIRECTORY)) return p;
        auto at = dir.find_last_of(L"/\\");
        if (at == std::wstring::npos) break;
        dir.resize(at);
    }
    return {};
}

inline std::wstring storePath(const std::wstring& mods) {
    const auto override_dir = env(L"VISE_GAME_DIR");
    if (!override_dir.empty()) return under(override_dir);
    if (auto p = under(mods); !p.empty()) return p;
    namespace fs = std::filesystem;
    wchar_t buf[4096]{};
    const DWORD n = GetModuleFileNameW(nullptr, buf, 4096);
    const auto exe = n && n < 4096 ? fs::path(buf).parent_path() : fs::path{};
    std::string tried;
    const auto root = vise::launcher::find_game_root(mods, exe, [](const fs::path& dir) {
        std::error_code ec;
        return fs::is_regular_file(dir / L"data/ttdb/ui/ttdb_ui.ttpf", ec);
    }, tried);
    if (!root.empty()) return (root / L"data/ttdb/ui/ttdb_ui.ttpf").wstring();
    std::error_code ec;
    if (auto p = under(exe.wstring()); !p.empty()) return p;
    return under(fs::current_path(ec).wstring());
}

} // namespace vise_menu::art
