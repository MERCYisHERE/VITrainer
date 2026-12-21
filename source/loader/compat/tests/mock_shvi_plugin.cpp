#include <shvi/shvi.hpp>

#include <atomic>
#include <cstdint>
#include <cstring>

struct MockShviState {
    int load_called = 0;
    int unload_called = 0;
    int abi_compatible = 0;
    int game_name_ok = 0;
    uint32_t game_build = 0;
    int is_blocked = -1;
    int tick_count = 0;
    int fiber_iterations = 0;
    int owner_tick_ok = 0;
    int exists_bare = 0;
    int exists_missing = 1;
    int32_t clock_hours = -1;
    int64_t add_result = 0;
    uint32_t string_hash_result = 0;
    int subtitle_rc = -99;
    int help_rc = -99;
    uint64_t help_id = 0;
    int ped_rc = -99;
    int key_events = 0;
    uint32_t last_vk = 0;
    int last_down = -1;
    int present_dup_rc = 0;
    int present_unreg_rc = 0;
    int game_find_unique_ok = 0;
    uint32_t game_find_unique_matches = 0;
    int game_find_dup_null = 0;
    uint32_t game_find_dup_matches = 0;
    int game_call_ok = 0;
    uint64_t game_call_result = 0;
    int game_call_fault_rc = 0;
    int notify_rc = -99;
    int input_block_rc = -99;
};

namespace {

MockShviState g_state{};

uint64_t sample_native_math(uint64_t a, uint64_t b, uint64_t c)
{
    return (a * 10ull) + b + c;
}

uint64_t sample_faulting_fn()
{
    // Non-null, aligned unmapped address: triggers SIGSEGV / ACCESS_VIOLATION
    // without tripping UBSan's null-dereference runtime check.
    const volatile uintptr_t addr = 0x1000u;
    const volatile int* bad = reinterpret_cast<const volatile int*>(addr);
    return static_cast<uint64_t>(*bad);
}

void on_present(const shvi_present_info* /*info*/, void* /*user*/) {}

void on_key(uint32_t vk, int is_down, void* /*user*/)
{
    ++g_state.key_events;
    g_state.last_vk = vk;
    g_state.last_down = is_down;
}

void on_tick(void* /*user*/)
{
    ++g_state.tick_count;
}

void script_main(void* /*user*/)
{
    const shvi_api* a = shvi::api();
    for (;;) {
        ++g_state.fiber_iterations;
        if (g_state.fiber_iterations == 1) {
            g_state.owner_tick_ok = (shvi::script_owner_tick() == SHVI_OK) ? 1 : 0;
            g_state.exists_bare = shvi::native_exists("GET_CLOCK_HOURS") ? 1 : 0;
            g_state.exists_missing = shvi::native_exists("NON_EXISTENT_NATIVE_XYZ") ? 1 : 0;

            g_state.clock_hours = shvi::invoke<int32_t>(shvi::sdk::EngineHash("GET_CLOCK_HOURS"));
            g_state.add_result =
                shvi::invoke<int64_t>(0x1122334455667788ull, int64_t{19}, int64_t{23});
            g_state.string_hash_result =
                shvi::invoke<uint32_t>(shvi::sdk::EngineHash("STRING_HASH"), "player_zero");

            // Synthetic SHVI UI drawing natives
            shvi::invoke<void>(shvi::sdk::EngineHash("UI_DRAW_RECT"),
                               0.10f, 0.20f, 0.30f, 0.15f, uint32_t{0x336699CCu});
            shvi::invoke<void>(shvi::sdk::EngineHash("UI_DRAW_TEXT"),
                               "SHVI Compat Menu", 0.12f, 0.22f, 0.03f, int32_t{0},
                               uint32_t{0xFFFFFFFFu}, int32_t{0});

            g_state.subtitle_rc = shvi::hud_subtitle_show("Mock Objective", 2500);
            g_state.help_rc = shvi::hud_help_show("Mock Help", 2500, &g_state.help_id);

            shvi_entity_ref ped{};
            g_state.ped_rc = shvi::ped_create(0xABCD0001ull, 1.0f, 2.0f, 3.0f, 0.5f, 1000u, &ped);
            g_state.input_block_rc = shvi::input_block(SHVI_INPUT_BLOCK_KEYBOARD);

            // Pattern scan on fake target image
            std::size_t img_size = 0;
            void* img = shvi::game_image(&img_size);
            if (img && img_size > 0) {
                void* hit = shvi::game_find("DE AD ? BE EF", &g_state.game_find_unique_matches);
                g_state.game_find_unique_ok = (hit != nullptr) ? 1 : 0;

                void* dup = shvi::game_find("AA BB CC", &g_state.game_find_dup_matches);
                g_state.game_find_dup_null = (dup == nullptr) ? 1 : 0;
            }

            // Fault-guarded game_call
            const uint64_t args[3] = {4u, 2u, 0u};
            uint64_t res = 0u;
            const int call_rc = shvi::game_call(
                reinterpret_cast<void*>(&sample_native_math), 0u, args, 3u, &res);
            g_state.game_call_ok = (call_rc == SHVI_OK) ? 1 : 0;
            g_state.game_call_result = res;

            g_state.game_call_fault_rc = shvi::game_call(
                reinterpret_cast<void*>(&sample_faulting_fn), 0u, nullptr, 0u, &res);

            if (a && a->log)
                a->log("mock_shvi_plugin: first fiber iteration complete");
        }
        shvi::wait(50u);
    }
}

} // namespace

extern "C" {

SHVI_PLUGIN_EXPORT int shvi_plugin_load(const shvi_api* api)
{
    g_state = MockShviState{};
    ++g_state.load_called;
    shvi::api() = api;
    g_state.abi_compatible = shvi_api_compatible(api) ? 1 : 0;
    if (!api || !shvi_api_compatible(api))
        return SHVI_E_ABI_MISMATCH;

    const char* name = api->game_name ? api->game_name() : nullptr;
    g_state.game_name_ok = (name && std::strcmp(name, "gta6") == 0) ? 1 : 0;
    g_state.game_build = api->game_build ? api->game_build() : 0u;
    g_state.is_blocked = api->is_blocked ? api->is_blocked() : -1;

    if (api->log)
        api->log("mock_shvi_plugin loaded");
    g_state.notify_rc = shvi::notify("SHVI compat active", 3000);

    if (api->script_register(SHVI_THIS_MODULE, &script_main, nullptr) != SHVI_OK)
        return SHVI_E_FAILED;
    if (api->tick_register(SHVI_THIS_MODULE, &on_tick, nullptr) != SHVI_OK)
        return SHVI_E_FAILED;
    if (api->keyboard_register(&on_key, nullptr) != SHVI_OK)
        return SHVI_E_FAILED;

    if (shvi::present_register(&on_present, nullptr) != SHVI_OK)
        return SHVI_E_FAILED;
    g_state.present_dup_rc = shvi::present_register(&on_present, nullptr);
    g_state.present_unreg_rc = shvi::present_unregister(&on_present, nullptr);

    return SHVI_OK;
}

SHVI_PLUGIN_EXPORT void shvi_plugin_unload(void)
{
    ++g_state.unload_called;
    if (shvi::api() && shvi::api()->module_unregister)
        shvi::api()->module_unregister(SHVI_THIS_MODULE);
}

SHVI_PLUGIN_EXPORT const MockShviState* mock_shvi_get_state(void)
{
    return &g_state;
}

} // extern "C"
