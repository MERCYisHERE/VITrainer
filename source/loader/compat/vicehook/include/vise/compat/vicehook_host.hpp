#pragma once

/*
 * RAII helper for VISE hosts (vise_core.dll and offline test hosts) to preload
 * and bind VISE's clean-room ViceHook.dll before loading plugins.
 */

#include <vise/compat/vicehook_bridge.h>
#include <vise/native_registry.hpp>
#include <vise/offline_core.hpp>
#include <vise/offline_module.hpp>

#include <filesystem>
#include <memory>
#include <utility>
#include <vector>

#ifdef _WIN32
#  include <tlhelp32.h>
#endif

namespace vise::compat {

inline bool is_external_vicehook_loaded_in_process() noexcept
{
#ifdef _WIN32
    const auto classify = [](DWORD flags, const wchar_t* name_or_address) {
        HMODULE existing = nullptr;
        if (!GetModuleHandleExW(flags, name_or_address, &existing))
            return false;
        const bool external = GetProcAddress(existing, "vise_compat_vicehook_init") == nullptr;
        FreeLibrary(existing);
        return external;
    };
    if (classify(0, L"ViceHook.dll"))
        return true;
    if (!GetModuleHandleW(L"ViceHook.dll"))
        return false;

    // A name-only lookup is ambiguous when two copies are loaded by full path.
    const HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, GetCurrentProcessId());
    if (snapshot == INVALID_HANDLE_VALUE)
        return true;
    bool external = false;
    MODULEENTRY32W module{};
    module.dwSize = sizeof(module);
    for (BOOL more = Module32FirstW(snapshot, &module); more;
         more = Module32NextW(snapshot, &module)) {
        if (CompareStringOrdinal(module.szModule, -1, L"ViceHook.dll", -1, TRUE) == CSTR_EQUAL &&
            classify(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                     reinterpret_cast<const wchar_t*>(module.modBaseAddr))) {
            external = true;
            break;
        }
    }
    CloseHandle(snapshot);
    return external;
#else
    return false;
#endif
}

class ViceHookHostAttachment {
public:
    explicit ViceHookHostAttachment(vise::offline::Core& core) noexcept : core_(core) {}

    ~ViceHookHostAttachment() noexcept
    {
        detach();
    }

    ViceHookHostAttachment(const ViceHookHostAttachment&) = delete;
    ViceHookHostAttachment& operator=(const ViceHookHostAttachment&) = delete;

    // Attempts to load ViceHook.dll from an explicit path and bind it to Core.
    bool attach_from_path(const std::filesystem::path& dll_path,
                          const vise_vh_compat_services_v1* supplied_services = nullptr) noexcept
    {
        detach();
        if (dll_path.empty() || is_external_vicehook_loaded_in_process())
            return false;

        try {
            auto module = std::make_unique<OfflineModule>(dll_path, false);
            if (!module->loaded())
                return false;

            const auto init_fn =
                module->symbol<vise_compat_vicehook_init_fn>("vise_compat_vicehook_init");
            const auto shutdown_fn =
                module->symbol<vise_compat_vicehook_shutdown_fn>("vise_compat_vicehook_shutdown");
            if (!init_fn)
                return false;

            auto session = std::make_unique<vise::offline::Core::Plugin>(core_);
            auto attached_path = dll_path;
            set_native_exists_fn_ = module->symbol<vise_compat_vicehook_set_native_exists_fn>(
                "vise_compat_vicehook_set_native_exists");
            get_stats_fn_ = module->symbol<vise_compat_vicehook_get_stats_fn>(
                "vise_compat_vicehook_get_stats");
            configure_fn_ = module->symbol<vise_compat_vicehook_configure_fn>(
                "vise_compat_vicehook_configure");

            module_ = std::move(module);
            session_ = std::move(session);
            if (session_->start(init_fn, shutdown_fn) != VISE_OK) {
                set_native_exists_fn_ = nullptr;
                configure_fn_ = nullptr;
                detach();
                return false;
            }
            if (set_native_exists_fn_)
                set_native_exists_fn_(&ViceHookHostAttachment::query_native_exists, &core_);
            if (configure_fn_) {
                constexpr char offline[] = "VISE offline host";
                vise_vh_compat_services_v1 services{};
                services.size = sizeof(services);
                services.ctx = &core_;
                services.layer = {offline, sizeof(offline) - 1};
                services.native_count = &ViceHookHostAttachment::query_native_count;
                control_.size = sizeof(control_);
                if (!configure_fn_(supplied_services ? supplied_services : &services, &control_)) {
                    detach();
                    return false;
                }
            }
            attached_path_ = std::move(attached_path);
            return true;
        } catch (...) {
            detach();
            return false;
        }
    }

    // Searches candidate directories in priority order for ViceHook.dll and
    // attaches the first valid one found.
    bool attach_from_search_dirs(const std::vector<std::filesystem::path>& dirs) noexcept
    {
        std::error_code ec;
        for (const auto& dir : dirs) {
            if (dir.empty())
                continue;
            const auto candidate = dir / "ViceHook.dll";
            ec.clear();
            if (std::filesystem::is_regular_file(candidate, ec) && !ec) {
                if (attach_from_path(candidate))
                    return true;
            }
        }
        return false;
    }

    void detach() noexcept
    {
        if (session_) {
            session_->stop();
            session_.reset();
        }
        if (set_native_exists_fn_) {
            set_native_exists_fn_(nullptr, nullptr);
            set_native_exists_fn_ = nullptr;
        }
        get_stats_fn_ = nullptr;
        if (configure_fn_) {
            (void)configure_fn_(nullptr, nullptr);
            configure_fn_ = nullptr;
        }
        control_ = {};
        module_.reset();
        attached_path_.clear();
    }

    bool attached() const noexcept { return session_ != nullptr && module_ != nullptr; }

    const std::filesystem::path& path() const noexcept { return attached_path_; }
    const vise_vh_compat_control_v1& control() const noexcept { return control_; }

    static int VISE_CALL query_native_count(void* ctx) noexcept
    {
        const auto* core = static_cast<const vise::offline::Core*>(ctx);
        const auto* registry = core ? core->native_registry() : nullptr;
        return registry ? static_cast<int>(registry->count()) : 0;
    }

    bool query_stats(vise_vh_compat_stats_v1& out) const noexcept
    {
        if (!get_stats_fn_)
            return false;
        out = {};
        out.size = sizeof(out);
        return get_stats_fn_(&out) != 0;
    }

private:
    static int VISE_CALL query_native_exists(void* ctx, uint64_t hash) noexcept
    {
        const auto* core = static_cast<const vise::offline::Core*>(ctx);
        if (!core)
            return 0;
        const auto* registry = core->native_registry();
        return (registry && registry->contains(hash)) ? 1 : 0;
    }

    vise::offline::Core& core_;
    std::unique_ptr<OfflineModule> module_;
    std::unique_ptr<vise::offline::Core::Plugin> session_;
    vise_compat_vicehook_set_native_exists_fn set_native_exists_fn_ = nullptr;
    vise_compat_vicehook_get_stats_fn get_stats_fn_ = nullptr;
    vise_compat_vicehook_configure_fn configure_fn_ = nullptr;
    vise_vh_compat_control_v1 control_{};
    std::filesystem::path attached_path_;
};

} // namespace vise::compat
