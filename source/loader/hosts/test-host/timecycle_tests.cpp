#include <vise/timecycle.hpp>

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <limits>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

namespace {

using namespace vise::core;

int g_failures = 0;

void fail_check(const char* fn, int line, const char* expr)
{
    std::fprintf(stderr, "FAIL (%s:%d): %s\n", fn, line, expr);
    ++g_failures;
}

#define CHECK(expr)                                      \
    do {                                                 \
        if (!(expr)) {                                   \
            fail_check(__func__, __LINE__, #expr);       \
            return false;                                \
        }                                                \
    } while (false)

bool approx(float a, float b, float eps = 1e-4f) noexcept
{
    return std::fabs(a - b) <= eps;
}

template <typename T>
void write_pod(uint8_t* dst, std::size_t off, const T& value) noexcept
{
    std::memcpy(dst + off, &value, sizeof(T));
}

template <typename T>
T read_pod(const uint8_t* src, std::size_t off) noexcept
{
    T value{};
    std::memcpy(&value, src + off, sizeof(T));
    return value;
}

// ---------------------------------------------------------------------------
// Synthetic GTA VI 1.0.2.1 g_timeCycle + tcModifier + tcVarInfo host fixture
// ---------------------------------------------------------------------------

struct PushedRecord {
    uintptr_t mod_ptr = 0u;
    float     strength = 0.0f;
    int32_t   priority = 0;
};

struct SyntheticTimeCycleHost {
    alignas(16) std::array<uint8_t, 0x5600u> singleton{};
    std::array<std::array<uint8_t, kTcModSize>, 6> modifiers{};
    std::array<uintptr_t, 6> mod_ptrs{};
    std::array<TcModifierMapEntryRaw, 6> mod_map{};
    std::array<TcActiveModifierRaw, 16> active_main{};
    std::array<TcActiveModifierRaw, 16> active_extra{};
    std::array<TcVarInfoRaw, kTimeCycleVarCount> var_infos{};
    std::vector<TcVarNameEntryRaw> var_names{};
    uintptr_t var_names_ptr = 0u;
    uint16_t  var_names_count = 0u;
    uintptr_t var_info_ptr = 0u;
    float     frame_time = 1.0f / 60.0f;

    std::vector<PushedRecord> pushed_this_frame;
    int original_apply_calls = 0;

    void init()
    {
        singleton.fill(0u);
        for (auto& m : modifiers)
            m.fill(0u);
        pushed_this_frame.clear();
        original_apply_calls = 0;

        // Build 4 synthetic tcModifier objects at verified 0x60 layout:
        // [0] uw_tc_mod (0x15493AEB), priority 500, normal pass
        // [1] engine_base (0x18DB9076), priority 1000, normal pass
        // [2] extra_fx (0x808AA4C7), priority 2000, extra pass (flag 0x80)
        // [3] disabled_mod (0x4D8B4F4A), priority 300, disabled (flag 0x40)
        struct ModSpec {
            uint32_t hash;
            uint32_t vars;
            uint16_t children;
            uint32_t flags;
            int32_t  prio;
            int32_t  curve;
            float    scale;
        };
        const std::array<ModSpec, 4> specs = {{
            {timecycle_joaat("uw_tc_mod"), 14u, 0u, 0x00u, 500, -1, 1.0f},
            {0x18DB9076u, 32u, 2u, 0x04u, 1000, 3, 0.85f},
            {0x808AA4C7u, 8u, 1u, kTcModFlagExtraPass, 2000, -1, 1.0f},
            {0x4D8B4F4Au, 4u, 0u, kTcModFlagDisabled, 300, -1, 1.0f},
        }};

        for (std::size_t i = 0u; i < specs.size(); ++i) {
            auto* m = modifiers[i].data();
            write_pod<uint32_t>(m, kTcModOffVarModCap, specs[i].vars);
            write_pod<uint32_t>(m, kTcModOffVarModCount, specs[i].vars);
            write_pod<uint16_t>(m, kTcModOffChildCount, specs[i].children);
            write_pod<uint32_t>(m, kTcModOffNameHash, specs[i].hash);
            write_pod<uint32_t>(m, kTcModOffFlags, specs[i].flags);
            write_pod<int32_t>(m, kTcModOffPriority, specs[i].prio);
            write_pod<int32_t>(m, kTcModOffCurveIndex, specs[i].curve);
            write_pod<float>(m, kTcModOffStrengthScale, specs[i].scale);
            mod_ptrs[i] = reinterpret_cast<uintptr_t>(m);
            mod_map[i] = {specs[i].hash, 0u, mod_ptrs[i]};
        }

        // Sort binary map by ascending hash (matching RAGE atBinaryMap).
        std::sort(mod_map.begin(), mod_map.begin() + 4,
                  [](const TcModifierMapEntryRaw& a, const TcModifierMapEntryRaw& b) {
                      return a.hash < b.hash;
                  });

        // Add one alias: alias_uw (0xCAFEBABEu) -> uw_tc_mod (0x15493AEBu).
        TcAliasEntryRaw alias{0xCAFEBABEu, timecycle_joaat("uw_tc_mod")};
        write_pod<TcAliasEntryRaw>(singleton.data(), kTcOffAliasEntries, alias);
        write_pod<int32_t>(singleton.data(), kTcOffAliasCount, 1);

        // Wire pointer table (+0x70 / +0x78) and sorted binary map (+0x80 / +0x88 / +0x90).
        write_pod<uintptr_t>(singleton.data(), kTcOffModifiersPtr,
                             reinterpret_cast<uintptr_t>(mod_ptrs.data()));
        write_pod<uint16_t>(singleton.data(), kTcOffModifiersCount, 4u);
        write_pod<uint16_t>(singleton.data(), kTcOffModifiersCap, 6u);
        write_pod<uint8_t>(singleton.data(), kTcOffModifierMapSorted, 1u);
        write_pod<uintptr_t>(singleton.data(), kTcOffModifierMapPtr,
                             reinterpret_cast<uintptr_t>(mod_map.data()));
        write_pod<uint16_t>(singleton.data(), kTcOffModifierMapCount, 4u);
        write_pod<uint16_t>(singleton.data(), kTcOffModifierMapCap, 6u);

        // Active frame modifier queues (+0x16A0 main, +0x16B0 extra).
        write_pod<uintptr_t>(singleton.data(), kTcOffActiveMainPtr,
                             reinterpret_cast<uintptr_t>(active_main.data()));
        write_pod<uint16_t>(singleton.data(), kTcOffActiveMainCount, 0u);
        write_pod<uint16_t>(singleton.data(), kTcOffActiveMainCap, 16u);
        write_pod<uintptr_t>(singleton.data(), kTcOffActiveExtraPtr,
                             reinterpret_cast<uintptr_t>(active_extra.data()));
        write_pod<uint16_t>(singleton.data(), kTcOffActiveExtraCount, 0u);
        write_pod<uint16_t>(singleton.data(), kTcOffActiveExtraCap, 16u);

        // Script & transition modifier globals (+0x5244..+0x5258, +0x554C, +0x5560).
        write_pod<int32_t>(singleton.data(), kTcOffScriptModIndex, 1);
        write_pod<float>(singleton.data(), kTcOffScriptModStrength, 0.75f);
        write_pod<int32_t>(singleton.data(), kTcOffTransitionModIndex, 0);
        write_pod<float>(singleton.data(), kTcOffTransitionStrength, 0.25f);
        write_pod<float>(singleton.data(), kTcOffTransitionRate, 0.5f);
        write_pod<uint8_t>(singleton.data(), kTcOffTransitioningOut, 1u);
        write_pod<float>(singleton.data(), kTcOffInteriorBlend, 0.3f);
        write_pod<float>(singleton.data(), kTcOffGlobalModifierScale, 1.0f);

        // Populate verified TcVarInfo[1407] and sorted g_tcVarNameMap from known vars.
        for (uint32_t i = 0u; i < kTimeCycleVarCount; ++i) {
            var_infos[i] = {i, 0xA0000000u + i, 0.0f, 0.0f, 1u, 2u};
            set_frame_var(i, 0.0f);
        }
        var_names.clear();
        for (const auto& kv : known_timecycle_vars()) {
            var_infos[kv.index] = {kv.index, kv.hash, kv.default_value, 0.0f, 1u, kv.blend_type};
            set_frame_var(kv.index, kv.default_value);
            var_names.push_back({kv.hash, kv.index});
        }
        std::sort(var_names.begin(), var_names.end(),
                  [](const TcVarNameEntryRaw& a, const TcVarNameEntryRaw& b) {
                      return a.hash < b.hash;
                  });
        var_names_ptr = reinterpret_cast<uintptr_t>(var_names.data());
        var_names_count = static_cast<uint16_t>(var_names.size());
        var_info_ptr = reinterpret_cast<uintptr_t>(var_infos.data());
    }

    void set_frame_var(uint32_t index, float value) noexcept
    {
        write_pod<float>(singleton.data(), kTcOffFrameVars + static_cast<std::size_t>(index) * 4u,
                         value);
    }

    [[nodiscard]] float get_frame_var(uint32_t index) const noexcept
    {
        return read_pod<float>(singleton.data(),
                               kTcOffFrameVars + static_cast<std::size_t>(index) * 4u);
    }

    void queue_game_modifier(std::size_t mod_idx, float strength, int32_t prio, bool extra_pass)
    {
        if (!extra_pass) {
            const uint16_t c = read_pod<uint16_t>(singleton.data(), kTcOffActiveMainCount);
            active_main[c] = {mod_ptrs[mod_idx], strength, prio, -1, -1};
            write_pod<uint16_t>(singleton.data(), kTcOffActiveMainCount, static_cast<uint16_t>(c + 1u));
        } else {
            const uint16_t c = read_pod<uint16_t>(singleton.data(), kTcOffActiveExtraCount);
            active_extra[c] = {mod_ptrs[mod_idx], strength, prio, -1, -1};
            write_pod<uint16_t>(singleton.data(), kTcOffActiveExtraCount, static_cast<uint16_t>(c + 1u));
        }
    }

    TimeCycleMemoryBinding make_binding()
    {
        TimeCycleMemoryBinding b{};
        b.singleton_addr = reinterpret_cast<uintptr_t>(singleton.data());
        b.frame_vars_addr = reinterpret_cast<uintptr_t>(singleton.data() + kTcOffFrameVars);
        b.frame_var_capacity = kTimeCycleVarCount;
        b.var_name_map_ptr_addr = reinterpret_cast<uintptr_t>(&var_names_ptr);
        b.var_name_map_cnt_addr = reinterpret_cast<uintptr_t>(&var_names_count);
        b.var_info_ptr_addr = reinterpret_cast<uintptr_t>(&var_info_ptr);
        b.var_info_static_addr = reinterpret_cast<uintptr_t>(var_infos.data());
        b.frame_time_addr = reinterpret_cast<uintptr_t>(&frame_time);
        b.var_info_count = kTimeCycleVarCount;
        b.push_active_modifier = &SyntheticTimeCycleHost::on_push;
        b.callback_user = this;
        return b;
    }

    static void on_push(uintptr_t mod_ptr, float strength, int32_t priority, void* user)
    {
        auto* self = static_cast<SyntheticTimeCycleHost*>(user);
        self->pushed_this_frame.push_back({mod_ptr, strength, priority});
    }

    static void on_original_apply(void* user)
    {
        auto* self = static_cast<SyntheticTimeCycleHost*>(user);
        ++self->original_apply_calls;
        // Mirror real 0x00494CA0: clear both active modifier queue counts after applying.
        write_pod<uint16_t>(self->singleton.data(), kTcOffActiveMainCount, 0u);
        write_pod<uint16_t>(self->singleton.data(), kTcOffActiveExtraCount, 0u);
    }
};

// ---------------------------------------------------------------------------
// Test cases
// ---------------------------------------------------------------------------

bool test_synthetic_introspection_and_alias_lookup()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(!mgr.is_available());
    CHECK(std::string_view(mgr.status_string()) == "offline");

    std::string err;
    CHECK(mgr.attach_synthetic(host.make_binding(), nullptr, &err));
    CHECK(mgr.is_available());
    CHECK(std::string_view(mgr.status_string()) == "ready");

    // 1. Script & transition state introspection.
    vise_timecycle_script_state_v1 ss{};
    ss.size = sizeof(ss);
    CHECK(mgr.get_script_state(ss) == VISE_OK);
    CHECK(ss.script_modifier_index == 1);
    CHECK(ss.script_modifier_hash == 0x18DB9076u);
    CHECK(approx(ss.script_modifier_strength, 0.75f));
    CHECK(ss.transition_modifier_index == 0);
    CHECK(ss.transition_modifier_hash == timecycle_joaat("uw_tc_mod"));
    CHECK(approx(ss.transition_strength, 0.25f));
    CHECK(approx(ss.transition_rate, 0.5f));
    CHECK(ss.transitioning_out == 1u);
    CHECK(approx(ss.interior_blend, 0.3f));
    CHECK(approx(ss.global_modifier_scale, 1.0f));

    // 2. Modifier lookup by name, hash, hex string, and alias remap table.
    vise_timecycle_modifier_info_v1 mi{};
    mi.size = sizeof(mi);
    CHECK(mgr.find_modifier(0u, "uw_tc_mod", mi) == VISE_OK);
    CHECK(mi.index == 0);
    CHECK(mi.name_hash == timecycle_joaat("uw_tc_mod"));
    CHECK(mi.var_count == 14u);
    CHECK(mi.priority == 500);
    CHECK(mi.curve_index == -1);
    CHECK(approx(mi.strength_scale, 1.0f));

    // Alias remap: 0xCAFEBABEu -> uw_tc_mod!
    mi = {};
    mi.size = sizeof(mi);
    CHECK(mgr.find_modifier(0xCAFEBABEu, nullptr, mi) == VISE_OK);
    CHECK(mi.index == 0);
    CHECK(mi.name_hash == timecycle_joaat("uw_tc_mod"));

    // Hex string lookup.
    mi = {};
    mi.size = sizeof(mi);
    CHECK(mgr.find_modifier(0u, "0x18DB9076", mi) == VISE_OK);
    CHECK(mi.index == 1);
    CHECK(mi.var_count == 32u);
    CHECK(mi.child_count == 2u);
    CHECK(mi.curve_index == 3);
    CHECK(approx(mi.strength_scale, 0.85f));

    // Unsorted map scan fallback.
    write_pod<uint8_t>(host.singleton.data(), kTcOffModifierMapSorted, 0u);
    mi = {};
    mi.size = sizeof(mi);
    CHECK(mgr.find_modifier(0x808AA4C7u, nullptr, mi) == VISE_OK);
    CHECK(mi.index == 2);
    CHECK((mi.flags & kTcModFlagExtraPass) != 0u);
    write_pod<uint8_t>(host.singleton.data(), kTcOffModifierMapSorted, 1u);

    // Unknown modifier returns VISE_ERR_NOT_FOUND.
    mi = {};
    mi.size = sizeof(mi);
    CHECK(mgr.find_modifier(0xDEADBEEFu, nullptr, mi) == VISE_ERR_NOT_FOUND);

    // 3. Enumerate all loaded modifiers.
    uint32_t total = 0u;
    CHECK(mgr.list_modifiers(nullptr, 0u, total) == VISE_OK);
    CHECK(total == 4u);

    std::array<vise_timecycle_modifier_info_v1, 8> listed{};
    for (auto& e : listed)
        e.size = sizeof(e);
    uint32_t count = 0u;
    CHECK(mgr.list_modifiers(listed.data(), static_cast<uint32_t>(listed.size()), count) == VISE_OK);
    CHECK(count == 4u);
    CHECK(listed[0].index == 0 && listed[1].index == 1 && listed[2].index == 2 && listed[3].index == 3);

    // 4. Variable lookup by friendly alias, exact RAGE name, and JOAAT32 hash.
    host.set_frame_var(486u, 0.015f); // local_atmosphere_fog_density
    host.set_frame_var(648u, 3.25f);  // postfx_intensity_bloom
    host.set_frame_var(741u, 0.8f);   // postfx_vignette_intensity

    vise_timecycle_var_info_v1 vi{};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0u, "fog_density", vi) == VISE_OK);
    CHECK(vi.index == 486u);
    CHECK(vi.name_hash == 0x1FB58908u);
    CHECK(vi.blend_type == 2u);
    CHECK(approx(vi.game_value, 0.015f));
    CHECK(approx(vi.effective_value, 0.015f));
    CHECK(vi.overridden == 0u);

    vi = {};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0u, "postfx_intensity_bloom", vi) == VISE_OK);
    CHECK(vi.index == 648u);
    CHECK(approx(vi.default_value, 2.88f));
    CHECK(approx(vi.effective_value, 3.25f));

    vi = {};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0xC51C8494u, nullptr, vi) == VISE_OK);
    CHECK(vi.index == 741u);
    CHECK(approx(vi.effective_value, 0.8f));

    vi = {};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0x12345678u, nullptr, vi) == VISE_ERR_NOT_FOUND);

    return true;
}

bool test_active_stack_capture_and_modifier_push_transitions()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.attach_synthetic(host.make_binding()));

    // Queue native game modifiers: one main pass, one extra pass.
    host.queue_game_modifier(1u, 0.9f, 1000, false);
    host.queue_game_modifier(2u, 0.4f, 2000, true);

    // Owner 10 pushes uw_tc_mod with 1.0s fade-in to strength 0.8.
    vise_timecycle_modifier_push_v1 req{};
    req.size = sizeof(req);
    req.modifier_name = "uw_tc_mod";
    req.strength = 0.8f;
    req.fade_seconds = 1.0f;
    req.priority = -1;
    req.layer_order = 10;
    std::memcpy(req.id, "underwater_fx", sizeof("underwater_fx"));
    CHECK(mgr.push_modifier(10u, req) == VISE_OK);

    // Owner 20 pushes disabled modifier (0x4D8B4F4A): must be skipped safely.
    vise_timecycle_modifier_push_v1 dis{};
    dis.size = sizeof(dis);
    dis.modifier_hash = 0x4D8B4F4Au;
    dis.strength = 1.0f;
    dis.fade_seconds = 0.0f;
    dis.priority = -1;
    std::memcpy(dis.id, "disabled_test", sizeof("disabled_test"));
    CHECK(mgr.push_modifier(20u, dis) == VISE_OK);

    // Frame 1 (dt = 0.25s): fade-in reaches 0.20 strength.
    host.pushed_this_frame.clear();
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
    CHECK(host.original_apply_calls == 1);
    CHECK(host.pushed_this_frame.size() == 1u);
    CHECK(host.pushed_this_frame[0].mod_ptr == host.mod_ptrs[0]);
    CHECK(approx(host.pushed_this_frame[0].strength, 0.2f));
    CHECK(host.pushed_this_frame[0].priority == -1);

    // Inspect captured active frame stack: 2 native game entries + 1 VISE entry!
    std::array<vise_timecycle_active_entry_v1, 8> active{};
    for (auto& a : active)
        a.size = sizeof(a);
    uint32_t active_cnt = 0u;
    CHECK(mgr.list_active_modifiers(active.data(), static_cast<uint32_t>(active.size()),
                                    active_cnt) == VISE_OK);
    CHECK(active_cnt == 3u);
    CHECK(active[0].is_vise_layer == 0u && active[0].pass == 1u && active[0].name_hash == 0x18DB9076u);
    CHECK(active[1].is_vise_layer == 0u && active[1].pass == 0u && active[1].name_hash == 0x808AA4C7u);
    CHECK(active[2].is_vise_layer == 1u && active[2].pass == 1u &&
          active[2].name_hash == timecycle_joaat("uw_tc_mod") &&
          active[2].priority == 500 && approx(active[2].strength, 0.2f));

    // Frames 2..4 (0.25s each): strength ramps 0.4 -> 0.6 -> 0.8 and clamps at 0.8.
    for (float expected : {0.4f, 0.6f, 0.8f, 0.8f}) {
        host.pushed_this_frame.clear();
        mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
        CHECK(host.pushed_this_frame.size() == 1u);
        CHECK(approx(host.pushed_this_frame[0].strength, expected));
    }

    // Smooth fade-out over 0.5s (2 frames at 0.25s: 0.4 -> 0.0 pruned).
    CHECK(mgr.remove_modifier(10u, "underwater_fx", 0.5f) == VISE_OK);
    host.pushed_this_frame.clear();
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
    CHECK(host.pushed_this_frame.size() == 1u);
    CHECK(approx(host.pushed_this_frame[0].strength, 0.4f));

    host.pushed_this_frame.clear();
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
    CHECK(host.pushed_this_frame.empty());

    // After pruning, remove_modifier reports VISE_ERR_NOT_FOUND.
    CHECK(mgr.remove_modifier(10u, "underwater_fx", 0.0f) == VISE_ERR_NOT_FOUND);
    return true;
}

bool test_multi_owner_var_blending_and_rollback()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.attach_synthetic(host.make_binding()));

    // Verify all pure blend modes first.
    CHECK(approx(apply_timecycle_var_blend(10.0f, 20.0f, 0.5f, VISE_TC_BLEND_REPLACE), 15.0f));
    CHECK(approx(apply_timecycle_var_blend(10.0f, 4.0f, 0.5f, VISE_TC_BLEND_ADD), 12.0f));
    CHECK(approx(apply_timecycle_var_blend(10.0f, 2.0f, 0.5f, VISE_TC_BLEND_MULTIPLY), 15.0f));
    CHECK(approx(apply_timecycle_var_blend(10.0f, 4.0f, 0.5f, VISE_TC_BLEND_MIN), 7.0f));
    CHECK(approx(apply_timecycle_var_blend(10.0f, 20.0f, 0.5f, VISE_TC_BLEND_MAX), 15.0f));
    CHECK(approx(apply_timecycle_var_blend(10.0f, std::numeric_limits<float>::quiet_NaN(),
                                           1.0f, VISE_TC_BLEND_REPLACE), 10.0f));

    // Owner 101 (priority 10): global weather overhaul sets fog_density = 0.04 (replace, alpha=1).
    vise_timecycle_var_override_v1 ov1{};
    ov1.size = sizeof(ov1);
    ov1.var_name = "fog_density";
    ov1.value = 0.04f;
    ov1.alpha = 1.0f;
    ov1.blend_mode = VISE_TC_BLEND_REPLACE;
    ov1.priority = 10;
    std::memcpy(ov1.id, "weather_overhaul", sizeof("weather_overhaul"));
    CHECK(mgr.set_var_override(101u, ov1) == VISE_OK);

    // Owner 202 (priority 50): mission horror fog sets fog_density = 0.25 (replace, alpha=0.8).
    vise_timecycle_var_override_v1 ov2{};
    ov2.size = sizeof(ov2);
    ov2.var_name = "local_atmosphere_fog_density";
    ov2.value = 0.25f;
    ov2.alpha = 0.8f;
    ov2.blend_mode = VISE_TC_BLEND_REPLACE;
    ov2.priority = 50;
    std::memcpy(ov2.id, "horror_zone", sizeof("horror_zone"));
    CHECK(mgr.set_var_override(202u, ov2) == VISE_OK);

    // Owner 303 (priority 100): photo mode scales fog_density by 0.5 (multiply, alpha=1.0).
    vise_timecycle_var_override_v1 ov3{};
    ov3.size = sizeof(ov3);
    ov3.var_hash = 0x1FB58908u;
    ov3.value = 0.5f;
    ov3.alpha = 1.0f;
    ov3.blend_mode = VISE_TC_BLEND_MULTIPLY;
    ov3.priority = 100;
    std::memcpy(ov3.id, "photo_mode", sizeof("photo_mode"));
    CHECK(mgr.set_var_override(303u, ov3) == VISE_OK);

    // Frame 1: game writes stock fog = 0.01 before apply.
    // Expected: 0.01 -> replace(0.04, 1.0)=0.04 -> replace(0.25, 0.8)=0.208 -> mul(0.5, 1.0)=0.104.
    host.set_frame_var(486u, 0.01f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(approx(host.get_frame_var(486u), 0.104f));

    // Introspection reports BOTH stock game_value (0.01) and effective_value (0.104).
    vise_timecycle_var_info_v1 vi{};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0u, "fog_density", vi) == VISE_OK);
    CHECK(vi.overridden == 1u);
    CHECK(approx(vi.game_value, 0.01f));
    CHECK(approx(vi.effective_value, 0.104f));

    // Rollback Owner 202 (script reload/unload): Owner 101 & Owner 303 remain untouched!
    // Expected: 0.01 -> replace(0.04, 1.0)=0.04 -> mul(0.5, 1.0)=0.02.
    CHECK(mgr.clear_owner(202u) == 1u);
    host.set_frame_var(486u, 0.01f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(approx(host.get_frame_var(486u), 0.02f));

    // Rollback remaining owners -> stock value survives completely untouched!
    CHECK(mgr.clear_owner(101u) == 1u);
    CHECK(mgr.clear_owner(303u) == 1u);
    host.set_frame_var(486u, 0.012f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(approx(host.get_frame_var(486u), 0.012f));

    vi = {};
    vi.size = sizeof(vi);
    CHECK(mgr.get_var(0u, "fog_density", vi) == VISE_OK);
    CHECK(vi.overridden == 0u);
    CHECK(approx(vi.game_value, 0.012f));
    CHECK(approx(vi.effective_value, 0.012f));

    return true;
}

bool test_json_preset_parser_and_malformed_rejection()
{
    constexpr std::string_view kValidObjectPreset = R"json({
      "schema": "vise.timecycle.v1",
      "id": "vice_neon_night",
      "name": "Vice Neon Night",
      "priority": 40,
      "fade_in": 0.5,
      "fade_out": 0.25,
      "enabled": true,
      "modifiers": [
        { "name": "uw_tc_mod", "strength": 0.35 },
        { "hash": "0x18DB9076", "strength": 0.6, "priority": 1000, "layer_order": 5 }
      ],
      "vars": {
        "fog_density": 0.03,
        "exposure_tweak": { "value": -0.4, "blend": "add", "alpha": 0.75 },
        "bloom": { "value": 1.5, "blend": "multiply", "alpha": 1.0, "priority": 90 },
        "0xC51C8494": { "value": 0.2, "blend": "min", "alpha": 1.0 }
      }
    })json";

    TimeCyclePreset preset{};
    std::string err;
    CHECK(parse_timecycle_preset_json(kValidObjectPreset, preset, err));
    CHECK(preset.id == "vice_neon_night");
    CHECK(preset.name == "Vice Neon Night");
    CHECK(preset.priority == 40);
    CHECK(approx(preset.fade_in, 0.5f));
    CHECK(approx(preset.fade_out, 0.25f));
    CHECK(preset.enabled);
    CHECK(preset.modifiers.size() == 2u);
    CHECK(preset.modifiers[0].hash == timecycle_joaat("uw_tc_mod"));
    CHECK(preset.modifiers[1].hash == 0x18DB9076u);
    CHECK(preset.modifiers[1].priority == 1000);
    CHECK(preset.vars.size() == 4u);
    CHECK(preset.vars[0].hash == 0x1FB58908u && approx(preset.vars[0].value, 0.03f));
    CHECK(preset.vars[1].blend_mode == VISE_TC_BLEND_ADD && approx(preset.vars[1].alpha, 0.75f));
    CHECK(preset.vars[2].blend_mode == VISE_TC_BLEND_MULTIPLY && preset.vars[2].has_priority &&
          preset.vars[2].priority == 90);
    CHECK(preset.vars[3].hash == 0xC51C8494u && preset.vars[3].blend_mode == VISE_TC_BLEND_MIN);

    // Array form of "vars" also supported.
    constexpr std::string_view kValidArrayPreset = R"json({
      "schema": "vise.timecycle.v1",
      "id": "array_form",
      "vars": [
        { "name": "sun_intensity", "value": 1.35, "blend": "replace", "alpha": 1.0 },
        { "hash": "0x8DA65FA3", "value": 2.0, "blend": "max" }
      ]
    })json";
    CHECK(parse_timecycle_preset_json(kValidArrayPreset, preset, err));
    CHECK(preset.vars.size() == 2u);
    CHECK(preset.vars[0].hash == 0x83C772E2u);
    CHECK(preset.vars[1].hash == 0x8DA65FA3u && preset.vars[1].blend_mode == VISE_TC_BLEND_MAX);

    // Malformed / adversarial inputs must all be rejected cleanly.
    const std::string with_bom = std::string("\xEF\xBB\xBF") + std::string(kValidArrayPreset);
    CHECK(!parse_timecycle_preset_json(with_bom, preset, err));

    const std::string bad_utf8 = "{\"schema\":\"vise.timecycle.v1\",\"id\":\"x\",\"name\":\"\xC0\xAF\",\"vars\":{\"bloom\":1}}";
    CHECK(!parse_timecycle_preset_json(bad_utf8, preset, err));

    const std::array<std::string_view, 14> bad_cases = {{
        R"json({"schema":"vise.timecycle.v2","id":"a","vars":{"bloom":1}})json",
        R"json({"schema":"vise.timecycle.v1","id":"bad id!","vars":{"bloom":1}})json",
        R"json({"schema":"vise.timecycle.v1","id":"empty"})json",
        R"json({"schema":"vise.timecycle.v1","id":"dup","vars":{"bloom":1,"bloom":2}})json",
        R"json({"schema":"vise.timecycle.v1","id":"dup_alias","vars":{"exposure":1,"postfx_exposure":2}})json",
        R"json({"schema":"vise.timecycle.v1","id":"proto","__proto__":{},"vars":{"bloom":1}})json",
        R"json({"schema":"vise.timecycle.v1","id":"bad_alpha","vars":{"bloom":{"value":1,"alpha":1.5}}})json",
        R"json({"schema":"vise.timecycle.v1","id":"bad_blend","vars":{"bloom":{"value":1,"blend":"xor"}}})json",
        R"json({"schema":"vise.timecycle.v1","id":"bad_str","modifiers":[{"name":"uw_tc_mod","strength":99.0}]})json",
        R"json({"schema":"vise.timecycle.v1","id":"neg_str","modifiers":[{"name":"uw_tc_mod","strength":-0.1}]})json",
        R"json({"schema":"vise.timecycle.v1","id":"mismatch","modifiers":[{"name":"uw_tc_mod","hash":"0x18DB9076"}]})json",
        R"json({"schema":"vise.timecycle.v1","id":"neg_fade","fade_in":-1.0,"vars":{"bloom":1}})json",
        R"json({"schema":"vise.timecycle.v1","id":"trailing","vars":{"bloom":1}} trailing)json",
        R"json({"schema":"vise.timecycle.v1","id":"deep","x":[[[[[[[[[1]]]]]]]]],"vars":{"bloom":1}})json",
    }};
    for (const auto bad : bad_cases) {
        CHECK(!parse_timecycle_preset_json(bad, preset, err));
        CHECK(!err.empty());
    }

    // Relative path validation.
    CHECK(validate_timecycle_relative_path("timecycle/neon.timecycle.json"));
    CHECK(!validate_timecycle_relative_path("../escape.timecycle.json"));
    CHECK(!validate_timecycle_relative_path("/abs/neon.timecycle.json"));
    CHECK(!validate_timecycle_relative_path("C:/neon.timecycle.json"));
    CHECK(!validate_timecycle_relative_path("timecycle/neon.json"));
    CHECK(!validate_timecycle_relative_path("timecycle\\win.timecycle.json"));
    return true;
}

bool test_declarative_directory_and_package_scan()
{
    namespace fs = std::filesystem;
    const fs::path tmp = fs::temp_directory_path() / "vise_timecycle_scan_test";
    std::error_code ec;
    fs::remove_all(tmp, ec);

    const fs::path loose_dir = tmp / "mods" / "timecycle";
    const fs::path pkg_ok = tmp / "packages" / "neon_pack";
    const fs::path pkg_disabled = tmp / "packages" / ".disabled" / "ignored_pack";
    fs::create_directories(loose_dir, ec);
    fs::create_directories(pkg_ok / "timecycle", ec);
    fs::create_directories(pkg_disabled / "timecycle", ec);

    auto write_text = [](const fs::path& p, std::string_view text) {
        std::ofstream out(p, std::ios::binary | std::ios::trunc);
        out.write(text.data(), static_cast<std::streamsize>(text.size()));
    };

    // Loose active preset + loose disabled preset.
    write_text(loose_dir / "base_look.timecycle.json", R"json({
      "schema": "vise.timecycle.v1",
      "id": "base_look",
      "priority": 10,
      "vars": { "bloom": 4.0 }
    })json");
    write_text(loose_dir / "off_look.timecycle.json", R"json({
      "schema": "vise.timecycle.v1",
      "id": "off_look",
      "enabled": false,
      "vars": { "bloom": 9.0 }
    })json");

    // Package with one valid preset, one duplicate id, and one path-traversal attempt.
    write_text(pkg_ok / "vise.mod.json", R"json({
      "schema": "vise.mod.v1",
      "id": "neon_pack",
      "load_order": 5,
      "timecycle": [
        "timecycle/neon.timecycle.json",
        "timecycle/dup.timecycle.json",
        "../outside.timecycle.json"
      ]
    })json");
    write_text(pkg_ok / "timecycle" / "neon.timecycle.json", R"json({
      "schema": "vise.timecycle.v1",
      "id": "neon_preset",
      "priority": 20,
      "modifiers": [ { "name": "uw_tc_mod", "strength": 0.5 } ],
      "vars": { "exposure": -0.5 }
    })json");
    write_text(pkg_ok / "timecycle" / "dup.timecycle.json", R"json({
      "schema": "vise.timecycle.v1",
      "id": "base_look",
      "vars": { "bloom": 1.0 }
    })json");

    // Disabled package should be skipped completely.
    write_text(pkg_disabled / "vise.mod.json", R"json({
      "schema": "vise.mod.v1",
      "id": "ignored_pack",
      "timecycle": [ "timecycle/ignored.timecycle.json" ]
    })json");
    write_text(pkg_disabled / "timecycle" / "ignored.timecycle.json", R"json({
      "schema": "vise.timecycle.v1",
      "id": "ignored_preset",
      "vars": { "vignette": 0.0 }
    })json");

    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.attach_synthetic(host.make_binding()));
    const TimeCycleScanReport report = mgr.scan_and_load(tmp, tmp / "packages");
    CHECK(report.loaded_presets == 2u);
    CHECK(report.skipped_disabled == 1u);
    CHECK(report.skipped_duplicates == 1u);
    CHECK(report.issues.size() == 1u); // path traversal rejected

    // Script reload (clear_owner(999)) MUST NOT disturb owner-0 declarative presets!
    CHECK(mgr.clear_owner(999u) == 0u);
    host.pushed_this_frame.clear();
    host.set_frame_var(648u, 2.0f);
    host.set_frame_var(794u, 0.0f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(host.pushed_this_frame.size() == 1u);
    CHECK(host.pushed_this_frame[0].mod_ptr == host.mod_ptrs[0]);
    CHECK(approx(host.get_frame_var(648u), 4.0f));
    CHECK(approx(host.get_frame_var(794u), -0.5f));

    fs::remove_all(tmp, ec);
    return true;
}

bool test_c_abi_v1_size_safety_and_fault_guard()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.copy_api(nullptr, sizeof(vise_timecycle_api_v1)) == 0);
    std::array<uint8_t, 8> tiny{};
    CHECK(mgr.copy_api(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    // Partial prefix copy: up through list_modifiers.
    constexpr uint32_t kPrefixSize =
        static_cast<uint32_t>(offsetof(vise_timecycle_api_v1, list_modifiers) + sizeof(void*));
    vise_timecycle_api_v1 partial{};
    CHECK(mgr.copy_api(&partial, kPrefixSize) == 1);
    CHECK(partial.size == kPrefixSize);
    CHECK(partial.version == VISE_TIMECYCLE_API_VERSION);
    CHECK(partial.list_modifiers != nullptr);
    CHECK(partial.stats == nullptr);

    // Oversized copy clamps written size to sizeof(vise_timecycle_api_v1).
    std::array<uint8_t, sizeof(vise_timecycle_api_v1) + 32u> oversized{};
    CHECK(mgr.copy_api(oversized.data(), static_cast<uint32_t>(oversized.size())) == 1);
    uint32_t written_size = 0u;
    std::memcpy(&written_size, oversized.data(), sizeof(written_size));
    CHECK(written_size == sizeof(vise_timecycle_api_v1));

    // Full C-ABI round-trip.
    vise_timecycle_api_v1 api{};
    CHECK(mgr.copy_api(&api, sizeof(api)) == 1);
    CHECK(api.is_available(api.ctx) == 0);

    char st_buf[32]{};
    CHECK(api.status(api.ctx, st_buf, sizeof(st_buf)) == VISE_OK);
    CHECK(std::string_view(st_buf) == "offline");

    CHECK(mgr.attach_synthetic(host.make_binding()));
    CHECK(api.is_available(api.ctx) == 1);
    CHECK(api.status(api.ctx, st_buf, sizeof(st_buf)) == VISE_OK);
    CHECK(std::string_view(st_buf) == "ready");

    // Apply JSON preset through C-ABI for owner 77, run frame, verify stats, clear owner.
    constexpr std::string_view kPreset = R"json({
      "schema": "vise.timecycle.v1",
      "id": "abi_smoke",
      "modifiers": [ { "name": "uw_tc_mod", "strength": 0.5 } ],
      "vars": { "vignette": 0.25 }
    })json";
    char err_buf[128]{};
    CHECK(api.apply_preset_json(api.ctx, 77u, kPreset.data(),
                                static_cast<uint32_t>(kPreset.size()),
                                0.0f, err_buf, sizeof(err_buf)) == VISE_OK);

    // Reject bad arguments (NaN value, bad struct size).
    vise_timecycle_var_override_v1 bad_req{};
    bad_req.size = sizeof(bad_req);
    bad_req.var_name = "bloom";
    bad_req.value = std::numeric_limits<float>::quiet_NaN();
    bad_req.alpha = 1.0f;
    std::memcpy(bad_req.id, "bad", sizeof("bad"));
    CHECK(api.set_var_override(api.ctx, 77u, &bad_req) == VISE_ERR_INVALID_ARG);
    bad_req.size = 4u;
    bad_req.value = 1.0f;
    CHECK(api.set_var_override(api.ctx, 77u, &bad_req) == VISE_ERR_INVALID_ARG);

    host.set_frame_var(741u, 1.0f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(approx(host.get_frame_var(741u), 0.25f));

    vise_timecycle_stats_v1 st{};
    st.size = sizeof(st);
    CHECK(api.stats(api.ctx, &st) == VISE_OK);
    CHECK(st.loaded_modifiers == 4u);
    CHECK(st.loaded_vars == static_cast<uint32_t>(known_timecycle_vars().size()));
    CHECK(st.active_vise_modifiers == 1u);
    CHECK(st.active_var_overrides == 1u);
    CHECK(st.frames_processed == 1u);
    CHECK(st.modifiers_pushed == 1u);
    CHECK(st.var_writes == 1u);
    CHECK(st.faults == 0u);

    CHECK(api.clear_owner(api.ctx, 77u) == 2u);

    // Verify attach_game_image rejects mismatched timestamp / tiny image cleanly.
    TimeCycleManager bad_img_mgr;
    std::string img_err;
    CHECK(!bad_img_mgr.attach_game_image(0x140000000ull, 0x1000u, kTimeCycleCoffTimestamp,
                                         nullptr, &img_err));
    CHECK(!bad_img_mgr.attach_game_image(0x140000000ull, kTimeCycleImageSize, 0x11111111u,
                                         nullptr, &img_err));

    // Verify SEH fault isolation on Windows MSVC when a game pointer faults.
#if defined(_WIN32) && defined(_MSC_VER)
    TimeCycleManager fault_mgr;
    int fault_cb_calls = 0;
    struct FaultProbe {
        int* calls;
        static void on_fault(const char*, const void*, const FaultReport&) noexcept {}
        static bool crashing_read(uintptr_t, void*, std::size_t, void* user) noexcept
        {
            ++(*static_cast<FaultProbe*>(user)->calls);
            volatile int* bad = reinterpret_cast<volatile int*>(uintptr_t{0x10});
            return *bad != 0;
        }
    } probe{&fault_cb_calls};

    auto fb = host.make_binding();
    fb.read_bytes = &FaultProbe::crashing_read;
    fb.callback_user = &probe;
    CHECK(fault_mgr.attach_synthetic(fb, &FaultProbe::on_fault));

    vise_timecycle_script_state_v1 fss{};
    fss.size = sizeof(fss);
    CHECK(fault_mgr.get_script_state(fss) == VISE_ERR_INTERNAL);
    CHECK(fault_cb_calls == 1);
    CHECK(!fault_mgr.is_available());
    CHECK(std::string_view(fault_mgr.status_string()) == "faulted");
    // Subsequent calls immediately fail closed without touching the crashing pointer again.
    CHECK(fault_mgr.get_script_state(fss) == VISE_ERR_UNAVAILABLE);
    CHECK(fault_cb_calls == 1);
#endif

    mgr.shutdown();
    CHECK(!mgr.is_available());
    CHECK(std::string_view(mgr.status_string()) == "shutdown");
    return true;
}

bool test_var_fade_layer_removal_and_capacity_limits()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.attach_synthetic(host.make_binding()));

    // Fade-in var override over 1.0s (dt=0.25s steps: alpha 0.25 -> 0.5 -> 0.75 -> 1.0).
    vise_timecycle_var_override_v1 req{};
    req.size = sizeof(req);
    req.var_name = "bloom";
    req.value = 10.0f;
    req.alpha = 1.0f;
    req.fade_seconds = 1.0f;
    req.blend_mode = VISE_TC_BLEND_REPLACE;
    req.priority = 10;
    std::memcpy(req.id, "cinematic", sizeof("cinematic"));
    CHECK(mgr.set_var_override(50u, req) == VISE_OK);

    // Add a second var in the same layer id to verify per-var vs whole-layer removal.
    req.var_name = "vignette";
    req.value = 0.0f;
    req.fade_seconds = 0.0f;
    CHECK(mgr.set_var_override(50u, req) == VISE_OK);

    for (float expected_bloom : {4.0f, 6.0f, 8.0f, 10.0f}) {
        host.set_frame_var(648u, 2.0f);
        host.set_frame_var(741u, 1.0f);
        mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
        CHECK(approx(host.get_frame_var(648u), expected_bloom));
        CHECK(approx(host.get_frame_var(741u), 0.0f));
    }

    // Fade out ONLY bloom over 0.5s; vignette remains active.
    CHECK(mgr.remove_var_override(50u, "cinematic", 0u, "bloom", 0.5f) == VISE_OK);
    host.set_frame_var(648u, 2.0f);
    host.set_frame_var(741u, 1.0f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
    CHECK(approx(host.get_frame_var(648u), 6.0f)); // alpha 0.5 -> lerp(2, 10, 0.5) = 6
    CHECK(approx(host.get_frame_var(741u), 0.0f));

    host.set_frame_var(648u, 2.0f);
    host.set_frame_var(741u, 1.0f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.25f);
    CHECK(approx(host.get_frame_var(648u), 2.0f)); // pruned!
    CHECK(approx(host.get_frame_var(741u), 0.0f));

    // Whole-layer removal clears remaining vignette immediately.
    CHECK(mgr.remove_var_override(50u, "cinematic", 0u, nullptr, 0.0f) == VISE_OK);
    CHECK(mgr.remove_var_override(50u, "cinematic", 0u, nullptr, 0.0f) == VISE_ERR_NOT_FOUND);

    // Modifier layer capacity bound (64 max -> 65th returns VISE_ERR_OUT_OF_MEMORY).
    for (std::size_t i = 0u; i < kTimeCycleMaxViseModifiers; ++i) {
        vise_timecycle_modifier_push_v1 mp{};
        mp.size = sizeof(mp);
        mp.modifier_hash = timecycle_joaat("uw_tc_mod");
        mp.strength = 0.5f;
        mp.priority = -1;
        const std::string lid = "layer_" + std::to_string(i);
        std::memcpy(mp.id, lid.c_str(), lid.size() + 1u);
        CHECK(mgr.push_modifier(88u, mp) == VISE_OK);
    }
    vise_timecycle_modifier_push_v1 overflow{};
    overflow.size = sizeof(overflow);
    overflow.modifier_hash = timecycle_joaat("uw_tc_mod");
    overflow.strength = 0.5f;
    overflow.priority = -1;
    std::memcpy(overflow.id, "layer_overflow", sizeof("layer_overflow"));
    CHECK(mgr.push_modifier(88u, overflow) == VISE_ERR_OUT_OF_MEMORY);
    CHECK(mgr.clear_owner(88u) == kTimeCycleMaxViseModifiers);
    return true;
}

bool test_concurrent_frame_tick_and_script_updates()
{
    SyntheticTimeCycleHost host;
    host.init();

    TimeCycleManager mgr;
    CHECK(mgr.attach_synthetic(host.make_binding()));

    std::atomic<bool> stop{false};
    std::thread render_thread([&]() {
        while (!stop.load(std::memory_order_acquire)) {
            host.set_frame_var(486u, 0.01f);
            host.set_frame_var(648u, 2.5f);
            mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
            std::this_thread::yield();
        }
    });

    for (int round = 0; round < 200; ++round) {
        const uint64_t owner = 1000u + static_cast<uint64_t>(round & 3);
        vise_timecycle_var_override_v1 req{};
        req.size = sizeof(req);
        req.var_name = (round & 1) == 0 ? "fog_density" : "bloom";
        req.value = static_cast<float>(round) * 0.01f;
        req.alpha = 1.0f;
        req.blend_mode = VISE_TC_BLEND_REPLACE;
        req.priority = round & 7;
        std::memcpy(req.id, "stress", sizeof("stress"));
        CHECK(mgr.set_var_override(owner, req) == VISE_OK);

        vise_timecycle_var_info_v1 vi{};
        vi.size = sizeof(vi);
        CHECK(mgr.get_var(0u, "fog_density", vi) == VISE_OK);
        CHECK(std::isfinite(vi.effective_value));

        if ((round % 5) == 0)
            (void)mgr.clear_owner(owner);
    }

    stop.store(true, std::memory_order_release);
    render_thread.join();

    for (uint64_t o = 1000u; o < 1004u; ++o)
        (void)mgr.clear_owner(o);
    host.set_frame_var(486u, 0.01f);
    mgr.run_frame_cycle(&SyntheticTimeCycleHost::on_original_apply, &host, 0.016f);
    CHECK(approx(host.get_frame_var(486u), 0.01f));
    return true;
}

} // namespace

int main()
{
    struct TestEntry {
        const char* name;
        bool (*fn)();
    };
    const TestEntry tests[] = {
        {"synthetic_introspection_and_alias_lookup", test_synthetic_introspection_and_alias_lookup},
        {"active_stack_capture_and_modifier_push_transitions",
         test_active_stack_capture_and_modifier_push_transitions},
        {"multi_owner_var_blending_and_rollback", test_multi_owner_var_blending_and_rollback},
        {"json_preset_parser_and_malformed_rejection",
         test_json_preset_parser_and_malformed_rejection},
        {"declarative_directory_and_package_scan", test_declarative_directory_and_package_scan},
        {"c_abi_v1_size_safety_and_fault_guard", test_c_abi_v1_size_safety_and_fault_guard},
        {"var_fade_layer_removal_and_capacity_limits",
         test_var_fade_layer_removal_and_capacity_limits},
        {"concurrent_frame_tick_and_script_updates", test_concurrent_frame_tick_and_script_updates},
    };

    int failed = 0;
    for (const auto& t : tests) {
        const bool ok = t.fn();
        std::printf("%s: %s\n", t.name, ok ? "ok" : "FAILED");
        if (!ok)
            ++failed;
    }
    if (g_failures != 0 || failed != 0) {
        std::fprintf(stderr, "vise_timecycle_tests: %d test(s) failed (%d check failure(s))\n",
                     failed, g_failures);
        return 1;
    }
    return 0;
}
