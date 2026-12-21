#include <vicehook/nativecaller.h>

#include <cstdint>
#include <cstring>

struct MockViceHookState {
    int attach_called = 0;
    int detach_called = 0;
    int primary_iterations = 0;
    int aux_iterations = 0;
    uint32_t game_version = 0;
    uint32_t hook_version = 0;
    int game_base_nonnull = 0;
    int native_exists_known = 0;
    int native_exists_unknown = 1;
    int64_t add_result = 0;
    Entity entity_result{};
    int spawn_veh_ok = 0;
    int spawn_ped_ok = 0;
    int add_cash_ok = 0;
    int flow_rc = -1;
    int flow_wrote_msg = 0;
    int key_events = 0;
    DWORD last_key = 0;
    BOOL last_was_down = FALSE;
    BOOL last_is_up = FALSE;
    BOOL last_with_alt = FALSE;
    BOOL last_extended = FALSE;
    int on_load_calls = 0;
    uint64_t on_load_native = 0;
};

namespace {

constexpr uint64_t kHashAdd = 0x1122334455667788ull;
constexpr uint64_t kHashGetEntity = 0x2233445566778899ull;
constexpr uint64_t kHashUnknown = 0xF00DF00DF00DF00Dull;

MockViceHookState g_state{};

void on_keyboard(DWORD key, WORD /*repeats*/, BYTE /*scanCode*/, BOOL isExtended,
                 BOOL isWithAlt, BOOL wasDownBefore, BOOL isUpNow)
{
    ++g_state.key_events;
    g_state.last_key = key;
    g_state.last_was_down = wasDownBefore;
    g_state.last_is_up = isUpNow;
    g_state.last_with_alt = isWithAlt;
    g_state.last_extended = isExtended;
}

void primary_main()
{
    for (;;) {
        ++g_state.primary_iterations;
        if (g_state.primary_iterations == 1) {
            g_state.game_version = getGameVersion();
            g_state.hook_version = getHookVersion();
            g_state.game_base_nonnull = getGameBase() != nullptr ? 1 : 0;
            g_state.native_exists_known = nativeExists(kHashAdd) ? 1 : 0;
            g_state.native_exists_unknown = nativeExists(kHashUnknown) ? 1 : 0;

            logLine("mock_vicehook_plugin: primary fiber running");
            g_state.add_result = vh::invoke<int64_t>(kHashAdd, int64_t{100}, int64_t{234});
            g_state.entity_result = vh::invoke<Entity>(kHashGetEntity);

            drawRect(0.05f, 0.10f, 0.25f, 0.30f, 0x224466EEu);
            drawText("ViceHook Panel", 0.07f, 0.12f, 0.025f, 0xFFFFFFFFu, 1);
            showNotification("ViceHook compat active");
            blockGameInput(VH_BLOCK_KEYBOARD);

            Vehicle veh{};
            g_state.spawn_veh_ok =
                spawnVehicle(0xCAFE0001ull, Vector3{10.0f, 20.0f, 30.0f}, 1.25f, &veh) ? 1 : 0;
            Ped ped{};
            g_state.spawn_ped_ok =
                spawnPed(0xCAFE0002ull, Vector3{1.0f, 2.0f, 3.0f}, 0.5f, &ped) ? 1 : 0;
            g_state.add_cash_ok = addStoryCash() ? 1 : 0;

            char flow_buf[128]{};
            g_state.flow_rc = flowRun("", flow_buf, static_cast<int>(sizeof(flow_buf)));
            g_state.flow_wrote_msg = flow_buf[0] != '\0' ? 1 : 0;
        }
        WAIT(40);
    }
}

void aux_main()
{
    for (;;) {
        ++g_state.aux_iterations;
        scriptWait(0);
    }
}

} // namespace

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID /*reserved*/)
{
    if (reason == DLL_PROCESS_ATTACH) {
        g_state = MockViceHookState{};
        ++g_state.attach_called;
        scriptRegister(instance, &primary_main);
        scriptRegisterAdditionalThread(instance, &aux_main);
        keyboardHandlerRegister(&on_keyboard);
    } else if (reason == DLL_PROCESS_DETACH) {
        ++g_state.detach_called;
        keyboardHandlerUnregister(&on_keyboard);
        scriptUnregister(instance);
    }
    return TRUE;
}

extern "C" __declspec(dllexport) const MockViceHookState* mock_vh_get_state(void)
{
    return &g_state;
}

extern "C" __declspec(dllexport) void ViceHookOnLoad()
{
    ++g_state.on_load_calls;
    g_state.on_load_native = vh::invoke<uint64_t>(kHashAdd, uint64_t{1}, uint64_t{2});
}
