// VISE entry points: checks the ABI, loads the ini, checks the game build and
// the gearbox function's bytes, then installs the gearbox hook, the input path
// and the vehicle probe (docs/ARCHITECTURE.md, startup sequence). On any
// mismatch: one log line, and the game is left alone.
#include <windows.h>

#include <cstring>
#include <string>
#include <string_view>

#include <vise.h>

#include "core/config.hpp"
#include "core/game_facts.hpp"
#include "plugin/game_prompt.hpp"
#include "plugin/gearbox_hook.hpp"
#include "plugin/host_log.hpp"
#include "plugin/hud.hpp"
#include "plugin/input_keyboard.hpp"
#include "plugin/input_sdl3.hpp"
#include "plugin/input_title.hpp"
#include "plugin/pad_shift.hpp"
#include "plugin/plugin_state.hpp"
#include "plugin/vehicle_probe.hpp"
#include "plugin/vise_util.hpp"

namespace {

using namespace mt;

const vise_host_api_v1* g_host = nullptr;
Config g_config;
vise_handle_t g_wait_tick{};
bool g_image_checked = false;

// The input paths (D3): the runner's SDL3 and the game's own GameInput. Both are listened to,
// each from when it is there; core/pad_router.hpp says which one counts.
plugin::Sdl3InputSource g_sdl3;
plugin::TitleInputSource g_title;
struct InputPath {
    plugin::InputSource* source;
    bool settled = false;    // nothing left to try
    bool installed = false;
};
InputPath g_inputs[] = {{&g_sdl3}, {&g_title}};
bool g_input_wanted = false;  // the game's hooks are in: the pad may be hooked too
bool g_title_drove = false;   // for the log

using plugin::sv;

// ManualTransmission.ini in the plugins folder, also when VISE's hot reload
// runs us from a shadow copy in plugins\.vise-hot\ (core: ini_path_for_module).
std::wstring ini_path() {
    HMODULE self = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                       reinterpret_cast<LPCWSTR>(&ini_path), &self);
    wchar_t buf[MAX_PATH * 2]{};
    const DWORD n = GetModuleFileNameW(self, buf, static_cast<DWORD>(std::size(buf)));
    return ini_path_for_module(std::wstring_view(buf, n));
}

// For the log: a wide path as UTF-8.
std::string narrow(const std::wstring& w) {
    const int n = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), nullptr, 0, nullptr, nullptr);
    std::string out(static_cast<std::size_t>(n > 0 ? n : 0), '\0');
    if (n > 0) WideCharToMultiByte(CP_UTF8, 0, w.c_str(), static_cast<int>(w.size()), out.data(), n, nullptr, nullptr);
    return out;
}

void load_config() {
    const std::wstring path = ini_path();
    const auto text = plugin::read_text_file(path);
    if (!text) {
        MT_INFO("no %s, using defaults", narrow(path).c_str());
        return;
    }
    MT_INFO("settings from %s", narrow(path).c_str());
    auto result = parse_config(*text);
    for (const auto& w : result.warnings) MT_WARN("ini: %s", w.c_str());
    g_config = result.config;
    auto name_or_off = [](std::uint32_t b) { return b ? button_name(b) : std::string_view("off"); };
    const auto up = button_name(g_config.shift_up), down = button_name(g_config.shift_down);
    const auto clutch = name_or_off(g_config.clutch), hands_off = name_or_off(g_config.hands_off);
    const auto gauge_toggle = name_or_off(g_config.gauge_toggle);
    MT_INFO("settings: up=%.*s down=%.*s clutch=%.*s hands_off=%.*s gauge_toggle=%.*s start=%s hud=%d speed=%.*s log=%d",
            static_cast<int>(up.size()), up.data(), static_cast<int>(down.size()), down.data(),
            static_cast<int>(clutch.size()), clutch.data(), static_cast<int>(hands_off.size()), hands_off.data(),
            static_cast<int>(gauge_toggle.size()), gauge_toggle.data(),
            g_config.start_manual ? "manual" : "auto", g_config.hud,
            static_cast<int>(speed_unit_name(g_config.speed_unit).size()), speed_unit_name(g_config.speed_unit).data(),
            g_config.log);
    if (g_config.input == InputMode::Keyboard) {
        auto key_or_off = [](std::uint8_t k) { return k ? key_name(k) : std::string("off"); };
        MT_INFO("settings: input=keyboard (the pad's up/down/clutch/gauge_toggle above are unused) key_up=%s "
                "key_down=%s key_clutch=%s key_toggle=%s key_gauge=%s",
                key_name(g_config.keys.up).c_str(), key_name(g_config.keys.down).c_str(),
                key_or_off(g_config.keys.clutch).c_str(), key_or_off(g_config.keys.toggle).c_str(),
                key_or_off(g_config.keys.gauge).c_str());
    } else {
        MT_INFO("settings: input=gamepad");
    }
}

// Compares game memory without faulting if it isn't readable.
// (SEH needs a function without C++ objects that unwind.)
#ifdef _MSC_VER
bool bytes_match(const void* at, const void* expected, std::size_t len) {
    __try {
        return std::memcmp(at, expected, len) == 0;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
#else
// Other compilers (MinGW) have no SEH blocks: check the pages are committed and readable first.
bool bytes_match(const void* at, const void* expected, std::size_t len) {
    const auto* p = static_cast<const std::uint8_t*>(at);
    for (std::size_t done = 0; done < len;) {
        MEMORY_BASIC_INFORMATION mbi{};
        if (VirtualQuery(p + done, &mbi, sizeof(mbi)) == 0 || mbi.State != MEM_COMMIT ||
            (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) != 0)
            return false;
        const auto end = static_cast<const std::uint8_t*>(mbi.BaseAddress) + mbi.RegionSize;
        done = static_cast<std::size_t>(end - p);
    }
    return std::memcmp(at, expected, len) == 0;
}
#endif

bool has_capability(std::string_view name) {
    int32_t present = 0;
    return g_host->query_capability(g_host->ctx, sv(name), &present) == VISE_OK && present != 0;
}

// Returns true once the image question is settled (matched or not).
bool check_target_image() {
    vise_target_image_info_v1 info{};
    info.size = sizeof(info);
    const vise_status_t st = g_host->target_image(g_host->ctx, &info);
    if (st == VISE_ERR_UNAVAILABLE) return false;  // not mapped yet: ask again next tick
    if (st != VISE_OK) {
        MT_ERROR("target_image failed (%s); staying idle", vise_status_name(st));
        return true;
    }
    const std::string_view build(info.build.data, info.build.len);
    MT_INFO("game image base=0x%llx size=0x%llx build='%.*s'", static_cast<unsigned long long>(info.base_address),
            static_cast<unsigned long long>(info.image_size), static_cast<int>(build.size()), build.data());
    if (build != game::kSupportedBuild) {
        MT_WARN("unsupported game build '%.*s' (need %.*s); staying idle", static_cast<int>(build.size()),
                build.data(), static_cast<int>(game::kSupportedBuild.size()), game::kSupportedBuild.data());
        return true;
    }
    const auto* fn = reinterpret_cast<const void*>(info.base_address + game::kGearboxUpdateRva);
    const bool prologue_ok =
        bytes_match(fn, game::kGearboxUpdatePrologue.data(), game::kGearboxUpdatePrologue.size());
    if (prologue_ok) {
        MT_INFO("gearbox prologue OK at base+0x%llx", static_cast<unsigned long long>(game::kGearboxUpdateRva));
    } else {
        MT_WARN("gearbox function bytes differ at base+0x%llx (other build, or another mod hooked it); staying idle",
                static_cast<unsigned long long>(game::kGearboxUpdateRva));
    }
    const bool hooks = has_capability("hooks");
    const bool overlay_draw = has_capability("overlay_draw");
    MT_INFO("capabilities: hooks=%d fibers=%d overlay_draw=%d", hooks, has_capability("fibers"), overlay_draw);
    if (!prologue_ok || !hooks) {
        if (!hooks) MT_WARN("VISE has no hooks capability; staying idle");
        return true;
    }
    if (!plugin::gearbox_install(g_host, info.base_address)) return true;
    plugin::vehicle_probe_install(g_host);
    plugin::hud_install(g_host, overlay_draw, ini_path());
    plugin::game_prompt_install(g_host);
    if (g_config.input == InputMode::Keyboard) plugin::keyboard_install(g_host);
    plugin::pad_shift_configure();
    g_title.set_image(info.base_address, info.image_size);
    g_input_wanted = true;  // the input paths next, from try_inputs()
    return true;
}

// Shifting starts with the first input path that works (startup step 7). Until then the
// plugin never shifts: the hook sees input_ready false.
void begin_shifting(const char* path) {
    SharedState& s = plugin::shared();
    s.manual.store(g_config.start_manual, std::memory_order_relaxed);
    s.input_ready.store(true, std::memory_order_release);
    const std::string how =
        g_config.input == InputMode::Keyboard
            ? (g_config.keys.toggle ? "press the " + key_name(g_config.keys.toggle) + " key" : "no switch key")
            : "press " + std::string(button_name(g_config.shift_up)) + " + " +
                  std::string(button_name(g_config.shift_down)) + " together";
    MT_INFO("input: %s%s; starting in %s (%s to switch)", path,
            g_config.input == InputMode::Keyboard ? " + keyboard" : "",
            g_config.start_manual ? "MANUAL" : "automatic", how.c_str());
}

void try_inputs() {
    if (!g_input_wanted) return;
    for (InputPath& in : g_inputs) {
        if (in.settled) continue;
        switch (in.source->install()) {
        case plugin::InstallResult::Installed:
            in.settled = in.installed = true;
            if (plugin::shared().input_ready.load(std::memory_order_relaxed)) {
                MT_INFO("input: %s too", in.source->name());
            } else {
                begin_shifting(in.source->name());
            }
            break;
        case plugin::InstallResult::NotYet:
            break;  // ask again next tick
        case plugin::InstallResult::Failed:
            in.settled = true;
            if (g_inputs[0].settled && g_inputs[1].settled && !g_inputs[0].installed && !g_inputs[1].installed)
                MT_WARN("input: no way to read the pad and hide buttons here; staying in automatic");
            break;
        }
    }
    if (g_inputs[1].installed) g_title.tick();
    if (const bool drives = plugin::pad_title_drives(); drives != g_title_drove) {
        g_title_drove = drives;
        MT_INFO("input: the pad is read through %s", drives ? "the game's GameInput" : "SDL3");
    }
}

void VISE_CALL startup_tick(void* /*user*/, double /*dt*/) {
    int32_t menu_open = 0;
    if (g_host->is_menu_open) (void)g_host->is_menu_open(g_host->ctx, &menu_open);
    plugin::shared().menu_blocked.store(menu_open != 0, std::memory_order_release);
    if (!g_image_checked) g_image_checked = check_target_image();
    if (g_image_checked) try_inputs();
}

}  // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info) {
    static constexpr std::string_view kName = "ManualTransmission";
    static constexpr std::string_view kVersion = MT_VERSION;
    static constexpr std::string_view kAuthor = "port of Manual-6 by jackonick";

    if (info != nullptr) {
        info->size = sizeof(*info);
        info->abi_major = VISE_ABI_MAJOR;
        info->abi_minor = VISE_ABI_MINOR;
        info->name = sv(kName);
        info->version = sv(kVersion);
        info->author = sv(kAuthor);
    }
    if (!vise_host_compatible(host)) {
        // No way to log without a compatible host; VISE reports the mismatch itself.
        return VISE_ERR_ABI_MISMATCH;
    }
    g_host = host;
    mt::plugin::log_init(host);
    MT_INFO("v%s loading (VISE ABI %u.%u)", MT_VERSION, host->abi_major, host->abi_minor);

    load_config();
    mt::plugin::set_config(g_config);
    if (!g_config.enabled) {
        MT_INFO("enabled = false in the ini; doing nothing");
        return VISE_OK;
    }

    g_image_checked = check_target_image();
    if (!g_image_checked) MT_INFO("game image not matched yet; checking again from the script tick");
    try_inputs();
    host->register_tick(host->ctx, &startup_tick, nullptr, &g_wait_tick);
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host) {
    if (vise_handle_valid(g_wait_tick)) host->unregister_tick(host->ctx, g_wait_tick);
    for (InputPath& in : g_inputs)
        if (in.installed) in.source->uninstall();
    mt::plugin::shared().input_ready.store(false, std::memory_order_relaxed);
    mt::plugin::keyboard_shutdown(host);
    mt::plugin::game_prompt_shutdown(host);
    mt::plugin::hud_shutdown(host);
    mt::plugin::vehicle_probe_shutdown(host);
    mt::plugin::gearbox_shutdown(host);
    MT_INFO("unloaded");
    mt::plugin::log_init(nullptr);
    g_host = nullptr;
}
