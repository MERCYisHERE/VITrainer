// The native mod loader calls bbc_mod_init after loading a DLL from the runner's mods directory.
// The core uses its existing image detector and script hooks, so it does not need the game
// addresses passed to this adapter.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>

#include <atomic>
#include <cstdint>
#include <filesystem>
#include <string>
#include <vector>

namespace {

std::atomic_bool starting{false};

struct CoreStatusInfo {
    std::uint32_t size;
    std::int32_t state;
    std::uint32_t loaded_plugins;
    std::uint32_t failed_plugins;
    std::uint64_t matched_image_base;
};

std::filesystem::path get_module_dir(HMODULE mod)
{
    std::wstring path(32768, L'\0');
    const DWORD size = GetModuleFileNameW(mod, path.data(), static_cast<DWORD>(path.size()));
    if (size == 0 || size >= path.size()) {
        return {};
    }
    path.resize(size);
    return std::filesystem::path(path).parent_path();
}

bool is_core_already_running() noexcept
{
    HMODULE core = GetModuleHandleW(L"vise_core.dll");
    if (!core) {
        return false;
    }
    using GetStatusFn = int(__cdecl*)(CoreStatusInfo*);
    const auto get_status = reinterpret_cast<GetStatusFn>(GetProcAddress(core, "vise_core_get_status"));
    if (!get_status) {
        return false;
    }
    CoreStatusInfo info{};
    info.size = sizeof(info);
    return get_status(&info) != 0 && info.state != 0;
}

bool start_core(HMODULE self)
{
    if (is_core_already_running()) {
        return true;
    }

    const auto mods_directory = get_module_dir(self);
    if (mods_directory.empty()) {
        return false;
    }

    // Search runner directories across all translation layers:
    // 1. Direct parent of mods\ (VODKA, Whiskey, VIctory, LARP bin\mods\)
    // 2. Parent's bin\ subfolder (LARP root mods\ -> bin\vise_core.dll)
    // 3. Running host executable's own directory (universal fallback)
    std::vector<std::filesystem::path> candidates;
    const auto parent = mods_directory.parent_path();
    if (!parent.empty()) {
        candidates.push_back(parent);
        candidates.push_back(parent / L"bin");
    }
    const auto exe_dir = get_module_dir(nullptr);
    if (!exe_dir.empty()) {
        candidates.push_back(exe_dir);
    }

    std::filesystem::path runner;
    std::filesystem::path core_path;
    std::error_code ec;
    for (const auto& dir : candidates) {
        const auto probe = dir / L"vise_core.dll";
        if (std::filesystem::is_regular_file(probe, ec) && !ec) {
            runner = dir;
            core_path = probe;
            break;
        }
        ec.clear();
    }
    if (core_path.empty()) {
        return false;
    }

    HMODULE core = LoadLibraryExW(core_path.c_str(), nullptr,
                                 LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!core) {
        return false;
    }
    using Bootstrap = int(__cdecl*)(const wchar_t*);
    const auto bootstrap = reinterpret_cast<Bootstrap>(GetProcAddress(core, "vise_core_bootstrap"));
    if (bootstrap && bootstrap(runner.c_str())) {
        // Keep the core mapped for the lifetime of its worker and the installed game hooks.
        return true;
    }
    FreeLibrary(core);
    return false;
}

DWORD WINAPI start_core_worker(void* self) noexcept
{
    bool started = false;
    try {
        started = start_core(static_cast<HMODULE>(self));
    } catch (...) {
    }
    if (!started) {
        starting.store(false);
        OutputDebugStringW(L"VITrainer: native mod bootstrap could not start vise_core.dll\n");
    }
    FreeLibraryAndExitThread(static_cast<HMODULE>(self), started ? 0 : 1);
}

}  // namespace

extern "C" __declspec(dllexport) void bbc_mod_init(std::uintptr_t, std::uint32_t) noexcept
{
    if (starting.exchange(true)) {
        return;
    }
    HMODULE self = nullptr;
    if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                          reinterpret_cast<LPCWSTR>(&bbc_mod_init), &self)) {
        if (HANDLE thread = CreateThread(nullptr, 0, start_core_worker, self, 0, nullptr)) {
            CloseHandle(thread);
            return;
        }
        FreeLibrary(self);
    }
    starting.store(false);
}
