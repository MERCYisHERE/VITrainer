// Test fixture: a stand-in `xinput1_4.dll` whose pad state the test sets.
//
// The Luau plugin reads the pad through whichever XInput module the process has already
// loaded. The ecosystem tests load this one by full path, so `vise.input.pad_*` can be
// driven end to end without a controller and without touching the system XInput.

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

#include <cstdint>

namespace {

struct GamepadRaw {
    std::uint16_t wButtons;
    std::uint8_t bLeftTrigger;
    std::uint8_t bRightTrigger;
    std::int16_t sThumbLX;
    std::int16_t sThumbLY;
    std::int16_t sThumbRX;
    std::int16_t sThumbRY;
};
static_assert(sizeof(GamepadRaw) == 12);

struct StateRaw {
    std::uint32_t dwPacketNumber;
    GamepadRaw Gamepad;
};
static_assert(sizeof(StateRaw) == 16);

constexpr DWORD slot_count = 4u;

SRWLOCK g_lock = SRWLOCK_INIT;
bool g_connected[slot_count]{};
GamepadRaw g_pads[slot_count]{};
std::uint32_t g_packet = 0u;
std::uint32_t g_polls = 0u;

} // namespace

extern "C" {

__declspec(dllexport) DWORD WINAPI XInputGetState(DWORD index, void* state)
{
    if (!state)
        return ERROR_BAD_ARGUMENTS;
    ::AcquireSRWLockExclusive(&g_lock);
    ++g_polls;
    DWORD result = ERROR_DEVICE_NOT_CONNECTED;
    if (index < slot_count && g_connected[index]) {
        auto* out = static_cast<StateRaw*>(state);
        out->dwPacketNumber = g_packet;
        out->Gamepad = g_pads[index];
        result = ERROR_SUCCESS;
    }
    ::ReleaseSRWLockExclusive(&g_lock);
    return result;
}

__declspec(dllexport) void __cdecl fake_xinput_set(std::uint32_t slot, int connected,
                                                   std::uint16_t buttons,
                                                   std::uint8_t left_trigger,
                                                   std::uint8_t right_trigger, std::int16_t lx,
                                                   std::int16_t ly, std::int16_t rx,
                                                   std::int16_t ry)
{
    if (slot >= slot_count)
        return;
    ::AcquireSRWLockExclusive(&g_lock);
    g_connected[slot] = connected != 0;
    g_pads[slot] = GamepadRaw{buttons, left_trigger, right_trigger, lx, ly, rx, ry};
    ++g_packet;
    ::ReleaseSRWLockExclusive(&g_lock);
}

// How many times XInputGetState has been called.
__declspec(dllexport) std::uint32_t __cdecl fake_xinput_polls(void)
{
    ::AcquireSRWLockShared(&g_lock);
    const std::uint32_t polls = g_polls;
    ::ReleaseSRWLockShared(&g_lock);
    return polls;
}

} // extern "C"
