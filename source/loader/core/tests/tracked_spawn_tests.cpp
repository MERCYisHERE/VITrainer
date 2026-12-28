#include <vise/tracked_spawn.hpp>

#include <bit>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <unordered_map>
#include <vector>

namespace {

int g_failures = 0;

void fail(const char* expr, int line)
{
    std::fprintf(stderr, "FAIL tracked_spawn_tests.cpp:%d: %s\n", line, expr);
    ++g_failures;
}

#define CHECK(expr)               \
    do {                          \
        if (!(expr))              \
            fail(#expr, __LINE__); \
    } while (0)

uint64_t pack_xy(float x, float y) noexcept
{
    const uint64_t lo = static_cast<uint64_t>(std::bit_cast<uint32_t>(x));
    const uint64_t hi = static_cast<uint64_t>(std::bit_cast<uint32_t>(y));
    return lo | (hi << 32u);
}

uint64_t pack_z(float z) noexcept
{
    return static_cast<uint64_t>(std::bit_cast<uint32_t>(z));
}

struct FakeTaskRecord {
    bool finished = false;
    bool succeeded = false;
    uint64_t handle_lo = 0u;
    uint64_t handle_hi = 0u;
    bool unpinned = false;
};

struct CleanupEvent {
    vise::core::TrackedSpawnKind kind = vise::core::TrackedSpawnKind::unknown;
    uint64_t handle_lo = 0u;
    uint64_t handle_hi = 0u;
    uint64_t owner_id = 0u;
    uint32_t request_id = 0u;
};

struct FakeGameEnv {
    bool on_script_thread = true;
    uintptr_t collector_owner = 0x11223344u;
    uint32_t ped_token = 0x101u;
    uint32_t vehicle_token = 0x202u;
    uint32_t object_token = 0x303u;
    uint32_t next_strong = 100u;
    uint32_t request_model_calls = 0u;
    uint32_t has_model_loaded_calls = 0u;
    uint64_t has_model_loaded_return = 0u;
    uint32_t collector_calls = 0u;
    uint64_t last_requested_model = 0u;
    uint64_t last_ped_model = 0u;
    uint64_t last_vehicle_model = 0u;
    uint64_t last_object_model = 0u;
    bool last_object_dynamic = false;
    uint32_t last_vehicle_arg_count = 0u;
    uint32_t last_vehicle_token_seen = 0u;
    uint64_t next_task_ptr = 0x200000u;
    bool return_zero_task = false;
    bool empty_pin_holder = false;
    bool fault_on_unpin = false;
    bool cleanup_return_value = true;
    bool fault_on_cleanup = false;
    uint64_t active_owner = 0u;
    int pin_calls = 0;
    int unpin_calls = 0;
    std::vector<CleanupEvent> cleanups;
    std::unordered_map<uint32_t, FakeTaskRecord> tasks;
};

FakeGameEnv* g_env = nullptr;

bool fake_thread_ready() noexcept { return g_env && g_env->on_script_thread; }
uint64_t fake_current_owner() noexcept { return g_env ? g_env->active_owner : 0u; }
uintptr_t fake_collector() noexcept
{
    if (!g_env)
        return 0u;
    ++g_env->collector_calls;
    return g_env->collector_owner;
}
uint32_t fake_ped_token() noexcept { return g_env ? g_env->ped_token : 0u; }
uint32_t fake_vehicle_token() noexcept { return g_env ? g_env->vehicle_token : 0u; }
uint32_t fake_object_token() noexcept { return g_env ? g_env->object_token : 0u; }

void fake_request_model(vise::core::TrackedSpawnCall* call)
{
    if (!g_env || !call || call->arg_count < 1)
        return;
    ++g_env->request_model_calls;
    g_env->last_requested_model = call->args[0];
}

void fake_has_model_loaded(vise::core::TrackedSpawnCall* call)
{
    if (!g_env || !call || call->arg_count < 1 || !call->result)
        return;
    ++g_env->has_model_loaded_calls;
    call->result[0] = g_env->has_model_loaded_return;
}

void fault_has_model_loaded(vise::core::TrackedSpawnCall*)
{
    const volatile uintptr_t addr = 0x40u;
    *reinterpret_cast<volatile int*>(addr) = 1;
}

void fake_pin_task(void* holder, void* task)
{
    if (!g_env || !holder || !task)
        return;
    ++g_env->pin_calls;
    auto* words = static_cast<uint32_t*>(holder);
    words[0] = 0u;
    words[1] = 0u;
    words[2] = 0u;
    words[3] = 0u;
    if (g_env->empty_pin_holder)
        return;
    const uint32_t strong = g_env->next_strong++;
    words[0] = strong;
    g_env->tasks[strong] = FakeTaskRecord{};
}

void fake_unpin_task(void* holder, void*)
{
    if (!g_env || !holder)
        return;
    ++g_env->unpin_calls;
    if (g_env->fault_on_unpin) {
        const volatile uintptr_t addr = 0x40u;
        *reinterpret_cast<volatile int*>(addr) = 1;
        return;
    }
    auto* words = static_cast<uint32_t*>(holder);
    const uint32_t strong = words[0];
    if (auto it = g_env->tasks.find(strong); it != g_env->tasks.end())
        it->second.unpinned = true;
    words[0] = 0u;
}

bool fake_cleanup_entity(vise::core::TrackedSpawnKind kind, uint64_t handle_lo, uint64_t handle_hi,
                         uint64_t owner_id, uint32_t request_id)
{
    if (!g_env)
        return false;
    if (g_env->fault_on_cleanup) {
        const volatile uintptr_t addr = 0x40u;
        *reinterpret_cast<volatile int*>(addr) = 1;
        return false;
    }
    g_env->cleanups.push_back(CleanupEvent{kind, handle_lo, handle_hi, owner_id, request_id});
    return g_env->cleanup_return_value;
}

bool fake_probe_task(uintptr_t collector, uint32_t strong_handle,
                     vise::core::TrackedSpawnTaskProbe& out) noexcept
{
    if (!g_env || collector != g_env->collector_owner)
        return false;
    const auto it = g_env->tasks.find(strong_handle);
    if (it == g_env->tasks.end())
        return false;
    out.finished = it->second.finished;
    out.succeeded = it->second.succeeded;
    out.handle_lo = it->second.handle_lo;
    out.handle_hi = it->second.handle_hi;
    return true;
}

vise_status_t fake_create_ped(void*, vise::core::NativeCallContext& ctx) noexcept
{
    if (!g_env || ctx.arg_count != 14u)
        return VISE_ERR_INVALID_ARG;
    g_env->last_ped_model = ctx.arg_u64(0);
    ctx.set_return_u64(g_env->return_zero_task ? 0u : (g_env->next_task_ptr += 0x100u));
    return VISE_OK;
}

vise_status_t fake_create_vehicle(void*, vise::core::NativeCallContext& ctx) noexcept
{
    if (!g_env || ctx.arg_count != 14u)
        return VISE_ERR_INVALID_ARG;
    g_env->last_vehicle_model = ctx.arg_u64(0);
    g_env->last_vehicle_arg_count = ctx.arg_count;
    g_env->last_vehicle_token_seen = static_cast<uint32_t>(ctx.arg_u64(13));
    ctx.set_return_u64(g_env->return_zero_task ? 0u : (g_env->next_task_ptr += 0x100u));
    return VISE_OK;
}

vise_status_t fake_create_object(void*, vise::core::NativeCallContext& ctx) noexcept
{
    if (!g_env || ctx.arg_count != 11u)
        return VISE_ERR_INVALID_ARG;
    g_env->last_object_model = ctx.arg_u64(0);
    g_env->last_object_dynamic = ctx.arg_u64(6) != 0u;
    ctx.set_return_u64(g_env->return_zero_task ? 0u : (g_env->next_task_ptr += 0x100u));
    return VISE_OK;
}

void setup_fixture(FakeGameEnv& env, vise::core::NativeRegistry& registry,
                   vise::core::TrackedSpawnNative& state)
{
    g_env = &env;
    CHECK(registry.register_native(0x84FAC91ED5FE7B56ull, &fake_create_ped, nullptr,
                                   "PED::_CREATE_PED_OUTFIT_VARIANT") == VISE_OK);
    CHECK(registry.register_native(0xE964952958DEF7B3ull, &fake_create_vehicle, nullptr,
                                   "VEHICLE::_CREATE_VEHICLE_FROM_SETUP_ASYNC") == VISE_OK);
    CHECK(registry.register_native(0xB5D931480F975EE7ull, &fake_create_object, nullptr,
                                   "OBJECT::CREATE_OBJECT_NO_OFFSET") == VISE_OK);

    state.request_model = reinterpret_cast<void*>(&fake_request_model);
    state.natives = &registry;
    state.find_ped_task_token = &fake_ped_token;
    state.find_vehicle_task_token = &fake_vehicle_token;
    state.find_object_task_token = &fake_object_token;
    state.thread_ready = &fake_thread_ready;
    state.pin_task = &fake_pin_task;
    state.unpin_task = &fake_unpin_task;
    state.collector = &fake_collector;
    state.probe_task = &fake_probe_task;
    CHECK(vise::core::register_tracked_spawn_natives(registry, state) == VISE_OK);
}

uint32_t submit_ped(vise::core::NativeRegistry& registry, uint64_t model, float x, float y,
                    float z, float hdg)
{
    vise::core::NativeCallContext ctx{};
    ctx.push_u64(model);
    ctx.push_u64(pack_xy(x, y));
    ctx.push_u64(pack_z(z));
    ctx.push_f32(hdg);
    CHECK(registry.invoke(vise::core::tracked_ped_spawn_native_hash, ctx) == VISE_OK);
    return static_cast<uint32_t>(ctx.return_u64(0));
}

uint32_t submit_vehicle(vise::core::NativeRegistry& registry, uint64_t model, float x, float y,
                        float z, float hdg)
{
    vise::core::NativeCallContext ctx{};
    ctx.push_u64(model);
    ctx.push_u64(pack_xy(x, y));
    ctx.push_u64(pack_z(z));
    ctx.push_f32(hdg);
    CHECK(registry.invoke(vise::core::tracked_vehicle_spawn_native_hash, ctx) == VISE_OK);
    return static_cast<uint32_t>(ctx.return_u64(0));
}

uint32_t submit_object(vise::core::NativeRegistry& registry, uint64_t model, float x, float y,
                       float z, bool dynamic, bool pass_dynamic = true)
{
    vise::core::NativeCallContext ctx{};
    ctx.push_u64(model);
    ctx.push_u64(pack_xy(x, y));
    ctx.push_u64(pack_z(z));
    if (pass_dynamic)
        ctx.push_u64(dynamic ? 1u : 0u);
    CHECK(registry.invoke(vise::core::tracked_object_spawn_native_hash, ctx) == VISE_OK);
    return static_cast<uint32_t>(ctx.return_u64(0));
}

struct PollOut {
    int32_t state = 0;
    uint64_t lo = 0u;
    uint64_t hi = 0u;
};

PollOut poll_result(vise::core::NativeRegistry& registry, uint32_t id)
{
    vise::core::NativeCallContext ctx{};
    ctx.push_u64(id);
    CHECK(registry.invoke(vise::core::tracked_spawn_result_native_hash, ctx) == VISE_OK);
    return {ctx.return_i32(0), ctx.return_u64(1), ctx.return_u64(2)};
}

int32_t release_request(vise::core::NativeRegistry& registry, uint32_t id)
{
    vise::core::NativeCallContext ctx{};
    ctx.push_u64(id);
    CHECK(registry.invoke(vise::core::tracked_spawn_release_native_hash, ctx) == VISE_OK);
    return ctx.return_i32(0);
}

void test_ped_vehicle_object_roundtrip()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);

    const uint32_t ped_id = submit_ped(registry, 0x1111222233334444ull, 10.0f, 20.0f, 5.0f, 1.5f);
    const uint32_t veh_id = submit_vehicle(registry, 0x72FF33CB56CBAFCBull, 30.0f, 40.0f, 6.0f, 0.25f);
    const uint32_t obj_id = submit_object(registry, 0xAABBCCDDEEFF0011ull, 50.0f, 60.0f, 7.0f, false);

    CHECK(ped_id == 1u);
    CHECK(veh_id == 2u);
    CHECK(obj_id == 3u);
    CHECK(env.last_ped_model == 0x1111222233334444ull);
    CHECK(env.last_vehicle_model == 0x72FF33CB56CBAFCBull);
    CHECK(env.last_vehicle_arg_count == 14u);
    CHECK(env.last_vehicle_token_seen == env.vehicle_token);
    CHECK(env.last_object_model == 0xAABBCCDDEEFF0011ull);
    CHECK(!env.last_object_dynamic);
    CHECK(env.pin_calls == 3);
    CHECK(state.pending.load() == 3u);

    // Pending before task finishes.
    const PollOut p0 = poll_result(registry, ped_id);
    CHECK(p0.state == static_cast<int32_t>(vise::core::TrackedSpawnState::pending));
    CHECK(p0.lo == 0u && p0.hi == 0u);

    // Resolve ped (ready), fail vehicle (error), resolve object (ready).
    env.tasks[100u] = {true, true, 0xAAAABBBBCCCCDDDDull, 0x0102030405060708ull, false};
    env.tasks[101u] = {true, false, 0u, 0u, false};
    env.tasks[102u] = {true, true, 0x9988776655443322ull, 0x1122334455667788ull, false};

    const PollOut pr = poll_result(registry, ped_id);
    CHECK(pr.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(pr.lo == 0xAAAABBBBCCCCDDDDull && pr.hi == 0x0102030405060708ull);

    const PollOut vr = poll_result(registry, veh_id);
    CHECK(vr.state == static_cast<int32_t>(vise::core::TrackedSpawnState::failed));
    CHECK(vr.lo == 0u && vr.hi == 0u);

    const PollOut or_ = poll_result(registry, obj_id);
    CHECK(or_.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(or_.lo == 0x9988776655443322ull && or_.hi == 0x1122334455667788ull);

    // All three tasks were unpinned automatically upon completion.
    CHECK(env.unpin_calls == 3);
    CHECK(state.pending.load() == 0u);

    // Polling again stays ready until released.
    const PollOut pr2 = poll_result(registry, ped_id);
    CHECK(pr2.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(pr2.lo == 0xAAAABBBBCCCCDDDDull && pr2.hi == 0x0102030405060708ull);

    CHECK(release_request(registry, ped_id) == 1);
    CHECK(release_request(registry, ped_id) == 0);
    const PollOut after_release = poll_result(registry, ped_id);
    CHECK(after_release.state == static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    CHECK(after_release.lo == 0u && after_release.hi == 0u);
}

void test_release_while_pending_keeps_pin_until_game_finishes()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);

    const uint32_t id = submit_object(registry, 0x42424242ull, 1.0f, 2.0f, 3.0f, true, false);
    CHECK(id != 0u);
    CHECK(env.last_object_dynamic); // omitted dynamic defaults to true
    CHECK(state.pending.load() == 1u);

    // Caller releases while still pending: id immediately disappears, but GC pin stays live.
    CHECK(release_request(registry, id) == 1);
    const PollOut gone = poll_result(registry, id);
    CHECK(gone.state == static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    CHECK(env.unpin_calls == 0);
    CHECK(state.pending.load() == 1u);

    // Once the game finishes the detached task, collection unpins it and reclaims the slot.
    env.tasks[100u] = {true, true, 0x1234u, 0x5678u, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(env.unpin_calls == 1);
    CHECK(state.pending.load() == 0u);
    CHECK(state.live_mask == 0u);
}

void test_ids_never_reused_while_held_and_capacity_refuses()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);

    uint32_t ids[vise::core::tracked_spawn_capacity]{};
    for (std::size_t i = 0u; i < vise::core::tracked_spawn_capacity; ++i) {
        ids[i] = submit_ped(registry, 0x1000ull + i, 1.0f, 2.0f, 3.0f, 0.0f);
        CHECK(ids[i] != 0u);
    }

    // Table is full: new spawn is refused (0), existing ids remain untouched.
    CHECK(submit_ped(registry, 0x9999ull, 1.0f, 2.0f, 3.0f, 0.0f) == 0u);
    CHECK(poll_result(registry, ids[0]).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::pending));

    // Resolve and release slot 0, then verify wrap-around skips still-held IDs.
    env.tasks[100u] = {true, true, 0xAAu, 0xBBu, false};
    CHECK(poll_result(registry, ids[0]).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(release_request(registry, ids[0]) == 1);

    // Force next_id right before ids[1] to verify collision avoidance on u32 wrap.
    state.next_id = ids[1] - 1u;
    const uint32_t wrapped = submit_vehicle(registry, 0xBEEFull, 5.0f, 6.0f, 7.0f, 0.0f);
    CHECK(wrapped != 0u);
    CHECK(wrapped != ids[1]);
    for (std::size_t i = 1u; i < vise::core::tracked_spawn_capacity; ++i)
        CHECK(wrapped != ids[i]);
}

void test_script_thread_only_interceptor_and_stopping()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    vise::core::SpawnInterceptor interceptor{};
    state.interceptor = &interceptor;
    setup_fixture(env, registry, state);

    // Off-script-thread calls return VISE_ERR_UNAVAILABLE.
    env.on_script_thread = false;
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(0x5555ull);
        ctx.push_u64(pack_xy(1.0f, 2.0f));
        ctx.push_u64(pack_z(3.0f));
        ctx.push_f32(0.0f);
        CHECK(registry.invoke(vise::core::tracked_vehicle_spawn_native_hash, ctx) ==
              VISE_ERR_UNAVAILABLE);
    }
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(1u);
        CHECK(registry.invoke(vise::core::tracked_spawn_result_native_hash, ctx) ==
              VISE_ERR_UNAVAILABLE);
        CHECK(registry.invoke(vise::core::tracked_spawn_release_native_hash, ctx) ==
              VISE_ERR_UNAVAILABLE);
    }

    // SpawnInterceptor block and replace work on tracked ped & vehicle spawns.
    env.on_script_thread = true;
    const uint64_t blocked_veh = 0x1234ull;
    vise_spawn_rule_v1 block_rule{};
    block_rule.size = sizeof(block_rule);
    block_rule.kind_mask = VISE_SPAWN_KIND_VEHICLE;
    block_rule.priority = 0;
    block_rule.action = VISE_SPAWN_ACTION_BLOCK;
    block_rule.match_models = &blocked_veh;
    block_rule.match_count = 1u;
    block_rule.chance = 1.0f;
    vise_handle_t block_handle{};
    CHECK(interceptor.register_rule(1u, block_rule, block_handle) == VISE_OK);
    CHECK(block_handle.id != 0u);
    CHECK(submit_vehicle(registry, 0x1234ull, 1.0f, 2.0f, 3.0f, 0.0f) == 0u);

    const uint64_t match_ped = 0x5555ull;
    const uint64_t replace_ped = 0x6666ull;
    vise_spawn_rule_v1 replace_rule{};
    replace_rule.size = sizeof(replace_rule);
    replace_rule.kind_mask = VISE_SPAWN_KIND_PED;
    replace_rule.priority = 0;
    replace_rule.action = VISE_SPAWN_ACTION_REPLACE;
    replace_rule.match_models = &match_ped;
    replace_rule.match_count = 1u;
    replace_rule.replace_models = &replace_ped;
    replace_rule.replace_count = 1u;
    replace_rule.chance = 1.0f;
    vise_handle_t replace_handle{};
    CHECK(interceptor.register_rule(1u, replace_rule, replace_handle) == VISE_OK);
    CHECK(replace_handle.id != 0u);
    const uint32_t replaced_id = submit_ped(registry, 0x5555ull, 1.0f, 2.0f, 3.0f, 0.0f);
    CHECK(replaced_id != 0u);
    CHECK(env.last_ped_model == 0x6666ull);

    // Stopping refuses new tracked spawns and release_all detaches pending slots.
    state.stopping.store(true, std::memory_order_release);
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(0x7777ull);
        ctx.push_u64(pack_xy(1.0f, 2.0f));
        ctx.push_u64(pack_z(3.0f));
        ctx.push_f32(0.0f);
        CHECK(registry.invoke(vise::core::tracked_ped_spawn_native_hash, ctx) ==
              VISE_ERR_UNAVAILABLE);
    }
    vise::core::release_all_tracked_spawns(state);
    CHECK(poll_result(registry, replaced_id).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    env.tasks[100u] = {true, true, 0x1u, 0x2u, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(state.pending.load() == 0u);
}

void test_loaded_model_skips_request_and_single_collector_lookup()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.has_model_loaded = reinterpret_cast<void*>(&fake_has_model_loaded);

    // Preloaded models across 8 distinct hashes skip STREAMING::REQUEST_MODEL.
    env.has_model_loaded_return = 0x12340001ull;
    for (uint64_t i = 0u; i < 8u; ++i) {
        env.collector_calls = 0u;
        const uint32_t id = submit_ped(registry, 0x8000ull + i, 1.0f, 2.0f, 3.0f, 0.0f);
        CHECK(id != 0u);
        // Even with prior tasks pending, prepare_tracked_submit calls collector() once.
        CHECK(env.collector_calls == 1u);
    }
    CHECK(env.has_model_loaded_calls == 8u);
    CHECK(env.request_model_calls == 0u);

    // Unloaded model requests once, skips duplicate while still loading, then
    // forgets once loaded so a later unload re-requests it.
    env.has_model_loaded_return = 0xABCD0000ull;
    CHECK(submit_vehicle(registry, 0x9001ull, 1.0f, 2.0f, 3.0f, 0.0f) != 0u);
    CHECK(submit_vehicle(registry, 0x9001ull, 2.0f, 3.0f, 4.0f, 0.0f) != 0u);
    CHECK(env.request_model_calls == 1u);

    env.has_model_loaded_return = 1u;
    CHECK(submit_object(registry, 0x9001ull, 3.0f, 4.0f, 5.0f, true) != 0u);
    CHECK(env.request_model_calls == 1u);

    env.has_model_loaded_return = 0u;
    CHECK(submit_object(registry, 0x9001ull, 4.0f, 5.0f, 6.0f, true) != 0u);
    CHECK(env.request_model_calls == 2u);

    // Faulting has_model_loaded disables tracked spawns cleanly.
    static const char* fault_step = nullptr;
    fault_step = nullptr;
    state.has_model_loaded = reinterpret_cast<void*>(&fault_has_model_loaded);
    state.on_fault = [](const char* step, const void*, const vise::core::FaultReport&) noexcept {
        fault_step = step;
    };
    vise::core::NativeCallContext bad{};
    bad.push_u64(0x9999ull);
    bad.push_u64(pack_xy(1.0f, 2.0f));
    bad.push_u64(pack_z(3.0f));
    bad.push_f32(0.0f);
    CHECK(registry.invoke(vise::core::tracked_ped_spawn_native_hash, bad) == VISE_ERR_INTERNAL);
    CHECK(state.disabled.load());
    CHECK(fault_step != nullptr);
    CHECK(std::strcmp(fault_step, "has_model_loaded") == 0);
}

void test_pending_release_vs_pending_cancel_late_cleanup()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;
    state.current_owner = &fake_current_owner;
    env.active_owner = 0x1010ull;

    // 1. _CREATE_RELEASE on a pending ped preserves exact release semantics (no cleanup).
    const uint32_t rel_ped = submit_ped(registry, 0x1111ull, 1.0f, 2.0f, 3.0f, 0.0f);
    CHECK(rel_ped == 1u);
    CHECK(release_request(registry, rel_ped) == 1);
    CHECK(poll_result(registry, rel_ped).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    env.tasks[100u] = {true, true, 0xAAAA0001ull, 0xBBBB0001ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(env.unpin_calls == 1);
    CHECK(env.cleanups.empty());

    // 2. Pending cancel on ped, vehicle, and object triggers late-arrival cleanup on completion.
    const uint32_t can_ped = submit_ped(registry, 0x2222ull, 2.0f, 3.0f, 4.0f, 0.5f);
    const uint32_t can_veh = submit_vehicle(registry, 0x3333ull, 3.0f, 4.0f, 5.0f, 1.0f);
    const uint32_t can_obj = submit_object(registry, 0x4444ull, 4.0f, 5.0f, 6.0f, true);
    const uint32_t can_fail = submit_ped(registry, 0x5555ull, 5.0f, 6.0f, 7.0f, 0.0f);
    CHECK(can_ped != 0u && can_veh != 0u && can_obj != 0u && can_fail != 0u);

    CHECK(vise::core::cancel_tracked_spawn(state, can_ped) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    // Repeated cancel while still pending is idempotent.
    CHECK(vise::core::cancel_tracked_spawn(state, can_ped) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(poll_result(registry, can_ped).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    // Stale _CREATE_RELEASE after cancel returns 0 and does not disarm late cleanup.
    CHECK(release_request(registry, can_ped) == 0);

    // Invoke cancel via the native handler entrypoint as well.
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(can_veh);
        CHECK(vise::core::tracked_spawn_cancel_native(&state, ctx) == VISE_OK);
        CHECK(ctx.return_i32(0) ==
              static_cast<int32_t>(vise::core::TrackedSpawnDisposition::cancel_pending));
    }
    CHECK(vise::core::cancel_tracked_spawn(state, can_obj) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(vise::core::cancel_tracked_spawn(state, can_fail) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(env.cleanups.empty());

    // Complete all four tasks ticks later (3 succeed, 1 fails).
    env.tasks[101u] = {true, true, 0x11110001ull, 0x22220001ull, false};
    env.tasks[102u] = {true, true, 0x11110002ull, 0x22220002ull, false};
    env.tasks[103u] = {true, true, 0x11110003ull, 0x22220003ull, false};
    env.tasks[104u] = {true, false, 0u, 0u, false};
    vise::core::collect_tracked_spawns(state);

    CHECK(state.pending.load() == 0u);
    CHECK(state.live_mask == 0u);
    CHECK(env.cleanups.size() == 3u);
    CHECK(env.cleanups[0].kind == vise::core::TrackedSpawnKind::ped &&
          env.cleanups[0].handle_lo == 0x11110001ull &&
          env.cleanups[0].handle_hi == 0x22220001ull &&
          env.cleanups[0].owner_id == 0x1010ull && env.cleanups[0].request_id == can_ped);
    CHECK(env.cleanups[1].kind == vise::core::TrackedSpawnKind::vehicle &&
          env.cleanups[1].handle_lo == 0x11110002ull &&
          env.cleanups[1].request_id == can_veh);
    CHECK(env.cleanups[2].kind == vise::core::TrackedSpawnKind::object &&
          env.cleanups[2].handle_lo == 0x11110003ull &&
          env.cleanups[2].request_id == can_obj);

    CHECK(vise::core::query_tracked_spawn_disposition(state, can_ped) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(vise::core::query_tracked_spawn_disposition(state, can_fail) ==
          vise::core::TrackedSpawnDisposition::failed);
    // Repeated cancel after completion returns the same disposition without double cleanup.
    CHECK(vise::core::cancel_tracked_spawn(state, can_ped) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(env.cleanups.size() == 3u);

    // 3. Cancel immediately after completion (while Ready) cleans up immediately once.
    const uint32_t ready_ped = submit_ped(registry, 0x6666ull, 6.0f, 7.0f, 8.0f, 0.0f);
    env.tasks[105u] = {true, true, 0x99990001ull, 0x88880001ull, false};
    CHECK(poll_result(registry, ready_ped).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(vise::core::cancel_tracked_spawn(state, ready_ped) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(env.cleanups.size() == 4u);
    CHECK(env.cleanups[3].handle_lo == 0x99990001ull &&
          env.cleanups[3].request_id == ready_ped);
    CHECK(vise::core::cancel_tracked_spawn(state, ready_ped) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(env.cleanups.size() == 4u);
}

void test_timeout_retains_late_cleanup_tag()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;
    state.current_owner = &fake_current_owner;
    env.active_owner = 0x2020ull;

    const uint32_t id = submit_ped(registry, 0x7777ull, 10.0f, 20.0f, 5.0f, 0.0f);
    CHECK(id != 0u);
    CHECK(poll_result(registry, id).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::pending));

    // Caller times out while still pending: wait ends, late-cleanup tag retained.
    CHECK(vise::core::timeout_tracked_spawn(state, id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(poll_result(registry, id).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::unknown));
    CHECK(release_request(registry, id) == 0);
    // Repeated timeout or cancel stays idempotent.
    CHECK(vise::core::timeout_tracked_spawn(state, id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(vise::core::cancel_tracked_spawn(state, id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(env.cleanups.empty());

    // Entity finishes spawning ticks later -> automatic reaper fires.
    env.tasks[100u] = {true, true, 0xCAFE0001ull, 0xBEEF0001ull, false};
    vise::core::collect_tracked_spawns(state);

    CHECK(state.pending.load() == 0u);
    CHECK(env.cleanups.size() == 1u);
    CHECK(env.cleanups[0].kind == vise::core::TrackedSpawnKind::ped);
    CHECK(env.cleanups[0].handle_lo == 0xCAFE0001ull &&
          env.cleanups[0].handle_hi == 0xBEEF0001ull);
    CHECK(env.cleanups[0].owner_id == 0x2020ull && env.cleanups[0].request_id == id);

    vise::core::TrackedSpawnRecoveryRecord rec{};
    CHECK(vise::core::query_tracked_spawn_disposition(state, id, &rec) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(rec.timed_out);
    CHECK(rec.handle_lo == 0xCAFE0001ull && rec.handle_hi == 0xBEEF0001ull);
}

void test_luau_reload_owner_bulk_cancel_and_adoption()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;
    state.current_owner = &fake_current_owner;

    constexpr uint64_t owner_v1 = 0xA001ull;
    constexpr uint64_t owner_v2 = 0xC003ull;
    constexpr uint64_t owner_other = 0xB002ull;

    env.active_owner = owner_v1;
    const uint32_t ped_adopted = submit_ped(registry, 0x1001ull, 1.0f, 1.0f, 1.0f, 0.0f);
    const uint32_t ped_pending = submit_ped(registry, 0x1002ull, 2.0f, 2.0f, 2.0f, 0.0f);
    const uint32_t ped_ready = submit_ped(registry, 0x1003ull, 3.0f, 3.0f, 3.0f, 0.0f);

    env.active_owner = owner_other;
    const uint32_t ped_other = submit_ped(registry, 0x2001ull, 4.0f, 4.0f, 4.0f, 0.0f);

    // ped_ready finishes before reload while still awaiting handback.
    env.tasks[102u] = {true, true, 0xABCD0003ull, 0xDCBA0003ull, false};
    CHECK(poll_result(registry, ped_ready).state ==
          static_cast<int32_t>(vise::core::TrackedSpawnState::ready));

    // Wrong expected owner cannot hijack ownership.
    CHECK(!vise::core::adopt_tracked_spawn(state, ped_adopted, owner_v2, owner_other));
    // Replacement script v2 adopts ped_adopted before v1 unloads.
    CHECK(vise::core::adopt_tracked_spawn(state, ped_adopted, owner_v2, owner_v1));

    // Old script v1 unloads -> bulk-cancels only its remaining slots (ped_pending + ped_ready).
    CHECK(vise::core::cancel_owner_tracked_spawns(state, 0u) == 0u);
    CHECK(vise::core::cancel_owner_tracked_spawns(state, owner_v1) == 2u);

    // ped_ready was cleaned up immediately; ped_pending waits for late completion.
    CHECK(env.cleanups.size() == 1u);
    CHECK(env.cleanups[0].request_id == ped_ready && env.cleanups[0].handle_lo == 0xABCD0003ull);
    CHECK(vise::core::query_tracked_spawn_disposition(state, ped_pending) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(vise::core::query_tracked_spawn_disposition(state, ped_adopted) ==
          vise::core::TrackedSpawnDisposition::pending);
    CHECK(vise::core::query_tracked_spawn_disposition(state, ped_other) ==
          vise::core::TrackedSpawnDisposition::pending);

    // Complete all remaining tasks: ped_pending gets reaped; ped_adopted and ped_other succeed!
    env.tasks[100u] = {true, true, 0xABCD0001ull, 0xDCBA0001ull, false};
    env.tasks[101u] = {true, true, 0xABCD0002ull, 0xDCBA0002ull, false};
    env.tasks[103u] = {true, true, 0xABCD0004ull, 0xDCBA0004ull, false};
    vise::core::collect_tracked_spawns(state);

    CHECK(env.cleanups.size() == 2u);
    CHECK(env.cleanups[1].request_id == ped_pending && env.cleanups[1].handle_lo == 0xABCD0002ull);

    const PollOut adopted_out = poll_result(registry, ped_adopted);
    CHECK(adopted_out.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(adopted_out.lo == 0xABCD0001ull && adopted_out.hi == 0xDCBA0001ull);

    const PollOut other_out = poll_result(registry, ped_other);
    CHECK(other_out.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(other_out.lo == 0xABCD0004ull && other_out.hi == 0xDCBA0004ull);

    // Off-script-thread owner unload on a ready slot defers cleanup to the next script tick.
    env.on_script_thread = false;
    CHECK(vise::core::cancel_owner_tracked_spawns(state, owner_v2) == 1u);
    CHECK(env.cleanups.size() == 2u);
    CHECK(state.cleanup_mask != 0u);
    CHECK(vise::core::query_tracked_spawn_disposition(state, ped_adopted) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);

    env.on_script_thread = true;
    vise::core::collect_tracked_spawns(state);
    CHECK(state.cleanup_mask == 0u);
    CHECK(env.cleanups.size() == 3u);
    CHECK(env.cleanups[2].request_id == ped_adopted && env.cleanups[2].handle_lo == 0xABCD0001ull);
    CHECK(vise::core::query_tracked_spawn_disposition(state, ped_adopted) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
}

void test_identical_models_out_of_order_protection_and_world_change()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;

    // Two identical models completing out of order: only the cancelled request is cleaned.
    const uint32_t id1 = submit_ped(registry, 0xCAFEBABEull, 1.0f, 2.0f, 3.0f, 0.0f);
    const uint32_t id2 = submit_ped(registry, 0xCAFEBABEull, 1.0f, 2.0f, 3.0f, 0.0f);
    CHECK(vise::core::cancel_tracked_spawn(state, id1) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);

    env.tasks[101u] = {true, true, 0x20000002ull, 0x20000003ull, false};
    const PollOut kept = poll_result(registry, id2);
    CHECK(kept.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(kept.lo == 0x20000002ull && kept.hi == 0x20000003ull);
    CHECK(env.cleanups.empty());

    env.tasks[100u] = {true, true, 0x10000001ull, 0x10000002ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(env.cleanups.size() == 1u);
    CHECK(env.cleanups[0].request_id == id1 && env.cleanups[0].handle_lo == 0x10000001ull);
    CHECK(release_request(registry, id2) == 1);

    // Protected / seated rider: cleanup callback declines (returns false) -> unresolved record kept.
    env.cleanup_return_value = false;
    const uint32_t seated = submit_ped(registry, 0xDEAD0001ull, 5.0f, 6.0f, 7.0f, 0.0f);
    CHECK(vise::core::cancel_tracked_spawn(state, seated) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    env.tasks[102u] = {true, true, 0x5EA7ED01ull, 0x5EA7ED02ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(vise::core::query_tracked_spawn_disposition(state, seated) ==
          vise::core::TrackedSpawnDisposition::unresolved);

    vise::core::TrackedSpawnRecoveryRecord unresolved[4]{};
    CHECK(vise::core::find_unresolved_tracked_spawns(state, unresolved, 4u) == 1u);
    CHECK(unresolved[0].request_id == seated);
    CHECK(unresolved[0].handle_lo == 0x5EA7ED01ull && unresolved[0].handle_hi == 0x5EA7ED02ull);
    CHECK(vise::core::acknowledge_tracked_spawn_recovery(state, seated));
    CHECK(vise::core::find_unresolved_tracked_spawns(state, unresolved, 4u) == 0u);

    // Faulting cleanup callback is caught by invoke_guarded and recorded as unresolved.
    static const char* cleanup_fault_step = nullptr;
    cleanup_fault_step = nullptr;
    state.on_fault = [](const char* step, const void*, const vise::core::FaultReport&) noexcept {
        cleanup_fault_step = step;
    };
    env.fault_on_cleanup = true;
    const uint32_t fault_id = submit_ped(registry, 0xDEAD0002ull, 5.0f, 6.0f, 7.0f, 0.0f);
    CHECK(vise::core::cancel_tracked_spawn(state, fault_id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    env.tasks[103u] = {true, true, 0xFA017001ull, 0xFA017002ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(cleanup_fault_step != nullptr && std::strcmp(cleanup_fault_step, "cleanup_entity") == 0);
    CHECK(vise::core::query_tracked_spawn_disposition(state, fault_id) ==
          vise::core::TrackedSpawnDisposition::unresolved);
    CHECK(vise::core::acknowledge_tracked_spawn_recovery(state, fault_id));

    // World change prevents stale-handle deletion after session/world transition.
    env.fault_on_cleanup = false;
    env.cleanup_return_value = true;
    const std::size_t cleanups_before_world = env.cleanups.size();
    const uint32_t stale_id = submit_ped(registry, 0xDEAD0003ull, 5.0f, 6.0f, 7.0f, 0.0f);
    CHECK(vise::core::cancel_tracked_spawn(state, stale_id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    CHECK(vise::core::notify_tracked_spawn_world_change(state) == 1u);
    env.tasks[104u] = {true, true, 0x57A1E001ull, 0x57A1E002ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(env.cleanups.size() == cleanups_before_world);
    CHECK(vise::core::query_tracked_spawn_disposition(state, stale_id) ==
          vise::core::TrackedSpawnDisposition::stale_world);
}

void test_post_dispatch_pin_failure_and_unpin_fault_preserve_handles()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;

    // 1. Pre-dispatch refusal is distinct from post-dispatch pin failure.
    env.ped_token = 0u;
    CHECK(submit_ped(registry, 0x1111ull, 1.0f, 2.0f, 3.0f, 0.0f) == 0u);
    CHECK(state.last_submit_outcome == vise::core::TrackedSpawnSubmitOutcome::refused_before_dispatch);
    CHECK(state.uncertain_dispatch_count == 0u);
    CHECK(vise::core::find_unresolved_tracked_spawns(state, nullptr, 0u) == 0u);

    // 2. Dispatch occurs (task != 0) but pin leaves holder empty -> uncertain_after_dispatch.
    env.ped_token = 0x101u;
    env.empty_pin_holder = true;
    CHECK(submit_ped(registry, 0x2222ull, 1.0f, 2.0f, 3.0f, 0.0f) == 0u);
    CHECK(state.last_submit_outcome == vise::core::TrackedSpawnSubmitOutcome::uncertain_after_dispatch);
    CHECK(state.uncertain_dispatch_count == 1u);
    vise::core::TrackedSpawnRecoveryRecord recs[4]{};
    CHECK(vise::core::find_unresolved_tracked_spawns(state, recs, 4u) == 1u);
    CHECK(recs[0].pin_lost_after_dispatch && recs[0].model_hash == 0x2222ull &&
          recs[0].kind == vise::core::TrackedSpawnKind::ped);
    CHECK(vise::core::acknowledge_tracked_spawn_recovery(state, 0u));

    // 3. Unpin fault after a successful probe preserves the spawned handle on an active ped.
    env.empty_pin_holder = false;
    const uint32_t keep_id = submit_ped(registry, 0x3333ull, 1.0f, 2.0f, 3.0f, 0.0f);
    CHECK(keep_id != 0u);
    static const char* unpin_fault_step = nullptr;
    unpin_fault_step = nullptr;
    state.on_fault = [](const char* step, const void*, const vise::core::FaultReport&) noexcept {
        unpin_fault_step = step;
    };
    env.fault_on_unpin = true;
    env.tasks[100u] = {true, true, 0x77770001ull, 0x88880002ull, false};
    const PollOut kept = poll_result(registry, keep_id);
    CHECK(state.disabled.load());
    CHECK(unpin_fault_step != nullptr && std::strcmp(unpin_fault_step, "unpin_task") == 0);
    CHECK(kept.state == static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
    CHECK(kept.lo == 0x77770001ull && kept.hi == 0x88880002ull);
    CHECK(release_request(registry, keep_id) == 1);

    // 4. Unpin fault on a cancelled ped still invokes late cleanup with exact handle.
    state.disabled.store(false);
    env.fault_on_unpin = false;
    const uint32_t cancel_id = submit_ped(registry, 0x4444ull, 1.0f, 2.0f, 3.0f, 0.0f);
    CHECK(vise::core::cancel_tracked_spawn(state, cancel_id) ==
          vise::core::TrackedSpawnDisposition::cancel_pending);
    env.fault_on_unpin = true;
    env.tasks[101u] = {true, true, 0x99990001ull, 0xAAAA0002ull, false};
    vise::core::collect_tracked_spawns(state);
    CHECK(env.cleanups.size() == 1u);
    CHECK(env.cleanups[0].request_id == cancel_id && env.cleanups[0].handle_lo == 0x99990001ull);
    vise::core::TrackedSpawnRecoveryRecord rec{};
    CHECK(vise::core::query_tracked_spawn_disposition(state, cancel_id, &rec) ==
          vise::core::TrackedSpawnDisposition::cleaned_up);
    CHECK(rec.unpin_faulted);
}

void test_over_64_sequential_requests_return_to_baseline()
{
    FakeGameEnv env{};
    vise::core::NativeRegistry registry{};
    vise::core::TrackedSpawnNative state{};
    setup_fixture(env, registry, state);
    state.cleanup_entity = &fake_cleanup_entity;

    constexpr std::size_t total = 96u;
    for (std::size_t i = 0u; i < total; ++i) {
        const uint32_t strong = env.next_strong;
        const uint32_t id = submit_ped(registry, 0x50000ull + i, 1.0f, 2.0f, 3.0f, 0.0f);
        CHECK(id != 0u);
        const std::size_t mode = i % 3u;
        if (mode == 0u) {
            env.tasks[strong] = {true, true, 0x1000ull + i, 0x2000ull + i, false};
            CHECK(poll_result(registry, id).state ==
                  static_cast<int32_t>(vise::core::TrackedSpawnState::ready));
            CHECK(release_request(registry, id) == 1);
        } else if (mode == 1u) {
            CHECK(vise::core::cancel_tracked_spawn(state, id) ==
                  vise::core::TrackedSpawnDisposition::cancel_pending);
            env.tasks[strong] = {true, true, 0x1000ull + i, 0x2000ull + i, false};
            vise::core::collect_tracked_spawns(state);
        } else {
            CHECK(vise::core::timeout_tracked_spawn(state, id) ==
                  vise::core::TrackedSpawnDisposition::cancel_pending);
            env.tasks[strong] = {true, true, 0x1000ull + i, 0x2000ull + i, false};
            vise::core::collect_tracked_spawns(state);
        }
    }

    CHECK(state.pending.load() == 0u);
    CHECK(state.live_mask == 0u);
    CHECK(state.cleanup_mask == 0u);
    CHECK(env.pin_calls == static_cast<int>(total));
    CHECK(env.unpin_calls == static_cast<int>(total));
    CHECK(env.cleanups.size() == 64u);
    for (const auto& slot : state.slots)
        CHECK(!slot.occupied);
}

} // namespace

int main()
{
    test_ped_vehicle_object_roundtrip();
    test_release_while_pending_keeps_pin_until_game_finishes();
    test_ids_never_reused_while_held_and_capacity_refuses();
    test_script_thread_only_interceptor_and_stopping();
    test_loaded_model_skips_request_and_single_collector_lookup();
    test_pending_release_vs_pending_cancel_late_cleanup();
    test_timeout_retains_late_cleanup_tag();
    test_luau_reload_owner_bulk_cancel_and_adoption();
    test_identical_models_out_of_order_protection_and_world_change();
    test_post_dispatch_pin_failure_and_unpin_fault_preserve_handles();
    test_over_64_sequential_requests_return_to_baseline();
    if (g_failures != 0) {
        std::fprintf(stderr, "tracked_spawn_tests: %d failure(s)\n", g_failures);
        return EXIT_FAILURE;
    }
    std::printf("tracked_spawn_tests: all checks passed\n");
    return EXIT_SUCCESS;
}
