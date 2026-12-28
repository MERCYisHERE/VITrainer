#include <vise/modshop_tables.hpp>
#include <vise/timecycle.hpp>
#include <vise_story_script.h>
#include <vise/vehicle_durability.hpp>
#include <vise/weapon_tuning.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <string>
#include <string_view>

#if defined(_WIN32) && defined(VISE_HAS_CORE_EXPORT_SMOKE_DLL) && VISE_HAS_CORE_EXPORT_SMOKE_DLL
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#  include "core_export_smoke_config.hpp"
#endif

namespace {

int g_failures = 0;

void fail_check(const char* expr, int line)
{
    std::fprintf(stderr, "FAIL (%s:%d): %s\n", __FILE__, line, expr);
    ++g_failures;
}

#define CHECK(expr)               \
    do {                          \
        if (!(expr))              \
            fail_check(#expr, __LINE__); \
    } while (false)

constexpr std::string_view kSampleModShopJson = R"json({
  "schema": "vise.modshop.v1",
  "id": "smoke_reinforced",
  "tabs": [
    { "id": "armor", "label": "Armor", "shop": "car_shop", "list": "smoke_armor_list" }
  ],
  "parts": [
    {
      "id": "smoke_hood",
      "tab": "armor",
      "template_part": "bull_part",
      "template_item": "glass_item",
      "label": "Smoke Hood Plate",
      "price": 4500,
      "strength": 8.0,
      "dent_scale": 0.5
    }
  ]
})json";

void test_portable_pull_contracts()
{
    vise::core::ModShopRegistry registry;
    const vise_modshop_api_v1* api = registry.api();
    CHECK(api != nullptr);
    CHECK(api->size == sizeof(vise_modshop_api_v1));
    CHECK(api->version == VISE_MODSHOP_API_VERSION);
    CHECK(api->ctx == &registry);
    CHECK(api->is_available(api->ctx) == 0);

    char status_buf[32]{};
    CHECK(api->status(api->ctx, status_buf, sizeof(status_buf)) == VISE_OK);
    CHECK(std::string_view(status_buf) == "offline");

    char err_buf[128]{};
    CHECK(api->apply_declarative(api->ctx, kSampleModShopJson.data(),
                                 static_cast<uint32_t>(kSampleModShopJson.size()),
                                 err_buf, sizeof(err_buf)) == VISE_OK);
    vise_modshop_part_status_v1 part_st{};
    part_st.size = sizeof(part_st);
    CHECK(api->get_part_status(api->ctx, "smoke_hood", &part_st) == VISE_OK);
    CHECK(part_st.price == 4500u);
    CHECK(part_st.owner_tag == 0u);

    vise::core::VehicleDurabilityManager durability;
    CHECK(durability.copy_api(nullptr, sizeof(vise_vehicle_durability_api_v1)) == 0);
    std::array<uint8_t, 8> tiny{};
    CHECK(durability.copy_api(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    vise_vehicle_durability_api_v1 d_api{};
    CHECK(durability.copy_api(&d_api, sizeof(d_api)) == 1);
    CHECK(d_api.size == sizeof(vise_vehicle_durability_api_v1));
    CHECK(d_api.version == VISE_VEHICLE_DURABILITY_API_VERSION);
    CHECK(d_api.ctx == &durability);
    CHECK(d_api.is_available(d_api.ctx) == 0);

    std::array<uint8_t, sizeof(vise_vehicle_durability_api_v1) + 32u> oversized{};
    CHECK(durability.copy_api(oversized.data(), static_cast<uint32_t>(oversized.size())) == 1);
    uint32_t written_size = 0u;
    std::memcpy(&written_size, oversized.data(), sizeof(written_size));
    CHECK(written_size == sizeof(vise_vehicle_durability_api_v1));

    vise::core::TimeCycleManager timecycle;
    CHECK(timecycle.copy_api(nullptr, sizeof(vise_timecycle_api_v1)) == 0);
    CHECK(timecycle.copy_api(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);
    CHECK(timecycle.copy_api(tiny.data(), 0u) == 0);
    vise_timecycle_api_v1 tc_api{};
    CHECK(timecycle.copy_api(&tc_api, sizeof(tc_api)) == 1);
    CHECK(tc_api.size == sizeof(vise_timecycle_api_v1));
    CHECK(tc_api.version == VISE_TIMECYCLE_API_VERSION);
    CHECK(tc_api.ctx == &timecycle);
    CHECK(tc_api.is_available != nullptr);
    CHECK(tc_api.is_available(tc_api.ctx) == 0);
    CHECK(tc_api.clear_owner != nullptr);
    CHECK(tc_api.stats != nullptr);
    std::array<uint8_t, sizeof(vise_timecycle_api_v1) + 32u> tc_over{};
    CHECK(timecycle.copy_api(tc_over.data(), static_cast<uint32_t>(tc_over.size())) == 1);
    uint32_t tc_written = 0u;
    std::memcpy(&tc_written, tc_over.data(), sizeof(tc_written));
    CHECK(tc_written == sizeof(vise_timecycle_api_v1));

    vise::core::WeaponTuningManager weapons;
    CHECK(weapons.copy_api(nullptr, sizeof(vise_weapon_tuning_api_v1)) == 0);
    CHECK(weapons.copy_api(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);
    CHECK(weapons.copy_api(tiny.data(), 0u) == 0);
    vise_weapon_tuning_api_v1 wt_api{};
    CHECK(weapons.copy_api(&wt_api, sizeof(wt_api)) == 1);
    CHECK(wt_api.size == sizeof(vise_weapon_tuning_api_v1));
    CHECK(wt_api.version == VISE_WEAPON_TUNING_API_VERSION);
    CHECK(wt_api.ctx == &weapons);
    CHECK(wt_api.is_available != nullptr);
    CHECK(wt_api.is_available(wt_api.ctx) == 0);
    CHECK(wt_api.list_fields != nullptr);
    CHECK(wt_api.clear_owner != nullptr);
    uint32_t field_count = 0u;
    CHECK(wt_api.list_fields(wt_api.ctx, nullptr, 0u, &field_count) == VISE_OK);
    CHECK(field_count == static_cast<uint32_t>(VISE_WEAPON_FIELD_COUNT));
    std::array<uint8_t, sizeof(vise_weapon_tuning_api_v1) + 32u> wt_over{};
    CHECK(weapons.copy_api(wt_over.data(), static_cast<uint32_t>(wt_over.size())) == 1);
    uint32_t wt_written = 0u;
    std::memcpy(&wt_written, wt_over.data(), sizeof(wt_written));
    CHECK(wt_written == sizeof(vise_weapon_tuning_api_v1));
}

#if defined(_WIN32) && defined(VISE_HAS_CORE_EXPORT_SMOKE_DLL) && VISE_HAS_CORE_EXPORT_SMOKE_DLL

using GetApiFn = int (VISE_CALL*)(void* out_api, uint32_t api_size);

void test_core_dll_exports()
{
    const std::filesystem::path dll_path(core_dll_path);
    HMODULE core = LoadLibraryW(dll_path.c_str());
    CHECK(core != nullptr);
    if (!core)
        return;

    auto* const get_modshop = reinterpret_cast<GetApiFn>(
        GetProcAddress(core, "vise_core_get_modshop_api_v1"));
    auto* const get_durability = reinterpret_cast<GetApiFn>(
        GetProcAddress(core, "vise_core_get_vehicle_durability_api_v1"));
    auto* const get_scripts = reinterpret_cast<GetApiFn>(
        GetProcAddress(core, "vise_core_get_story_script_api_v1"));
    auto* const get_timecycle = reinterpret_cast<GetApiFn>(
        GetProcAddress(core, "vise_core_get_timecycle_api_v1"));
    auto* const get_weapon_tuning = reinterpret_cast<GetApiFn>(
        GetProcAddress(core, "vise_core_get_weapon_tuning_api_v1"));
    CHECK(get_scripts != nullptr);
    vise_story_script_api_v1 scripts{};
    CHECK(get_scripts && !get_scripts(&scripts, sizeof(scripts))); // No live Story VM.
    CHECK(get_modshop != nullptr);
    CHECK(get_durability != nullptr);
    if (!get_modshop || !get_durability) {
        FreeLibrary(core);
        return;
    }

    // 1. ModShop export size-safe copy checks.
    CHECK(get_modshop(nullptr, sizeof(vise_modshop_api_v1)) == 0);
    std::array<uint8_t, 12> tiny{};
    CHECK(get_modshop(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    constexpr uint32_t kMinModShopPrefix =
        static_cast<uint32_t>(offsetof(vise_modshop_api_v1, stats) + sizeof(void*));
    vise_modshop_api_v1 partial_ms{};
    CHECK(get_modshop(&partial_ms, kMinModShopPrefix) == 1);
    CHECK(partial_ms.size == kMinModShopPrefix);
    CHECK(partial_ms.version == VISE_MODSHOP_API_VERSION);
    CHECK(partial_ms.ctx != nullptr);
    CHECK(partial_ms.stats != nullptr);
    CHECK(partial_ms.set_price == nullptr);

    std::array<uint8_t, sizeof(vise_modshop_api_v1) + 64u> big_ms{};
    CHECK(get_modshop(big_ms.data(), static_cast<uint32_t>(big_ms.size())) == 1);
    uint32_t big_ms_size = 0u;
    std::memcpy(&big_ms_size, big_ms.data(), sizeof(big_ms_size));
    CHECK(big_ms_size == sizeof(vise_modshop_api_v1));

    vise_modshop_api_v1 ms{};
    CHECK(get_modshop(&ms, sizeof(ms)) == 1);
    CHECK(ms.size == sizeof(vise_modshop_api_v1));
    CHECK(ms.version == VISE_MODSHOP_API_VERSION);
    CHECK(ms.ctx != nullptr);
    CHECK(ms.is_available != nullptr);
    CHECK(ms.status != nullptr);
    CHECK(ms.list_registered != nullptr);
    CHECK(ms.list_shop_items != nullptr);
    CHECK(ms.get_part_status != nullptr);
    CHECK(ms.apply_declarative != nullptr);
    CHECK(ms.register_part != nullptr);
    CHECK(ms.remove_part != nullptr);
    CHECK(ms.clear_owner != nullptr);
    CHECK(ms.stats != nullptr);
    CHECK(ms.set_price != nullptr);
    CHECK(ms.get_price != nullptr);
    CHECK(ms.has_part != nullptr);

    CHECK(ms.is_available(ms.ctx) == 0);
    char status_buf[32]{};
    CHECK(ms.status(ms.ctx, status_buf, sizeof(status_buf)) == VISE_OK);
    CHECK(std::string_view(status_buf) == "offline");

    // Declarative owner-0 queueing + runtime owner-77 round-trip through exported C-ABI.
    char err_buf[128]{};
    CHECK(ms.apply_declarative(ms.ctx, kSampleModShopJson.data(),
                               static_cast<uint32_t>(kSampleModShopJson.size()),
                               err_buf, sizeof(err_buf)) == VISE_OK);

    vise_modshop_part_status_v1 st{};
    st.size = sizeof(st);
    CHECK(ms.get_part_status(ms.ctx, "smoke_hood", &st) == VISE_OK);
    CHECK(st.is_runtime == 0);
    CHECK(st.owner_tag == 0u);
    CHECK(st.price == 4500u);
    CHECK(st.has_price != 0);

    vise_modshop_part_register_v1 rt_part{};
    rt_part.size = sizeof(rt_part);
    rt_part.item_hash = 0x11223344u;
    rt_part.part_hash = 0x55667788u;
    rt_part.shop_hash = vise::core::kModShopCarShop;
    rt_part.price = 1234u;
    rt_part.has_price = 1;
    rt_part.id = "smoke_runtime_part";
    rt_part.mod_id = "smoke_script";
    rt_part.label = "Runtime Smoke Part";
    CHECK(ms.register_part(ms.ctx, 77u, &rt_part) == VISE_OK);

    std::array<vise_modshop_part_status_v1, 8> listed{};
    for (auto& item : listed)
        item.size = sizeof(item);
    uint32_t listed_count = 0u;
    CHECK(ms.list_registered(ms.ctx, listed.data(), static_cast<uint32_t>(listed.size()),
                             &listed_count) == VISE_OK);
    CHECK(listed_count == 2u);

    // Clearing runtime owner 77 drops only runtime parts; owner 0 declarative stays.
    CHECK(ms.clear_owner(ms.ctx, 77u) == 1u);
    CHECK(ms.list_registered(ms.ctx, listed.data(), static_cast<uint32_t>(listed.size()),
                             &listed_count) == VISE_OK);
    CHECK(listed_count == 1u);

    vise_modshop_stats_v1 ms_stats{};
    ms_stats.size = sizeof(ms_stats);
    CHECK(ms.stats(ms.ctx, &ms_stats) == VISE_OK);
    CHECK(ms_stats.mods_queued == 1u);
    CHECK(ms_stats.parts_registered == 1u);

    // 2. VehicleDurability export size-safe copy & lazy-hook checks.
    CHECK(get_durability(nullptr, sizeof(vise_vehicle_durability_api_v1)) == 0);
    CHECK(get_durability(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    std::array<uint8_t, sizeof(vise_vehicle_durability_api_v1) + 64u> big_vd{};
    CHECK(get_durability(big_vd.data(), static_cast<uint32_t>(big_vd.size())) == 1);
    uint32_t big_vd_size = 0u;
    std::memcpy(&big_vd_size, big_vd.data(), sizeof(big_vd_size));
    CHECK(big_vd_size == sizeof(vise_vehicle_durability_api_v1));

    vise_vehicle_durability_api_v1 vd{};
    CHECK(get_durability(&vd, sizeof(vd)) == 1);
    CHECK(vd.size == sizeof(vise_vehicle_durability_api_v1));
    CHECK(vd.version == VISE_VEHICLE_DURABILITY_API_VERSION);
    CHECK(vd.ctx != nullptr);
    CHECK(vd.is_available != nullptr);
    CHECK(vd.add_crumple_rule != nullptr);
    CHECK(vd.remove_crumple_rule != nullptr);
    CHECK(vd.clear_owner_rules != nullptr);
    CHECK(vd.set_vehicle_dent_scale != nullptr);
    CHECK(vd.set_glass_crash_safe != nullptr);
    CHECK(vd.set_windscreen_eject_safe != nullptr);
    CHECK(vd.stats != nullptr);

    CHECK(vd.is_available(vd.ctx) == 0);

    vise_crumple_rule_v1 rule{};
    rule.size = sizeof(rule);
    rule.min_strength = 7.5f;
    rule.max_strength = 10.0f;
    rule.dent_scale = 0.5f;
    std::memcpy(rule.id, "smoke_rule", sizeof("smoke_rule"));
    CHECK(vd.add_crumple_rule(vd.ctx, 42u, &rule) == VISE_OK);
    CHECK(vd.set_glass_crash_safe(vd.ctx, 42u, 1) == VISE_OK);
    CHECK(vd.set_windscreen_eject_safe(vd.ctx, 42u, 1) == VISE_OK);

    vise_durability_stats_v1 vd_stats{};
    vd_stats.size = sizeof(vd_stats);
    CHECK(vd.stats(vd.ctx, &vd_stats) == VISE_OK);
    CHECK(vd_stats.rules == 1u);
    CHECK(vd_stats.glass_safe_owners == 1u);
    CHECK(vd_stats.windscreen_safe_owners == 1u);
    CHECK(vd_stats.hooks_mask == 0u);

    CHECK(vd.clear_owner_rules(vd.ctx, 42u) == 1u);
    CHECK(vd.set_glass_crash_safe(vd.ctx, 42u, 0) == VISE_OK);
    CHECK(vd.set_windscreen_eject_safe(vd.ctx, 42u, 0) == VISE_OK);
    CHECK(vd.stats(vd.ctx, &vd_stats) == VISE_OK);
    CHECK(vd_stats.rules == 0u);
    CHECK(vd_stats.glass_safe_owners == 0u);
    CHECK(vd_stats.windscreen_safe_owners == 0u);

    // 3. TimeCycle export: zero-size rejection, prefix clamp, valid copy.
    CHECK(get_timecycle != nullptr);
    CHECK(get_weapon_tuning != nullptr);
    if (!get_timecycle || !get_weapon_tuning) {
        FreeLibrary(core);
        return;
    }
    CHECK(get_timecycle(nullptr, sizeof(vise_timecycle_api_v1)) == 0);
    CHECK(get_timecycle(tiny.data(), 0u) == 0);
    CHECK(get_timecycle(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    std::array<uint8_t, sizeof(vise_timecycle_api_v1) + 64u> big_tc{};
    CHECK(get_timecycle(big_tc.data(), static_cast<uint32_t>(big_tc.size())) == 1);
    uint32_t big_tc_size = 0u;
    std::memcpy(&big_tc_size, big_tc.data(), sizeof(big_tc_size));
    CHECK(big_tc_size == sizeof(vise_timecycle_api_v1));

    constexpr uint32_t kMinTimecyclePrefix =
        static_cast<uint32_t>(offsetof(vise_timecycle_api_v1, is_available));
    vise_timecycle_api_v1 partial_tc{};
    CHECK(get_timecycle(&partial_tc, kMinTimecyclePrefix) == 1);
    CHECK(partial_tc.size == kMinTimecyclePrefix);
    CHECK(partial_tc.version == VISE_TIMECYCLE_API_VERSION);
    CHECK(partial_tc.ctx != nullptr);
    CHECK(partial_tc.is_available == nullptr);

    vise_timecycle_api_v1 tc{};
    CHECK(get_timecycle(&tc, sizeof(tc)) == 1);
    CHECK(tc.size == sizeof(vise_timecycle_api_v1));
    CHECK(tc.version == VISE_TIMECYCLE_API_VERSION);
    CHECK(tc.ctx != nullptr);
    CHECK(tc.is_available != nullptr);
    CHECK(tc.status != nullptr);
    CHECK(tc.get_var != nullptr);
    CHECK(tc.set_var_override != nullptr);
    CHECK(tc.remove_var_override != nullptr);
    CHECK(tc.push_modifier != nullptr);
    CHECK(tc.remove_modifier != nullptr);
    CHECK(tc.clear_owner != nullptr);
    CHECK(tc.stats != nullptr);
    CHECK(tc.is_available(tc.ctx) == 0);
    char tc_status[32]{};
    CHECK(tc.status(tc.ctx, tc_status, sizeof(tc_status)) == VISE_OK);

    // 4. Weapon tuning export: zero-size rejection, clamp, offline field list.
    CHECK(get_weapon_tuning(nullptr, sizeof(vise_weapon_tuning_api_v1)) == 0);
    CHECK(get_weapon_tuning(tiny.data(), 0u) == 0);
    CHECK(get_weapon_tuning(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    std::array<uint8_t, sizeof(vise_weapon_tuning_api_v1) + 64u> big_wt{};
    CHECK(get_weapon_tuning(big_wt.data(), static_cast<uint32_t>(big_wt.size())) == 1);
    uint32_t big_wt_size = 0u;
    std::memcpy(&big_wt_size, big_wt.data(), sizeof(big_wt_size));
    CHECK(big_wt_size == sizeof(vise_weapon_tuning_api_v1));

    constexpr uint32_t kMinWeaponPrefix =
        static_cast<uint32_t>(offsetof(vise_weapon_tuning_api_v1, is_available));
    vise_weapon_tuning_api_v1 partial_wt{};
    CHECK(get_weapon_tuning(&partial_wt, kMinWeaponPrefix) == 1);
    CHECK(partial_wt.size == kMinWeaponPrefix);
    CHECK(partial_wt.version == VISE_WEAPON_TUNING_API_VERSION);
    CHECK(partial_wt.ctx != nullptr);
    CHECK(partial_wt.is_available == nullptr);

    vise_weapon_tuning_api_v1 wt{};
    CHECK(get_weapon_tuning(&wt, sizeof(wt)) == 1);
    CHECK(wt.size == sizeof(vise_weapon_tuning_api_v1));
    CHECK(wt.version == VISE_WEAPON_TUNING_API_VERSION);
    CHECK(wt.ctx != nullptr);
    CHECK(wt.is_available != nullptr);
    CHECK(wt.list_fields != nullptr);
    CHECK(wt.find_field != nullptr);
    CHECK(wt.list_weapons != nullptr);
    CHECK(wt.get_field != nullptr);
    CHECK(wt.get_original_field != nullptr);
    CHECK(wt.set_field != nullptr);
    CHECK(wt.reset_field != nullptr);
    CHECK(wt.clear_owner != nullptr);
    CHECK(wt.stats != nullptr);
    CHECK(wt.is_available(wt.ctx) == 0);
    uint32_t exported_fields = 0u;
    CHECK(wt.list_fields(wt.ctx, nullptr, 0u, &exported_fields) == VISE_OK);
    CHECK(exported_fields == static_cast<uint32_t>(VISE_WEAPON_FIELD_COUNT));

    FreeLibrary(core);
}

#endif

} // namespace

int main()
{
    test_portable_pull_contracts();
#if defined(_WIN32) && defined(VISE_HAS_CORE_EXPORT_SMOKE_DLL) && VISE_HAS_CORE_EXPORT_SMOKE_DLL
    test_core_dll_exports();
#endif
    if (g_failures != 0) {
        std::fprintf(stderr, "core_modshop_durability_export_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    return 0;
}
