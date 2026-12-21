// Test fixture: a stand-in `SDL3.dll` whose gamepad state the test controls.
//
// The Luau plugin probes an already-loaded `SDL3.dll` first via GetModuleHandleW,
// so loading this fixture by full path lets end-to-end Luau tests exercise native
// PlayStation DualSense / DualShock support and runner-safety invariants offline.

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include <algorithm>
#include <array>
#include <cstdint>
#include <cstdlib>
#include <cstring>

namespace {

constexpr std::uint32_t kSdlInitGamepad = 0x00002000u;

struct FakePad {
    bool connected = false;
    std::uint32_t instance_id = 0u;
    int sdl_type = 0;
    std::uint16_t vendor_id = 0u;
    std::uint16_t product_id = 0u;
    char name[128]{};
    // Indexed by SDL_GamepadButton (0..31).
    std::uint32_t button_bits = 0u;
    std::array<std::int16_t, 6> axes{};
};

SRWLOCK g_lock = SRWLOCK_INIT;
std::uint32_t g_init_flags = kSdlInitGamepad;
std::uint32_t g_init_calls = 0u;
std::uint32_t g_quit_calls = 0u;
std::uint32_t g_update_calls = 0u;
int g_open_handles = 0;
std::uint32_t g_open_calls = 0;
FakePad g_pad{};

} // namespace

extern "C" {

__declspec(dllexport) std::uint32_t __cdecl SDL_WasInit(std::uint32_t flags)
{
    ::AcquireSRWLockShared(&g_lock);
    const std::uint32_t result = flags == 0u ? g_init_flags : (g_init_flags & flags);
    ::ReleaseSRWLockShared(&g_lock);
    return result;
}

__declspec(dllexport) bool __cdecl SDL_InitSubSystem(std::uint32_t flags)
{
    ::AcquireSRWLockExclusive(&g_lock);
    ++g_init_calls;
    g_init_flags |= flags;
    ::ReleaseSRWLockExclusive(&g_lock);
    return true;
}

__declspec(dllexport) void __cdecl SDL_QuitSubSystem(std::uint32_t flags)
{
    ::AcquireSRWLockExclusive(&g_lock);
    ++g_quit_calls;
    g_init_flags &= ~flags;
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) void __cdecl SDL_UpdateGamepads(void)
{
    ::AcquireSRWLockExclusive(&g_lock);
    ++g_update_calls;
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) std::uint32_t* __cdecl SDL_GetGamepads(int* count)
{
    ::AcquireSRWLockShared(&g_lock);
    const bool connected = g_pad.connected && g_pad.instance_id != 0u;
    const std::uint32_t id = g_pad.instance_id;
    ::ReleaseSRWLockShared(&g_lock);

    const int n = connected ? 1 : 0;
    if (count)
        *count = n;
    auto* out = static_cast<std::uint32_t*>(std::malloc(sizeof(std::uint32_t) * static_cast<std::size_t>(n + 1)));
    if (!out)
        return nullptr;
    if (connected) {
        out[0] = id;
        out[1] = 0u;
    } else {
        out[0] = 0u;
    }
    return out;
}

__declspec(dllexport) void __cdecl SDL_LockJoysticks() {}
__declspec(dllexport) void __cdecl SDL_UnlockJoysticks() {}

__declspec(dllexport) void* __cdecl SDL_GetGamepadFromID(std::uint32_t id)
{
    ::AcquireSRWLockShared(&g_lock);
    void* handle = (g_init_flags & kSdlInitGamepad) && g_pad.connected && id == g_pad.instance_id
        ? &g_pad : nullptr;
    ::ReleaseSRWLockShared(&g_lock);
    return handle;
}

__declspec(dllexport) void* __cdecl SDL_OpenGamepad(std::uint32_t instance_id)
{
    ::AcquireSRWLockExclusive(&g_lock);
    ++g_open_calls;
    void* handle = nullptr;
    if (g_pad.connected && instance_id != 0u && instance_id == g_pad.instance_id) {
        ++g_open_handles;
        handle = &g_pad;
    }
    ::ReleaseSRWLockExclusive(&g_lock);
    return handle;
}

__declspec(dllexport) void __cdecl SDL_CloseGamepad(void* gamepad)
{
    if (!gamepad)
        return;
    ::AcquireSRWLockExclusive(&g_lock);
    if (g_open_handles > 0)
        --g_open_handles;
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) bool __cdecl SDL_GamepadConnected(void* gamepad)
{
    if (gamepad != &g_pad)
        return false;
    ::AcquireSRWLockShared(&g_lock);
    const bool connected = g_pad.connected;
    ::ReleaseSRWLockShared(&g_lock);
    return connected;
}

__declspec(dllexport) int __cdecl SDL_GetGamepadType(void* gamepad)
{
    if (gamepad != &g_pad)
        return 0;
    ::AcquireSRWLockShared(&g_lock);
    const int type = g_pad.sdl_type;
    ::ReleaseSRWLockShared(&g_lock);
    return type;
}

__declspec(dllexport) const char* __cdecl SDL_GetGamepadName(void* gamepad)
{
    if (gamepad != &g_pad)
        return nullptr;
    ::AcquireSRWLockShared(&g_lock);
    const char* name = g_pad.name[0] != '\0' ? g_pad.name : nullptr;
    ::ReleaseSRWLockShared(&g_lock);
    return name;
}

__declspec(dllexport) std::uint16_t __cdecl SDL_GetGamepadVendor(void* gamepad)
{
    if (gamepad != &g_pad)
        return 0u;
    ::AcquireSRWLockShared(&g_lock);
    const std::uint16_t vid = g_pad.vendor_id;
    ::ReleaseSRWLockShared(&g_lock);
    return vid;
}

__declspec(dllexport) std::uint16_t __cdecl SDL_GetGamepadProduct(void* gamepad)
{
    if (gamepad != &g_pad)
        return 0u;
    ::AcquireSRWLockShared(&g_lock);
    const std::uint16_t pid = g_pad.product_id;
    ::ReleaseSRWLockShared(&g_lock);
    return pid;
}

__declspec(dllexport) bool __cdecl SDL_GetGamepadButton(void* gamepad, int button)
{
    if (gamepad != &g_pad || button < 0 || button >= 32)
        return false;
    ::AcquireSRWLockShared(&g_lock);
    const bool down = g_pad.connected && ((g_pad.button_bits & (1u << button)) != 0u);
    ::ReleaseSRWLockShared(&g_lock);
    return down;
}

__declspec(dllexport) std::int16_t __cdecl SDL_GetGamepadAxis(void* gamepad, int axis)
{
    if (gamepad != &g_pad || axis < 0 || axis >= 6)
        return 0;
    ::AcquireSRWLockShared(&g_lock);
    const std::int16_t value = g_pad.connected ? g_pad.axes[static_cast<std::size_t>(axis)] : 0;
    ::ReleaseSRWLockShared(&g_lock);
    return value;
}

__declspec(dllexport) void __cdecl SDL_free(void* mem)
{
    std::free(mem);
}

__declspec(dllexport) void __cdecl fake_sdl3_reset(int host_initialized)
{
    ::AcquireSRWLockExclusive(&g_lock);
    g_init_flags = host_initialized ? kSdlInitGamepad : 0u;
    g_init_calls = 0u;
    g_quit_calls = 0u;
    g_update_calls = 0u;
    g_open_handles = 0;
    g_open_calls = 0;
    g_pad = FakePad{};
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) void __cdecl fake_sdl3_host_init(int initialized)
{
    ::AcquireSRWLockExclusive(&g_lock);
    g_init_flags = initialized ? kSdlInitGamepad : 0u;
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) std::uint32_t __cdecl fake_sdl3_open_calls()
{
    ::AcquireSRWLockShared(&g_lock);
    const auto count = g_open_calls;
    ::ReleaseSRWLockShared(&g_lock);
    return count;
}

__declspec(dllexport) void __cdecl fake_sdl3_set_pad(
    std::uint32_t instance_id, int connected, int sdl_type, std::uint16_t vendor_id,
    std::uint16_t product_id, const char* name, std::uint32_t button_bits, std::int16_t lx,
    std::int16_t ly, std::int16_t rx, std::int16_t ry, std::int16_t lt, std::int16_t rt)
{
    ::AcquireSRWLockExclusive(&g_lock);
    g_pad.connected = connected != 0;
    g_pad.instance_id = instance_id;
    g_pad.sdl_type = sdl_type;
    g_pad.vendor_id = vendor_id;
    g_pad.product_id = product_id;
    g_pad.name[0] = '\0';
    if (name) {
        const std::size_t len = std::min<std::size_t>(std::strlen(name), sizeof(g_pad.name) - 1u);
        std::memcpy(g_pad.name, name, len);
        g_pad.name[len] = '\0';
    }
    g_pad.button_bits = button_bits;
    g_pad.axes = {lx, ly, rx, ry, lt, rt};
    ::ReleaseSRWLockExclusive(&g_lock);
}

__declspec(dllexport) std::uint32_t __cdecl fake_sdl3_init_calls(void)
{
    ::AcquireSRWLockShared(&g_lock);
    const std::uint32_t v = g_init_calls;
    ::ReleaseSRWLockShared(&g_lock);
    return v;
}

__declspec(dllexport) std::uint32_t __cdecl fake_sdl3_quit_calls(void)
{
    ::AcquireSRWLockShared(&g_lock);
    const std::uint32_t v = g_quit_calls;
    ::ReleaseSRWLockShared(&g_lock);
    return v;
}

__declspec(dllexport) std::uint32_t __cdecl fake_sdl3_update_calls(void)
{
    ::AcquireSRWLockShared(&g_lock);
    const std::uint32_t v = g_update_calls;
    ::ReleaseSRWLockShared(&g_lock);
    return v;
}

__declspec(dllexport) int __cdecl fake_sdl3_open_handles(void)
{
    ::AcquireSRWLockShared(&g_lock);
    const int v = g_open_handles;
    ::ReleaseSRWLockShared(&g_lock);
    return v;
}

} // extern "C"
